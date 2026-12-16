//! Batch H reports: Complexity Science at the household level.
//!
//! ```text
//! household_system (needs, backups) ──► Cascades: if this fails, what fails next, round by round
//! pathways per need ──────────────────► Diversity of sources: Shannon index of the kinds of way
//! test_run + hazard_trigger + skills,
//!   pathways, goods, adults ──────────► Specified and general resilience (each 0-100, with parts)
//! drill_log.minutes ──────────────────► Practice loop: drill times over time
//! lifelines + test_run + triggers ────► Tipping points: margin before each first failure
//! cynefin on reviews ─────────────────► Kinds of situation: domains met, and whether plans fit
//! ```

use super::build::{base, d1};
use super::{rec, Report, Section, Series, Table, Trend};
use crate::complexity::{self, DOMAINS};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::{parse_date, InvError};
use rusqlite::Connection;
use std::collections::BTreeMap;

const SHANNON: &str = "Claude E. Shannon, \"A Mathematical Theory of Communication,\" Bell System Technical Journal 27 (1948).";
const CYNEFIN: &str = "David J. Snowden and Mary E. Boone, \"A Leader's Framework for Decision Making,\" Harvard Business Review (November 2007).";

// --------------------------------------------------------------- cascades

pub fn cascades(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("cascades", today, "What fails next when one thing fails: power, water, fuel, a service or a person; and what backups keep running.")?;
    let all = complexity::cascades(conn)?;
    let systems = complexity::systems(conn)?;
    if systems.is_empty() {
        r.need("List the household's systems under Readiness › What depends on what.", rec("List the household's systems and what each depends on (Readiness › What depends on what).", "readiness", None));
    }
    for c in &all {
        for f in c.fails.iter().filter(|f| f.vital) {
            r.need(
                format!("If {} fails, {} goes down with no backup; it is vital.", c.input, f.system),
                rec(format!("Give {} a backup that doesn't depend on {}.", f.system, c.input), "readiness", Some(format!("{}: a backup that runs without {}", f.system, c.input))).kind("dependency").tier(1),
            );
        }
        if c.depth >= 2 {
            let chain: Vec<String> = (1..=c.depth).filter_map(|n| c.fails.iter().find(|f| f.round == n).map(|f| f.system.clone())).collect();
            r.need(
                format!("A chain: {} → {}.", c.input, chain.join(" → ")),
                rec(format!("Break the chain from {} at its first link: a backup for {}.", c.input, chain.first().cloned().unwrap_or_default()), "readiness", None),
            );
        }
    }
    let mut summary = Table::new(&["If this fails", "Systems down", "Vital down", "Rounds", "Kept running by a backup"], &[false, true, true, true, true]);
    for c in &all {
        summary.row(vec![
            c.input.clone(),
            c.fails.len().to_string(),
            c.fails.iter().filter(|f| f.vital).count().to_string(),
            c.depth.to_string(),
            c.covered.len().to_string(),
        ]);
    }
    r.sections.push(Section {
        title: "Each failure at a glance".into(),
        note: Some("Widest first. A round is one step along the chain: round 2 fails because something in round 1 did.".into()),
        lines: vec![],
        table: Some(summary),
    });
    for c in all.iter().filter(|c| !c.fails.is_empty() || !c.covered.is_empty()) {
        let mut t = Table::new(&["System", "Round", "Why", "Vital"], &[false, true, false, false]);
        for f in &c.fails {
            t.row(vec![f.system.clone(), f.round.to_string(), f.because.clone(), if f.vital { "Yes".into() } else { String::new() }]);
        }
        r.sections.push(Section {
            title: format!("If {} fails", c.input),
            note: None,
            lines: c.covered.iter().map(|k| format!("{} keeps running on {}.", k.system, k.by)).collect(),
            table: (!t.rows.is_empty()).then_some(t),
        });
    }
    let lone: Vec<String> = systems.iter().filter(|s| s.input.needs.is_empty()).map(|s| s.input.name.clone()).collect();
    if !lone.is_empty() {
        r.sections.push(Section {
            title: "Systems with no needs listed".into(),
            note: Some("These never fail in a cascade until their needs are listed.".into()),
            lines: lone,
            table: None,
        });
    }
    Ok(r)
}

// ------------------------------------------------------------- diversity

