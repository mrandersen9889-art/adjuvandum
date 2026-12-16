//! Reports › Risk (author, 2026-12-07: "One Risk report"): the household's tolerance, the register
//! biggest first with each one's response, owner and next step, each adult's risk-aversion check,
//! and what the other risk reports flag (worst cases, tipping points, cascades), on one page.

use super::build::base;
use super::{rec, Report, Section, Table};
use crate::inventory::InvError;
use crate::risk;
use rusqlite::{Connection, OptionalExtension};

fn word(s: &str) -> String {
    s.replace('_', " ")
}

pub fn risk(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("risk", today, "The household's risks, biggest first: how likely and how bad each is, what is being done about it and by whom, against how much risk the household chose to accept.")?;
    let g = risk::register(conn, today)?;
    let t = &g.tolerance;

    let tol = t.tolerance.clone().unwrap_or_else(|| "not chosen (planned as middle)".into());
    if t.tolerance.is_none() {
        r.need("The household has not chosen its risk tolerance.", rec("Choose cautious, middle or bold in Household › How we weigh risk.", "household", None).tier(2));
    }
    r.sections.push(Section {
        title: "How much risk we accept".into(),
        note: Some("NIST SP 800-39: acceptance fits a risk within the tolerance; avoidance may fit one that exceeds it.".into()),
        lines: vec![
            format!("Tolerance: {tol}. It accepts risks up to {}.", g.accepts),
            format!("Severity is measured on the Hunker-Down Test's {} case at the {} length.", t.case, t.length),
        ],
        table: None,
    });

    if let Some(b) = &g.blocked {
        r.need(b.clone(), rec("Add each person with an age and weight in Household.", "household", None).tier(1));
    }
    let mut tb = Table::new(&["Risk", "Likelihood", "Severity", "Score", "Band", "Response", "Owner", "Next step"], &[false, false, true, true, false, false, false, false]);
    let mut unrated = 0;
    for e in &g.entries {
        if e.likelihood.is_none() {
            unrated += 1;
        }
        let what = match (&e.first, e.day) {
            (Some(f), Some(d)) => format!("{} ({} fails day {d} of {})", e.name, f, e.length_days),
            _ => format!("{} (holds {} days)", e.name, e.length_days),
        };
        tb.row(vec![
            what,
            e.likelihood.as_deref().map(word).unwrap_or_else(|| "Not rated".into()),
            e.severity.to_string(),
            e.score.map(|s| s.to_string()).unwrap_or_default(),
            e.band.clone().unwrap_or_default(),
            e.response.clone().unwrap_or_default(),
            e.owner.clone().unwrap_or_default(),
            e.next_step.clone().or_else(|| e.suggested.as_ref().map(|s| format!("(suggested) {s}"))).unwrap_or_default(),
        ]);
        tb.link_last(0, "risk");
        if let Some(w) = &e.warning {
            let step = e.next_step.clone().or(e.suggested.clone()).unwrap_or_else(|| format!("Choose a response for {} on the Risk screen.", e.name));
            let tier = if e.severity >= 4 { 1 } else { 2 };
            r.need(format!("{}: {w}", e.name), rec(step.clone(), "risk", Some(format!("{}: {step}", e.name))).tier(tier));
        }
    }
    // Missing parameters are not "all well" (author, 2026-12-07): an unrated risk has no score, so
    // the register cannot say whether it is within the tolerance.
    if unrated > 0 {
        r.need(
            format!("{unrated} of {} scenarios have no likelihood rated, so they have no score and can't be weighed against the tolerance.", g.entries.len()),
            rec("Rate how likely each scenario is where you live, on the Risk screen.", "risk", None).tier(2),
        );
    }
    for e in g.entries.iter().filter(|e| e.severity >= 4 && e.response.is_none() && e.warning.is_none()) {
        r.need(
            format!("{}: {} fails on day {} of {} (severity {}), and no response is chosen.", e.name, e.first.clone().unwrap_or_default(), e.day.unwrap_or(0), e.length_days, e.severity),
            rec(format!("Choose a response for {} on the Risk screen.", e.name), "risk", None).tier(1),
        );
    }
    let untaken: Vec<&str> = g.attitudes.iter().filter(|a| a.choices.is_none()).map(|a| a.name.as_str()).collect();
    if !untaken.is_empty() {
        r.recommend(rec(format!("Have {} take the risk-aversion check in Household › How we weigh risk.", untaken.join(", ")), "household", None).tier(3));
    }
    r.sections.push(Section {
        title: "The register".into(),
        note: Some(format!("{} {}", g.band_rule, g.severity_rule)),
        lines: vec![],
        table: Some(tb),
    });

    let mut at = Table::new(&["Adult", "Safe choices (of 10)", "Range of r", "Reads as", "Taken"], &[false, true, false, false, false]);
    for a in &g.attitudes {
        let reads = match (&a.lean, a.consistent) {
            (Some(l), Some(false)) => format!("{l} (the choices switched back and forth; take it again)"),
            (Some(l), _) => l.clone(),
            _ => "Not taken".into(),
        };
        at.row(vec![a.name.clone(), a.safe.map(|s| s.to_string()).unwrap_or_default(), a.r_range.clone().unwrap_or_default(), reads, a.taken_on.clone().unwrap_or_default()]);
        at.link_last(0, "household");
    }
    let leans: std::collections::BTreeSet<&str> = g.attitudes.iter().filter_map(|a| a.lean.as_deref()).collect();
    r.sections.push(Section {
        title: "How each adult weighs risk".into(),
        note: Some("Ten choices between a safer and a riskier lottery (Holt and Laury 2002). Four safe choices is risk neutral; fewer leans toward risk, more is risk averse. The choices are hypothetical: nothing is paid.".into()),
        lines: if leans.len() > 1 { vec!["The adults weigh risk differently: talk it through before choosing the household's tolerance.".into()] } else { vec![] },
        table: (!g.attitudes.is_empty()).then_some(at),
    });

    // What the other risk reports flag, so this page is the one place to start.
    let mut lines = vec![];
    for (title, rep) in [
        ("Worst cases", super::build5::maximin(conn, today)?),
        ("Tipping points", super::build4::tipping(conn, today)?),
        ("Cascades", super::build4::cascades(conn, today)?),
    ] {
        for e in rep.exceptions.iter().take(3) {
            lines.push(format!("{title}: {e}"));
        }
    }
    r.sections.push(Section {
        title: "Also flagged elsewhere".into(),
        note: Some("The first few items from the Worst cases, Tipping points and Cascades reports; open each for the rest.".into()),
        lines: if lines.is_empty() { vec!["Nothing flagged.".into()] } else { lines },
        table: None,
    });
    r.sources.extend(g.sources.iter().cloned());
    Ok(r)
}