/// Shannon's index H = −Σ p·ln p over the kinds of way, and H scaled to 0-100
/// against its largest value for the five kinds (stored, produced, skill, community, grid).
pub fn shannon(counts: &[usize]) -> (f64, f64) {
    let total: usize = counts.iter().sum();
    if total == 0 {
        return (0.0, 0.0);
    }
    let h: f64 = counts.iter().filter(|&&c| c > 0).map(|&c| c as f64 / total as f64).map(|p| -p * p.ln()).sum();
    (h, (h / 5f64.ln() * 100.0).round())
}

pub const KINDS: &[(&str, &str)] = &[("stored", "stored"), ("produced", "produced"), ("skill", "skill"), ("community", "community"), ("grid", "grid")];

pub fn diversity(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("diversity", today, "How varied the ways are that meet each need: a mix of kinds is harder to knock out than many of one kind.")?;
    let rd = crate::readiness::compute(conn, today)?;
    let needs = crate::planning::pathways(conn, &rd)?;
    let mut t = Table::new(&["Need", "Ways", "Kinds", "Diversity (0-100)", "Evenness", "Most are"], &[false, true, true, true, true, false]);
    for n in &needs {
        let counts: Vec<usize> = KINDS.iter().map(|(k, _)| n.pathways.iter().filter(|p| p.kind == *k).count()).collect();
        let kinds = counts.iter().filter(|&&c| c > 0).count();
        let (h, score) = shannon(&counts);
        let evenness = if kinds >= 2 { format!("{:.2}", h / (kinds as f64).ln()) } else { "—".into() };
        let most = counts.iter().enumerate().max_by_key(|(_, c)| **c).filter(|(_, c)| **c > 0).map(|(i, _)| KINDS[i].1.to_string()).unwrap_or_default();
        match kinds {
            0 => r.need(
                format!("{}: no way to meet it is recorded.", n.name),
                rec(format!("Record how the household meets {} (Readiness › Pathways).", n.name.to_lowercase()), "readiness", None),
            ),
            1 => r.need(
                format!("{}: every way is {}; one kind of failure could take them all. Add a different kind.", n.name, most),
                rec(format!("Add a way to meet {} that isn't {}.", n.name.to_lowercase(), most.to_lowercase()), "readiness", Some(format!("{}: a second kind of way", n.name))).kind("pathway").tier(1),
            ),
            _ => {}
        }
        t.row(vec![n.name.clone(), n.pathways.len().to_string(), kinds.to_string(), format!("{score:.0}"), evenness, most]);
    }
    r.sections.push(Section {
        title: "Kinds of way, need by need".into(),
        note: Some("Kinds: stored, produced, skill, community, grid. Diversity is Shannon's index against its most (all five kinds, evenly). Evenness (0-1) shows how evenly the kinds that are present share the load.".into()),
        lines: vec![],
        table: Some(t),
    });
    r.sources.push(SHANNON.into());
    Ok(r)
}

// ------------------------------------------------------- resilience (R3)

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub name: String,
    pub score: Option<f64>,
    pub detail: String,
}

pub fn mean(parts: &[Part]) -> Option<f64> {
    let xs: Vec<f64> = parts.iter().filter_map(|p| p.score).collect();
    (!xs.is_empty()).then(|| (xs.iter().sum::<f64>() / xs.len() as f64).round())
}

/// The latest saved Hunker-Down run per scenario: (scenario, run_on, days, first failure, what fails first).
pub fn latest_runs(conn: &Connection) -> Result<Vec<(String, String, i64, Option<f64>, Option<(String, i64)>)>, InvError> {
    let rows = conn
        .prepare("SELECT scenario, run_on, duration_days, first_failure, result FROM test_run WHERE deleted = 0 ORDER BY run_on DESC, created_at DESC")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<f64>>(3)?, r.get::<_, String>(4)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for (s, on, days, ff, json) in rows {
        if seen.insert(s.clone()) {
            let first = serde_json::from_str::<serde_json::Value>(&json)
                .ok()
                .and_then(|v| v["failures"].get(0).map(|f| (f["name"].as_str().unwrap_or("").to_string(), f["day"].as_i64().unwrap_or(0))));
            out.push((s, on, days, ff, first));
        }
    }
    Ok(out)
}