// ------------------------------------------------------------ Meals and rations (audit D3, 2026-12-14)

/// "72%", "72% (under 2/3)" or "—" (nothing logged that day).
fn cell(c: &Option<crate::inventory::meals::DayCell>) -> String {
    match c {
        None => "—".into(),
        Some(c) => match c.share {
            Some(s) => format!("{}%{}", (s * 100.0).round(), if c.under_floor { " (under 2/3)" } else { "" }),
            None => format!("{} kcal", c.kcal.round()),
        },
    }
}

fn short_date(d: &str) -> String {
    crate::inventory::parse_date(d).map(|x| format!("{} {}", &x.month().to_string()[..3], x.day())).unwrap_or_else(|_| d.to_string())
}

/// Meals and rations (audit D3; author, 2026-12-14: "I wish the whole emergency could recorded somehow, but I think we
/// need to know day-over-day how well we are eating but also for the week too"). What each person ate against their
/// need and the decided 2/3 floor: the last seven days, then the whole latest emergency.
pub fn meals(conn: &Connection, today: &str) -> Result<Report, InvError> {
    use crate::inventory::meals::{stretch, week};
    let mut r = base("meals", today, "How well each person is eating, day over day: the share of their daily calories eaten, against the decided floor of 2/3 (reduced rations).")?;
    let w = week(conn, today)?;
    let mut cols: Vec<String> = vec!["Person".into()];
    cols.extend(w.dates.iter().map(|d| if d == today { "Today".to_string() } else { short_date(d) }));
    cols.push("Days under 2/3".into());
    let col_refs: Vec<&str> = cols.iter().map(|s| s.as_str()).collect();
    let mut numeric = vec![false; cols.len()];
    *numeric.last_mut().unwrap() = true;
    let mut t = Table::new(&col_refs, &numeric);
    for p in &w.people {
        let mut row = vec![p.name.clone()];
        row.extend(p.days.iter().map(cell));
        // Today is not over: it is shown, never counted as a day under.
        let under_before = p.days.iter().zip(&w.dates).filter(|(c, d)| d.as_str() != today && c.as_ref().is_some_and(|c| c.under_floor)).count();
        row.push(under_before.to_string());
        t.row(row);
        t.link_last(0, "meals");
        if under_before > 0 {
            r.need(
                format!("{} ate under 2/3 of their daily calories on {under_before} of the last 6 days.", p.name),
                rec(format!("Plan fuller meals for {} on Meals: a saved meal shows each person's share of their day before it is eaten.", p.name), "meals", None).tier(1),
            );
        }
    }
    r.sections.push(Section {
        title: "The last 7 days".into(),
        note: Some(if w.days_logged == 0 {
            "No meals logged in the last 7 days. Only meals logged on Inventory › Meals are counted; a dash is a day with nothing logged, not a day without food.".into()
        } else {
            "Each day's share of the person's calorie need, from meals logged on Inventory › Meals. A dash is a day with nothing logged for them. Today is not over, so it is not counted as under.".into()
        }),
        lines: vec![],
        table: Some(t),
    });

    // The whole latest emergency, from its first day to its end (or today).
    let latest: Option<(String, String, Option<String>)> = conn
        .query_row(
            "SELECT title, started_on, ended_on FROM stress_event WHERE deleted = 0 AND title LIKE 'Emergency:%' ORDER BY started_on DESC, created_at DESC LIMIT 1",
            [],
            |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)),
        )
        .optional()?;
    match latest {
        None => r.sections.push(Section { title: "The whole emergency".into(), note: Some("This part fills in once an emergency is declared on Emergency home.".into()), ..Default::default() }),
        Some((title, from, to)) => {
            let end = to.clone().unwrap_or_else(|| today.to_string());
            let s = stretch(conn, &from, &end, today)?;
            let mut sum = Table::new(&["Person", "Days logged", "Days under 2/3", "Average share of need"], &[false, true, true, true]);
            for p in &s.people {
                sum.row(vec![p.name.clone(), p.days_logged.to_string(), p.days_under.to_string(), p.average_share.map(|a| format!("{}%", (a * 100.0).round())).unwrap_or_else(|| "—".into())]);
                sum.link_last(0, "meals");
            }
            r.sections.push(Section {
                title: format!("The whole emergency: {title}"),
                note: Some(format!("{from} to {}, {} days; meals logged on {} of them.", to.as_deref().unwrap_or("today (still under way)"), s.dates.len(), s.days_logged)),
                lines: vec![],
                table: Some(sum),
            });
            // Day by day, a row per day with a meal logged, a column per person.
            if s.days_logged > 0 {
                let mut cols: Vec<String> = vec!["Day".into(), "Date".into()];
                cols.extend(s.people.iter().map(|p| p.name.clone()));
                let col_refs: Vec<&str> = cols.iter().map(|c| c.as_str()).collect();
                let mut numeric = vec![false; cols.len()];
                numeric[0] = true;
                let mut d = Table::new(&col_refs, &numeric);
                for (i, date) in s.dates.iter().enumerate() {
                    if s.people.iter().all(|p| p.days[i].is_none()) {
                        continue;
                    }
                    let mut row = vec![(i + 1).to_string(), date.clone()];
                    row.extend(s.people.iter().map(|p| cell(&p.days[i])));
                    d.row(row);
                }
                r.sections.push(Section { title: "The emergency, day by day".into(), note: Some("Days with no meal logged are left out.".into()), lines: vec![], table: Some(d) });
            }
        }
    }
    r.sources.push("Reduced rations: 2/3 of each person's daily energy need (decided; spec, Readiness). Needs from each person's profile (Household).".into());
    Ok(r)
}