pub fn specified_parts(conn: &Connection, today: &str) -> Result<Vec<Part>, InvError> {
    let scen = crate::people::scenarios();
    let year_ago = (parse_date(today)? - time::Duration::days(365)).to_string();
    let runs: Vec<_> = latest_runs(conn)?.into_iter().filter(|r| r.1 >= year_ago).collect();
    let survived = runs.iter().filter(|r| r.3.is_none_or(|d| d >= r.2 as f64)).count();
    let trig = complexity::triggers(conn)?;
    let set = trig.iter().filter(|t| t.set).count();
    let plans = crate::emergency::plans(conn, today)?;
    let both = plans.iter().filter(|p| !p.input.steps.is_empty() && !p.input.after_steps.is_empty()).count();
    // Gaps a goal on pace is closing count partly (user decision 2026-11-24).
    let gaps: Vec<String> = crate::readiness::compute(conn, today)?.lifelines.into_iter().filter(|l| l.status == "out" || l.status == "low").map(|l| l.id).collect();
    let goals_now = crate::planning::underway(conn, today)?;
    let by_line = crate::planning::underway_by_lifeline(&goals_now);
    let covered: f64 = gaps.iter().filter_map(|g| by_line.get(g)).map(|u| u.credit).sum();
    let on_pace = gaps.iter().filter(|g| by_line.get(*g).is_some_and(|u| u.state == "on_pace")).count();
    Ok(vec![
        Part {
            name: "Scenarios tested and outlasted".into(),
            score: (!scen.is_empty()).then(|| survived as f64 / scen.len() as f64 * 100.0),
            detail: format!("{survived} of {} scenarios run in the last year, likely case lasting the whole run ({} run in all).", scen.len(), runs.len()),
        },
        Part {
            name: "Hazard triggers set".into(),
            score: (!trig.is_empty()).then(|| set as f64 / trig.len() as f64 * 100.0),
            detail: format!("{set} of {} triggers have both a line and an action.", trig.len()),
        },
        Part {
            name: "Plans with both step lists".into(),
            score: (!plans.is_empty()).then(|| both as f64 / plans.len() as f64 * 100.0),
            detail: format!("{both} of {} plans say what to do when it hits and afterward.", plans.len()),
        },
        Part {
            name: "Gaps being closed by goals on pace".into(),
            score: (!gaps.is_empty()).then(|| covered / gaps.len() as f64 * 100.0),
            detail: if gaps.is_empty() {
                "No lifeline is under target.".into()
            } else {
                format!("{on_pace} of {} lifelines under target have a goal on pace; counted by how much of each goal is done.", gaps.len())
            },
        },
    ])
}

/// Kinds of goods to share or trade that count toward general resilience at full marks.
pub const GOODS_FULL: usize = 3;

pub fn general_parts(conn: &Connection, today: &str) -> Result<Vec<Part>, InvError> {
    let rd = crate::readiness::compute(conn, today)?;
    let needs = crate::planning::pathways(conn, &rd)?;
    let skilled: usize = needs.iter().filter(|n| n.pathways.iter().any(|p| p.kind == "skill" && p.source == "skill")).count();
    let ways = if needs.is_empty() { None } else { Some(needs.iter().map(|n| n.score as f64).sum::<f64>() / needs.len() as f64) };
    let goods: usize = conn.query_row(
        "SELECT COUNT(*) FROM product WHERE deleted = 0 AND active = 1 AND (held_for IN ('giving_reserve', 'lendable')
           OR lower(name) LIKE '%cash%' OR lower(name) LIKE '%coin%' OR lower(name) LIKE '%silver%' OR lower(name) LIKE '%barter%')",
        [],
        |r| r.get::<_, i64>(0),
    )? as usize;
    let t = parse_date(today)?;
    let people = conn
        .prepare("SELECT birth_date, needs_care, emancipated FROM person WHERE deleted = 0 AND circle_id = ?1")?
        .query_map([HOUSEHOLD], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)? == 1, r.get::<_, i64>(2)? == 1)))?
        .collect::<Result<Vec<_>, _>>()?;
    let able = people
        .iter()
        .filter(|(b, care, em)| {
            let age = b.as_deref().and_then(|b| parse_date(b).ok()).map(|b| crate::profile::age_years(b, t));
            !care && crate::household::stages::is_adult(age, *em)
        })
        .count();
    Ok(vec![
        Part {
            name: "Skills across the needs".into(),
            score: (!needs.is_empty()).then(|| skilled as f64 / needs.len() as f64 * 100.0),
            detail: format!("{skilled} of {} needs have someone at home practiced in a skill that meets it.", needs.len()),
        },
        Part {
            name: "Independent ways per need".into(),
            score: ways,
            detail: "The average of each need's pathway score (a third for each independent way, up to three).".into(),
        },
        Part {
            name: "Goods to share or trade, and cash".into(),
            score: Some(goods.min(GOODS_FULL) as f64 / GOODS_FULL as f64 * 100.0),
            detail: format!("{goods} items held for giving or lending, or named as cash, coin, silver or barter goods (full marks at {GOODS_FULL})."),
        },
        Part {
            name: "Able adults".into(),
            score: (!people.is_empty()).then(|| able as f64 / people.len() as f64 * 100.0),
            detail: format!("{able} of {} household members are adults who don't need ongoing care.", people.len()),
        },
    ])
}

pub fn resilience(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base(
        "resilience",
        today,
        "Two kinds of readiness: specified, for the disasters the household has named and tested; general, for the ones nobody foresaw.",
    )?;
    let spec = specified_parts(conn, today)?;
    let gen = general_parts(conn, today)?;
    let (s, g) = (mean(&spec), mean(&gen));
    let fmt = |x: Option<f64>| x.map(|v| format!("{v:.0}")).unwrap_or_else(|| "—".into());
    for p in spec.iter().chain(gen.iter()) {
        if p.score.is_some_and(|v| v < 34.0) {
            let (screen, what) = match p.name.as_str() {
                "Scenarios tested and outlasted" => ("testrun", "Run the likely scenarios on Hunker-Down Test and fix what fails first."),
                "Hazard triggers set" => ("plans", "Set a watch line and an action for each hazard trigger."),
                "Plans with both step lists" => ("plans", "Write both step lists, When it hits and Afterward, for each plan."),
                "Gaps being closed by goals on pace" => ("goals", "Set a goal for each lifeline under target, and keep it on pace."),
                "Skills across the needs" => ("skills", "Practice a skill for each basic need, and log it."),
                "Independent ways per need" => ("readiness", "Add independent ways to meet the thinnest needs."),
                "Goods to share or trade, and cash" => ("inventory", "Mark goods for giving or lending, and keep some cash, coin or barter goods."),
                _ => ("household", "Prepare more of the household's adults to act (skills, health, practice)."),
            };
            r.need(format!("{}: {}", p.name, p.detail), rec(what, screen, Some(format!("Raise {}", p.name.to_lowercase()))).tier(2));
        }
    }
    if let (Some(s), Some(g)) = (s, g) {
        if s - g >= 30.0 {
            r.need(
                "Ready for the named disasters but thin against surprises: build general resilience (skills, varied ways, able hands).",
                rec("Build general resilience: practice skills, add different kinds of ways, and strengthen ties.", "skills", Some("Build general resilience".into())).tier(3),
            );
        } else if g - s >= 30.0 {
            r.need(
                "Broadly capable, but the named disasters are untested: run them on Hunker-Down Test and set the triggers.",
                rec("Run the likely scenarios on Hunker-Down Test, then set the triggers.", "testrun", None),
            );
        }
    }
    for (title, parts, total) in [("Specified resilience", &spec, s), ("General resilience", &gen, g)] {
        let mut t = Table::new(&["Part", "Score (0-100)", "From"], &[false, true, false]);
        for p in parts.iter() {
            t.row(vec![p.name.clone(), fmt(p.score.map(f64::round)), p.detail.clone()]);
        }
        r.sections.push(Section { title: format!("{title}: {}", fmt(total)), note: None, lines: vec![], table: Some(t) });
    }
    Ok(r)
}

// ---------------------------------------------------------- practice (R4)