// ------------------------------------------------------------ Bug-Out Test runs (audit D2, 2026-12-14)

fn days_word(d: Option<f64>) -> String {
    match d {
        Some(d) if d >= 30.0 => "30+".into(),
        Some(d) => format!("{:.1}", d),
        None => "—".into(),
    }
}

/// Every kept Bug-Out Test run, newest first, with its two answers: is leaving getting safer?
pub fn bugout_runs(conn: &Connection, today: &str) -> Result<Report, InvError> {
    use crate::bugout::evac;
    let mut r = base("bugout_runs", today, "Each Bug-Out Test run, newest first: how long the household lasts if it leaves right now (the kits) and with time to get ready (the kits and the places ticked for bugging out).")?;
    let runs = evac::runs(conn)?;
    let Some(last) = runs.first() else {
        r.need("The Bug-Out Test has never been run.", rec("Run the Bug-Out Test, on foot and by vehicle.", "bugouttest", None).tier(1));
        r.sections.push(Section { title: "No runs yet".into(), note: Some("Each run of the Bug-Out Test is kept here.".into()), ..Default::default() });
        return Ok(r);
    };
    let age = (crate::inventory::parse_date(today)? - crate::inventory::parse_date(&last.run_on)?).whole_days();
    if age > 90 {
        r.need(format!("The last Bug-Out Test was {age} days ago ({}): kits and stock have likely changed since.", last.run_on), rec("Run the Bug-Out Test again.", "bugouttest", None).tier(2));
    }
    if last.now_days.is_some_and(|d| d < 3.0) {
        r.need(
            format!("Leaving right now, the kits last under 72 hours ({} days, {}).", days_word(last.now_days), if last.mode == "foot" { "on foot" } else { "by vehicle" }),
            rec("Pack the kits for at least 72 hours: water, food and critical medicines first.", "kits", Some("Bug-out kits last 72 hours".into())).kind("stock").tier(1),
        );
    }
    r.sections.push(Section {
        title: format!("The last run: {}, {}", last.run_on, if last.mode == "foot" { "on foot" } else { "by vehicle" }),
        note: None,
        lines: vec![format!("Leave right now: {}", last.headline), format!("Time to get ready: {}", last.ready_headline)],
        table: None,
    });
    let mut t = Table::new(&["Date", "Leaving", "Right now, days", "Runs out first", "Time to get ready, days", "Runs out first"], &[false, false, true, false, true, false]);
    for x in &runs {
        t.row(vec![x.run_on.clone(), if x.mode == "foot" { "On foot" } else { "By vehicle" }.into(), days_word(x.now_days), x.now_first.clone().unwrap_or_default(), days_word(x.ready_days), x.ready_first.clone().unwrap_or_default()]);
        t.link_last(0, "bugouttest");
    }
    r.sections.push(Section { title: "Every run".into(), note: Some("Days are the first thing to run out. Compare runs of the same kind (on foot with on foot).".into()), lines: vec![], table: Some(t) });
    Ok(r)
}