pub fn practice(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("practice", today, "Whether practice is making the household faster: each drill's time, from the first time to the latest.")?;
    let drills = crate::emergency::drills(conn, today)?;
    let mut t = Table::new(&["Drill", "Times practiced", "First (min)", "Latest (min)", "Best (min)", "Change"], &[false, true, true, true, true, false]);
    let mut series = vec![];
    for d in &drills {
        // Oldest first, timed only.
        let mut timed: Vec<(String, f64)> = d.logs.iter().filter_map(|l| l.minutes.map(|m| (l.done_at[..10].to_string(), m))).collect();
        timed.reverse();
        if d.overdue {
            r.need(format!("{}: due since {}.", d.input.name, d.input.next_due), rec(format!("Run the {} drill this week, timed, and log it.", d.input.name), "plans", None));
        }
        if d.logs.is_empty() {
            continue;
        }
        if timed.is_empty() {
            r.need(format!("{}: practiced but never timed. Time it next run to see the loop.", d.input.name), rec("Time every drill run, start to finish, and enter the minutes.", "plans", None));
            t.row(vec![d.input.name.clone(), d.logs.len().to_string(), "—".into(), "—".into(), "—".into(), "Not timed".into()]);
            continue;
        }
        let first = timed[0].1;
        let latest = timed[timed.len() - 1].1;
        let best = timed.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
        let change = if timed.len() < 2 {
            "One time so far".to_string()
        } else {
            let prev = timed[timed.len() - 2].1;
            if latest > prev {
                r.need(
                    format!("{}: slower than last time ({prev:.0} → {latest:.0} min). Ask why in the review.", d.input.name),
                    rec(format!("Ask why the {} drill was slower in its review, and change one thing.", d.input.name), "plans", None),
                );
            }
            if latest < first { format!("{:.0} min faster than the first", first - latest) } else if latest > first { format!("{:.0} min slower than the first", latest - first) } else { "Same as the first".into() }
        };
        t.row(vec![d.input.name.clone(), d.logs.len().to_string(), format!("{first:.0}"), format!("{latest:.0}"), format!("{best:.0}"), change]);
        if timed.len() >= 2 {
            series.push(Series { label: d.input.name.clone(), points: timed });
        }
    }
    if drills.iter().all(|d| d.logs.is_empty()) {
        r.need(
            "No drill has been practiced yet. The loop starts with the first timed run.",
            rec("Run the first drill, timed, and log it.", "plans", Some("Run and time the first drill".into())).tier(2),
        );
    }
    r.sections.push(Section {
        title: "Drill times".into(),
        note: Some("Practice, then time, then review: a loop that should bring times down and confidence up.".into()),
        lines: vec![],
        table: (!t.rows.is_empty()).then_some(t),
    });
    if !series.is_empty() {
        let since_last = series.iter().map(|s| (s.label.clone(), s.points[s.points.len() - 1].1 - s.points[s.points.len() - 2].1)).collect();
        r.trend = Some(Trend { title: "Minutes per drill, practice by practice".into(), unit: "min".into(), series, since_last });
    }
    Ok(r)
}

// ----------------------------------------------------------- tipping (R5)

/// The floor every lifeline should clear: 72 hours.
pub const FLOOR_DAYS: f64 = 3.0;

pub fn tipping(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("tipping", today, "How close the household is to each point where things tip from coping to failing, and what line to watch for it.")?;
    let rd = crate::readiness::compute(conn, today)?;
    let mut t = Table::new(&["Lifeline", "Days", "Above the 72-hour floor", "Above the target", "Set by"], &[false, true, true, true, false]);
    let mut nearest: Option<(String, f64)> = None;
    for l in &rd.lifelines {
        let Some(days) = l.days else {
            t.row(vec![l.name.clone(), "—".into(), "—".into(), "—".into(), "Not measured".into()]);
            continue;
        };
        let floor = days - FLOOR_DAYS;
        let target = days - rd.target_days as f64;
        if nearest.as_ref().is_none_or(|(_, m)| floor < *m) {
            nearest = Some((l.name.clone(), floor));
        }
        if floor < 0.0 {
            r.need(
                format!("{}: past the tipping point already, {} days short of 72 hours.", l.name, d1(Some(-floor))),
                rec(format!("Bring {} above 72 hours first: it is past its tipping point.", l.name), "readiness", Some(format!("{}: reach 72 hours", l.name))).kind("stock").tier(1),
            );
        }
        t.row(vec![l.name.clone(), d1(Some(days)), d1(Some(floor)), d1(Some(target)), l.limiting.clone().unwrap_or_default()]);
    }
    if let Some((name, m)) = &nearest {
        if *m >= 0.0 {
            r.need(
                format!("Nearest tipping point: {name}, {} days above the 72-hour floor.", d1(Some(*m))),
                rec(format!("Widen the margin on {name}: it is the closest to tipping."), "readiness", Some(format!("{name}: a wider margin"))).kind("stock").tier(1),
            );
        }
    }
    r.sections.push(Section {
        title: "Margin before each lifeline fails".into(),
        note: Some("A margin is the days left before a line is crossed. Negative means it is already crossed.".into()),
        lines: vec![],
        table: Some(t),
    });
    // Each scenario's last run, and the trigger lines tied to it through a plan.
    let scen: BTreeMap<String, String> = crate::people::scenarios().into_iter().map(|s| (s.id, s.name)).collect();
    let plans = crate::emergency::plans(conn, today)?;
    let trig = complexity::triggers(conn)?;
    let mut t2 = Table::new(&["Scenario", "Last run", "Length (days)", "First failure", "Watch for"], &[false, false, true, false, false]);
    for (s, on, days, _ff, first) in latest_runs(conn)? {
        let lines: Vec<String> = trig
            .iter()
            .filter(|x| x.set && x.input.plan_id.as_ref().is_some_and(|pid| plans.iter().any(|p| &p.id == pid && p.input.scenarios.contains(&s))))
            .map(|x| format!("{}: {}", x.input.hazard, x.input.line.clone().unwrap_or_default()))
            .collect();
        let ff = first.map(|(n, d)| format!("{n}, day {d}")).unwrap_or_else(|| "None in the run".into());
        t2.row(vec![scen.get(&s).cloned().unwrap_or(s), on, days.to_string(), ff, if lines.is_empty() { "No trigger tied to it".into() } else { lines.join("; ") }]);
    }
    if !t2.rows.is_empty() {
        r.sections.push(Section {
            title: "Each scenario's last Hunker-Down run".into(),
            note: Some("Tie a trigger to a plan for the scenario to see the line to watch here.".into()),
            lines: vec![],
            table: Some(t2),
        });
    }
    let set: Vec<String> = trig.iter().filter(|x| x.set).map(|x| format!("{}: watch {}; at {}, {}", x.input.hazard, x.input.watch.clone().unwrap_or_else(|| "—".into()), x.input.line.clone().unwrap_or_default(), x.input.action.clone().unwrap_or_default())).collect();
    let unset: Vec<&str> = trig.iter().filter(|x| !x.set).map(|x| x.input.hazard.as_str()).collect();
    if !unset.is_empty() {
        r.need(format!("Triggers without a line or an action: {}.", unset.join(", ")), rec("Set a watch line and an action for each hazard trigger, while it's calm.", "plans", None));
    }
    r.sections.push(Section { title: "Trigger lines".into(), note: None, lines: set, table: None });
    Ok(r)
}

// ---------------------------------------------------------- domains (P3)

/// Where each kind's "The household has" figure comes from.
fn domain_screen(k: &str) -> &'static str {
    match k {
        "clear" => "plans",
        "complicated" => "skills",
        "complex" => "readiness",
        _ => "plans",
    }
}

/// The recommended step when a kind's plans don't fit yet.
fn domain_step(k: &str) -> &'static str {
    match k {
        "clear" => "Write the steps for each plan, When it hits and Afterward, so a clear situation has a plan to follow.",
        "complicated" => "Bring at least one skill to Proficient, or name an expert among your contacts, for the situations that need expertise.",
        "complex" => "Add a second independent way for half the needs, and log a practice stressor: small, safe trials.",
        _ => "Practice at least half the drills each year, so the first moves in chaos are automatic.",
    }
}

pub fn domains(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("domains", today, "The kinds of situation the household has met, and whether its plans fit them.")?;
    let mut rows: Vec<(String, String, String)> = vec![]; // (domain, date, what)
    for (sql, what) in [
        ("SELECT cynefin, COALESCE(ended_on, started_on), title FROM stress_event WHERE deleted = 0 AND cynefin IS NOT NULL", "Emergency"),
        ("SELECT cynefin, on_date, what_happened FROM after_action WHERE deleted = 0 AND cynefin IS NOT NULL", "Review"),
        ("SELECT l.cynefin, substr(l.done_at, 1, 10), d.name FROM drill_log l JOIN drill d ON d.id = l.drill_id WHERE l.deleted = 0 AND l.cynefin IS NOT NULL", "Drill"),
    ] {
        for row in conn.prepare(sql)?.query_map([], |x| Ok((x.get::<_, String>(0)?, x.get::<_, String>(1)?, x.get::<_, String>(2)?)))? {
            let (d, on, title) = row?;
            rows.push((d, on, format!("{what}: {}", title.chars().take(80).collect::<String>())));
        }
    }
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    // What fits each domain, checked against the household's data.
    let plans = crate::emergency::plans(conn, today)?;
    let with_steps = plans.iter().filter(|p| !p.input.steps.is_empty()).count();
    let skilled: i64 = conn.query_row(
        "SELECT COUNT(*) FROM person_skill ps JOIN person p ON p.id = ps.person_id WHERE ps.deleted = 0 AND p.deleted = 0 AND ps.level >= 3",
        [],
        |x| x.get(0),
    )?;
    let rd = crate::readiness::compute(conn, today)?;
    let needs = crate::planning::pathways(conn, &rd)?;
    let two_ways = needs.iter().filter(|n| n.independent >= 2).count();
    let practice: i64 = conn.query_row(
        "SELECT COUNT(*) FROM drill_log l JOIN drill d ON d.id = l.drill_id WHERE l.deleted = 0 AND d.kind = 'practice'",
        [],
        |x| x.get(0),
    )?;
    let drills = crate::emergency::drills(conn, today)?;
    let year_ago = (parse_date(today)? - time::Duration::days(365)).to_string();
    let practiced = drills.iter().filter(|d| d.input.kind == "drill" && d.logs.iter().any(|l| l.done_at[..10] >= *year_ago)).count();
    let all_drills = drills.iter().filter(|d| d.input.kind == "drill").count();
    let fit = |k: &str| -> (bool, String) {
        match k {
            "clear" => (with_steps > 0, format!("{with_steps} of {} plans have written steps.", plans.len())),
            "complicated" => (skilled > 0, format!("{skilled} skills held at Proficient or above in the household.")),
            "complex" => (
                two_ways * 2 >= needs.len().max(1) && practice > 0,
                format!("{two_ways} of {} needs have two or more independent ways; {practice} practice stressors logged.", needs.len()),
            ),
            _ => (all_drills > 0 && practiced * 2 >= all_drills, format!("{practiced} of {all_drills} drills practiced in the last year.")),
        }
    };
    let mut t = Table::new(&["Kind", "Times met", "What fits it", "The household has", "Fits"], &[false, true, false, false, false]);
    for (k, name, _, fits) in DOMAINS {
        let n = rows.iter().filter(|x| x.0 == *k).count();
        let (ok, has) = fit(k);
        if n > 0 && !ok {
            r.need(
                format!("Met {name} situations {n} time{} but the plans don't fit them yet: {}", if n == 1 { "" } else { "s" }, fits.to_lowercase()),
                rec(domain_step(k), domain_screen(k), Some(format!("Ready for {} situations", name.to_lowercase()))).tier(2),
            );
        }
        t.row(vec![name.to_string(), n.to_string(), fits.to_string(), has, if ok { "Yes".into() } else { "Not yet".into() }]);
        // "The household has" links to where its figure comes from (batch R).
        t.link_last(3, domain_screen(k));
    }
    if rows.is_empty() {
        r.need(
            "No review names its kind of situation yet. It's optional, on the end-of-emergency, drill and Hunker-Down reviews.",
            rec("Name the kind of situation on the next drill or Hunker-Down review.", "testrun", None),
        );
    }
    r.sections.push(Section {
        title: "The four kinds, and the fit".into(),
        note: Some("Clear: follow the plan. Complicated: find the expert. Complex: try small, safe steps and watch. Chaotic: act first to stop the harm, then think.".into()),
        lines: vec![],
        table: Some(t),
    });
    let mut t2 = Table::new(&["Date", "Kind", "What"], &[false, false, false]);
    for (d, on, what) in rows.iter().take(30) {
        t2.row(vec![on.clone(), complexity::domain_name(d).to_string(), what.clone()]);
    }
    if !t2.rows.is_empty() {
        r.sections.push(Section { title: "Reviews that name a kind".into(), note: None, lines: vec![], table: Some(t2) });
    }
    r.sources.push(CYNEFIN.into());
    Ok(r)
}
