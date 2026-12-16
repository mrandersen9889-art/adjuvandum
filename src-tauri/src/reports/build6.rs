//! Village reports (Phase 9 stage 2; intake E16): designed around the Eight Principles.
//!
//! ```text
//!  this household + what each paired household shares (coverage, offers, needs, skills, work)
//!      ├─► Village coverage            Systems Thinking: one picture of every lifeline
//!      ├─► Gaps no one covers           Resilience: what the whole village lacks
//!      ├─► Who can fill whose gap       Network Science: the ties that close each gap
//!      ├─► Solidarity and Subsidiarity  Communitarianism: each first, then all
//!      ├─► Village SWOT                 Complexity Science: per scenario
//!      ├─► Village simulation           Humility: 2,000 runs, who runs out first, what sharing changes
//!      └─► The Eight Principles in the Village
//! ```
//!
//! Only what households chose to share is used; items, quantities and places never reach
//! this report because they never leave a household.

use super::build::{base, d1};
use super::{rec, Report, Section, Table};
use crate::community::share::{self, Coverage, SkillShare, Worker};
use crate::community::simulate::{self, SimHouse};
use crate::inventory::{parse_date, InvError};
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};

const QA: &str = "Pope Pius XI, Quadragesimo Anno (1931), 79-80: subsidiarity, \"it is an injustice ... to assign to a greater and higher association what lesser and subordinate organizations can do.\"";
const RN: &str = "Pope Leo XIII, Rerum Novarum (1891), 51: men of the same calling joining for mutual help, \"to help each other in the days of need.\"";
const AQUINAS_ORDER: &str = "St Thomas Aquinas, Summa Theologiae II-II, q. 26 (the order of charity): those nearer to us first, without shutting out the rest.";
const MONTE_CARLO: &str = "Nicholas Metropolis and Stanislaw Ulam, \"The Monte Carlo Method,\" Journal of the American Statistical Association 44 (1949): many random runs to see the spread of outcomes.";
const CENSUS: &str = "U.S. Census Bureau, America's Families and Living Arrangements: 2023, table AVG1: about 2.5 people per household (used when a household has not shared its head count).";

/// One household in the village picture: this one, or a paired one as it last shared.
#[derive(Debug, Clone)]
pub struct House {
    pub name: String,
    pub me: bool,
    /// "self", "community" (village) or "cooperation" (fellowship).
    pub level: String,
    pub trust: String,
    pub stale: bool,
    pub days_old: i64,
    pub people: Option<u32>,
    pub coverage: Option<Vec<Coverage>>,
    pub offers: Vec<String>,
    pub needs: Vec<String>,
    pub skills: Vec<SkillShare>,
    pub workers: Vec<Worker>,
    pub group: Option<String>,
}

pub struct Village {
    pub houses: Vec<House>,
    /// Paired households that have shared nothing yet (or whose share was removed at 90 days).
    pub silent: Vec<String>,
    pub peers: Vec<crate::community::peers::PeerView>,
}

pub fn village(conn: &Connection, today: &str) -> Result<Village, InvError> {
    let me = crate::community::identity::me(conn)?;
    let people = conn.query_row(
        "SELECT COUNT(*) FROM person WHERE deleted = 0 AND circle_id = ?1 AND missing_since IS NULL",
        [crate::household::relations::HOUSEHOLD],
        |r| r.get::<_, i64>(0),
    )? as u32;
    let mut houses = vec![House {
        name: me.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| "This household".into()),
        me: true,
        level: "self".into(),
        trust: "confirmed".into(),
        stale: false,
        days_old: 0,
        people: Some(people),
        coverage: Some(share::coverage(conn, today)?),
        offers: share::offers(conn, today)?,
        needs: share::needs(conn, today)?,
        skills: share::skills(conn, true)?,
        workers: share::employability(conn, today)?,
        group: me.as_ref().and_then(|m| m.group_name.clone()),
    }];
    let peers = if me.is_some() { crate::community::peers::list(conn, today)? } else { vec![] };
    let mut silent = vec![];
    for p in peers.iter().filter(|p| p.revoked_on.is_none()) {
        let Some(r) = &p.received else {
            silent.push(p.name.clone());
            continue;
        };
        let s = &r.share;
        houses.push(House {
            name: p.name.clone(),
            me: false,
            level: p.level.clone(),
            trust: p.trust.clone(),
            stale: r.stale,
            days_old: r.days_old,
            people: s.people,
            coverage: s.coverage.clone(),
            offers: s.offers.clone().unwrap_or_default(),
            needs: s.needs.clone().unwrap_or_default(),
            skills: s.skills.clone().unwrap_or_default(),
            workers: s.employability.clone().unwrap_or_default(),
            group: s.group.clone(),
        });
    }
    Ok(Village { houses, silent, peers })
}

fn lifelines() -> Vec<(String, String)> {
    crate::community::requests::lifeline_names()
}

fn cov<'a>(h: &'a House, lname: &str) -> Option<&'a Coverage> {
    h.coverage.as_ref()?.iter().find(|c| c.lifeline == lname)
}

fn status_word(c: Option<&Coverage>) -> String {
    match c {
        None => "not shared".into(),
        Some(c) => match c.status.as_str() {
            "ok" => format!("{} days", d1(c.days)),
            "low" => format!("{} days (low)", d1(c.days)),
            "out" => format!("{} days (under 72 hours)", d1(c.days)),
            _ => "not measured".into(),
        },
    }
}

fn level_word(h: &House) -> &'static str {
    match h.level.as_str() {
        "self" => "this household",
        "cooperation" => "fellowship",
        _ => "village",
    }
}

fn list_or(xs: &[String], none: &str) -> String {
    if xs.is_empty() {
        none.to_string()
    } else {
        xs.join(", ")
    }
}

/// The shared opening: when no household is paired yet, every village report says so.
fn no_village(r: &mut Report, v: &Village) -> bool {
    if v.houses.len() > 1 {
        return false;
    }
    if v.peers.iter().any(|p| p.revoked_on.is_none()) {
        r.need(
            format!("Paired, but nothing received yet from {}.", v.silent.join(", ")),
            rec("Swap news, so what they share reaches this household.", "community", None),
        );
    } else {
        r.need("No household is paired yet: the village is this household alone.", rec("Meet a neighbor household and pair in person (Village › Start here).", "community", Some("Pair with one neighbor household".into())).tier(3));
    }
    true
}

fn stale_needs(r: &mut Report, v: &Village) {
    for h in v.houses.iter().filter(|h| h.stale) {
        r.need(format!("What {} shared is {} days old.", h.name, h.days_old), rec(format!("Swap news with {} again (it is removed at 90 days).", h.name), "community", None));
    }
    for h in v.houses.iter().filter(|h| !h.me && h.trust == "unsure") {
        r.need(format!("Trust with {} has not been reconfirmed in a year: it counts as unsure.", h.name), rec(format!("Reconfirm trust with {} in person.", h.name), "community", None));
    }
}

// ------------------------------------------------------------- coverage

pub fn coverage(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_coverage", today, "Every lifeline across the village at a glance: how many days each household holds, as each last shared it.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    stale_needs(&mut r, &v);
    let mut cols: Vec<String> = vec!["Lifeline".into()];
    cols.extend(v.houses.iter().map(|h| h.name.clone()));
    cols.push("Households sound".into());
    let colrefs: Vec<&str> = cols.iter().map(|s| s.as_str()).collect();
    let mut numeric = vec![false; cols.len()];
    *numeric.last_mut().unwrap() = true;
    let mut t = Table::new(&colrefs, &numeric);
    let sharing = v.houses.iter().filter(|h| h.coverage.is_some()).count();
    for (_, name) in lifelines() {
        let sound = v.houses.iter().filter(|h| cov(h, &name).is_some_and(|c| c.status == "ok")).count();
        let mut row = vec![name.clone()];
        row.extend(v.houses.iter().map(|h| status_word(cov(h, &name))));
        row.push(format!("{sound} of {sharing}"));
        t.row(row);
        let measured = v.houses.iter().filter(|h| cov(h, &name).is_some_and(|c| c.status != "unmeasured")).count();
        if measured > 0 && sound < 2 {
            r.need(
                format!("{name}: {} the village sharing it is sound; one more would mean no single point of failure.", if sound == 0 { "no household in".to_string() } else { "only one household in".to_string() }),
                rec(format!("Raise {name} in this household, or ask the fellowship to plan for it together."), "readiness", Some(format!("Village: a second sound household for {name}"))).tier(2),
            );
        }
    }
    let not_sharing: Vec<String> = v.houses.iter().filter(|h| h.coverage.is_none()).map(|h| h.name.clone()).collect();
    r.sections.push(Section {
        title: "Days per lifeline".into(),
        note: Some(format!("{} households share their coverage{}.", sharing, if not_sharing.is_empty() { String::new() } else { format!("; not shared: {}", not_sharing.join(", ")) })),
        lines: vec![],
        table: Some(t),
    });
    if !v.silent.is_empty() {
        r.sections.push(Section { title: "Nothing received yet".into(), note: None, lines: vec![format!("Paired, but nothing has come in from: {}.", v.silent.join(", "))], table: None });
    }
    Ok(r)
}

// ------------------------------------------------------------- gaps

pub fn gaps(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_gaps", today, "What the whole village lacks: lifelines no household holds soundly, and vital roles no one has taken up.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    let mut lines = vec![];
    for (_, name) in lifelines() {
        let shared: Vec<&House> = v.houses.iter().filter(|h| cov(h, &name).is_some()).collect();
        if shared.is_empty() {
            continue;
        }
        let sound = shared.iter().any(|h| cov(h, &name).is_some_and(|c| c.status == "ok"));
        let measured = shared.iter().any(|h| cov(h, &name).is_some_and(|c| c.status != "unmeasured"));
        if !measured {
            lines.push(format!("{name}: no household has measured it."));
        } else if !sound {
            let best = shared.iter().filter_map(|h| cov(h, &name).and_then(|c| c.days.map(|d| (h.name.clone(), d)))).max_by(|a, b| a.1.total_cmp(&b.1));
            let msg = format!("{name}: no household is sound{}.", best.map(|(n, d)| format!("; the most is {n} with {d:.1} days")).unwrap_or_default());
            r.need(msg.clone(), rec(format!("Plan {name} together with the fellowship: one household building a surplus to share."), "fellowship", Some(format!("Village: cover {name}"))).tier(2));
            lines.push(msg);
        }
    }
    r.sections.push(Section {
        title: "Lifelines".into(),
        note: Some("A gap no one covers is where the village is weakest: no neighbor can lend what none of them holds.".into()),
        lines: if lines.is_empty() { vec!["Every lifeline that is shared is sound in at least one household.".into()] } else { lines },
        table: None,
    });
    // Vital roles: this household's own, and the work shared by the rest.
    let vital: Vec<String> = crate::careers::book().roles.iter().filter(|rl| crate::careers::orientation::VITAL.contains(&rl.key.as_str())).map(|rl| rl.name.clone()).collect();
    let sharing_work = v.houses.iter().filter(|h| !h.workers.is_empty()).count();
    let mut t = Table::new(&["Vital role", "Held in the village by"], &[false, false]);
    let mut none = vec![];
    for role in &vital {
        let who: Vec<String> = v.houses.iter().filter(|h| h.workers.iter().any(|w| w.roles.contains(role))).map(|h| h.name.clone()).collect();
        if who.is_empty() {
            none.push(role.clone());
        }
        t.row(vec![role.clone(), list_or(&who, "no one")]);
    }
    if !none.is_empty() && sharing_work > 1 {
        r.need(format!("Vital roles no one in the village has taken up: {}.", none.join(", ")), rec("Have someone take up one of these roles and train for it (Household › What they bring).", "household", Some(format!("Village: someone to hold the {} role", none[0]))).tier(3));
    }
    r.sections.push(Section {
        title: "Vital roles".into(),
        note: Some(format!("From the work and roles {sharing_work} household{} share{}; a household that does not share its work counts as unknown here.", if sharing_work == 1 { "" } else { "s" }, if sharing_work == 1 { "s" } else { "" })),
        lines: vec![],
        table: Some(t),
    });
    Ok(r)
}

// ------------------------------------------------------------- who can fill whose gap

pub fn fill(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_fill", today, "For each household's gap, the households that could fill it: who has it extra, whose coverage is sound, and who said they can help.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    let map = crate::community::requests::category_lifelines(conn)?;
    let ids: BTreeMap<String, String> = lifelines().into_iter().map(|(i, n)| (n, i)).collect();
    let mut t = Table::new(&["Household", "Short on", "Could fill it", "Why"], &[false, false, false, false]);
    let mut unfilled = vec![];
    for h in &v.houses {
        let mut short: Vec<String> = h.needs.clone();
        for c in h.coverage.iter().flatten().filter(|c| c.status == "low" || c.status == "out") {
            if !short.contains(&c.lifeline) {
                short.push(c.lifeline.clone());
            }
        }
        for lname in short {
            let lid = ids.get(&lname).cloned().unwrap_or_default();
            let mut fillers = vec![];
            for o in v.houses.iter().filter(|o| o.name != h.name) {
                let extra: Vec<&String> = o.offers.iter().filter(|c| map.get(*c).is_some_and(|ls| ls.contains(&lid))).collect();
                if !extra.is_empty() {
                    fillers.push((o.name.clone(), format!("has extra {}", extra.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))));
                } else if let Some(c) = cov(o, &lname).filter(|c| c.status == "ok") {
                    fillers.push((o.name.clone(), format!("{} days of {lname}", d1(c.days))));
                }
            }
            if fillers.is_empty() {
                unfilled.push(format!("{} ({lname})", h.name));
                t.row(vec![h.name.clone(), lname.clone(), "no one yet".into(), "No household shares a surplus or sound coverage here.".into()]);
            } else {
                for (i, (who, why)) in fillers.into_iter().enumerate() {
                    t.row(vec![if i == 0 { h.name.clone() } else { String::new() }, if i == 0 { lname.clone() } else { String::new() }, who, why]);
                }
            }
        }
    }
    // Open requests and their answers.
    let board = crate::community::requests::board(conn, today)?;
    let mut req = Table::new(&["Request", "From", "Answered by"], &[false, false, false]);
    for m in board.mine.iter().filter(|m| m.open) {
        let said: Vec<String> = m.matches.iter().filter(|x| x.strength >= 4).map(|x| x.household.clone()).collect();
        req.row(vec![format!("{}: {}", if m.notice.kind == "need" { "Need" } else { "Offer" }, m.notice.what), "us".into(), list_or(&said, "no answer yet")]);
        req.link_last(0, "community");
    }
    for i in board.incoming.iter().filter(|i| i.open) {
        req.row(vec![
            format!("{}: {}", if i.notice.kind == "need" { "Need" } else { "Offer" }, i.notice.what),
            i.notice.origin_name.clone(),
            if i.my_answer.as_ref().is_some_and(|a| !a.withdrawn) { "us".into() } else { "(not by us)".into() },
        ]);
        req.link_last(0, "community");
    }
    for u in &unfilled {
        r.need(format!("No one can fill this yet: {u}."), rec("Post it as a need to the village, or plan a surplus for it with the fellowship.", "community", None));
    }
    r.sections.push(Section { title: "Gaps and who could fill them".into(), note: Some("A neighbor's surplus first, then a household whose coverage is sound and might spare some.".into()), lines: vec![], table: Some(t) });
    if !req.rows.is_empty() {
        r.sections.push(Section { title: "Open requests".into(), note: None, lines: vec![], table: Some(req) });
    }
    Ok(r)
}

// ------------------------------------------------------------- solidarity and subsidiarity

pub fn solidarity(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_solidarity", today, "Each household first meets its own needs (subsidiarity); then the village helps where one cannot (solidarity), nearest first.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    // Subsidiarity: does each household stand on its own for 72 hours?
    let mut t = Table::new(&["Household", "Circle", "Stands on its own for 72 hours", "Under 72 hours"], &[false, false, false, false]);
    for h in &v.houses {
        let out: Vec<String> = h.coverage.iter().flatten().filter(|c| c.status == "out").map(|c| c.lifeline.clone()).collect();
        let stands = match &h.coverage {
            None => "not shared".to_string(),
            Some(_) if out.is_empty() => "yes".into(),
            Some(_) => "no".into(),
        };
        t.row(vec![h.name.clone(), level_word(h).into(), stands, list_or(&out, "")]);
        if h.me && !out.is_empty() {
            r.need(
                format!("This household falls under 72 hours on {}: it would lean on the village first.", out.join(", ")),
                rec("Bring every lifeline to 72 hours first: the household's own duty before the village's.", "readiness", Some("Every lifeline to 72 hours".into())).tier(1),
            );
        }
    }
    r.sections.push(Section {
        title: "Subsidiarity: each household first".into(),
        note: Some("What a household can do for itself it should not hand to the village; the village steps in for what it cannot.".into()),
        lines: vec![],
        table: Some(t),
    });
    // Solidarity: help both ways in the last year, nearest first.
    let since = (parse_date(today)? - time::Duration::days(365)).to_string();
    let ledger = crate::community::ledger::list(conn, None, today)?;
    let mut s = Table::new(&["Household", "Circle", "Given (a year)", "Received (a year)", "Practiced together"], &[false, false, true, true, true]);
    let mut one_way = vec![];
    for p in v.peers.iter().filter(|p| p.revoked_on.is_none()) {
        let rows: Vec<_> = ledger.iter().filter(|e| e.peer_id == p.id && e.on_date.as_str() >= since.as_str()).collect();
        let given = rows.iter().filter(|e| e.kind != "practice" && e.direction == "given").count();
        let got = rows.iter().filter(|e| e.kind != "practice" && e.direction == "received").count();
        let prac = rows.iter().filter(|e| e.kind == "practice").count();
        if p.level == "cooperation" && (given == 0 || got == 0) {
            one_way.push(p.name.clone());
        }
        s.row(vec![p.name.clone(), if p.level == "cooperation" { "fellowship".into() } else { "village".into() }, given.to_string(), got.to_string(), prac.to_string()]);
    }
    if !one_way.is_empty() {
        r.need(
            format!("In the fellowship, help has not gone both ways this year with {}.", one_way.join(", ")),
            rec("Give or ask for something small, and record it on the Aid ledger: help both ways keeps the tie real.", "community", None),
        );
    }
    let board = crate::community::requests::board(conn, today)?;
    let unanswered: Vec<String> = board.incoming.iter().filter(|i| i.open && i.notice.kind == "need" && i.my_answer.as_ref().is_none_or(|a| a.withdrawn) && !i.we_could.is_empty()).map(|i| format!("{} ({})", i.notice.what, i.notice.origin_name)).collect();
    if !unanswered.is_empty() {
        r.need(format!("Needs this household could help with, not yet answered: {}.", unanswered.join("; ")), rec("Answer \"We can help\" on Village › Records › Requests.", "community", None).tier(3));
    }
    r.sections.push(Section {
        title: "Solidarity: then the village, nearest first".into(),
        note: Some("The fellowship before the wider village, as charity orders those nearest first without shutting out the rest. The ledger keeps no balances: help is not a debt.".into()),
        lines: vec![],
        table: Some(s),
    });
    r.sources.extend([QA.to_string(), RN.to_string(), AQUINAS_ORDER.to_string()]);
    Ok(r)
}

// ------------------------------------------------------------- simulation

fn sim_houses(v: &Village) -> (Vec<SimHouse>, Vec<String>, bool) {
    let ids: BTreeMap<String, String> = lifelines().into_iter().map(|(i, n)| (n, i)).collect();
    let mut out = vec![];
    let mut left_out = vec![];
    let mut guessed = false;
    for h in &v.houses {
        let Some(c) = &h.coverage else {
            left_out.push(h.name.clone());
            continue;
        };
        let days: BTreeMap<String, f64> = c.iter().filter_map(|x| x.days.and_then(|d| ids.get(&x.lifeline).map(|i| (i.clone(), d)))).collect();
        if days.is_empty() {
            left_out.push(h.name.clone());
            continue;
        }
        if h.people.is_none() {
            guessed = true;
        }
        out.push(SimHouse { name: h.name.clone(), people: h.people.map(|p| p.max(1) as f64).unwrap_or(simulate::AVG_HOUSEHOLD), days });
    }
    (out, left_out, guessed)
}

fn pct0(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

/// The scenarios the simulation reports in detail.
const DETAIL: &[&str] = &["flood", "grid_down", "pandemic"];

pub fn sim(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_sim", today, "Two thousand runs of each emergency through the village: the chance each household lasts alone, and with neighbors' leftovers shared.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    let (houses, left_out, guessed) = sim_houses(&v);
    if houses.len() < 2 {
        r.need("Fewer than two households share measured coverage, so there is nothing to simulate together.", rec("Turn on \"Days of coverage per lifeline\" for your paired households, and ask them to do the same.", "community", None));
        return Ok(r);
    }
    let names: BTreeMap<String, String> = lifelines().into_iter().collect();
    let mut sum = Table::new(&["Scenario", "Length (short, likely, long)", "Households lasting alone", "Together"], &[false, false, true, true]);
    let mut details = vec![];
    for s in crate::testrun::engine::scenarios() {
        let d = &s.durations;
        let o = simulate::run(&houses, (d.short.days as f64, d.likely.days as f64, d.long.days as f64), &format!("{today}/{}", s.id));
        sum.row(vec![s.name.clone(), format!("{}, {}, {} days", d.short.days, d.likely.days, d.long.days), format!("{:.1} of {}", o.lasting_alone, houses.len()), format!("{:.1}", o.lasting_together)]);
        if DETAIL.contains(&s.id.as_str()) {
            details.push((s.name.clone(), d.likely.label.clone(), o));
        }
    }
    r.sections.push(Section {
        title: "Every scenario".into(),
        note: Some("The average number of households that last the whole emergency, out of all that share coverage.".into()),
        lines: vec![],
        table: Some(sum),
    });
    let mut weakest: Option<(String, String, f64)> = None;
    for (name, likely, o) in details {
        let mut t = Table::new(&["Household", "Lasts alone", "Lasts together", "Runs out first (alone)", "Median day it fails", "Has leftovers to give"], &[false, true, true, false, true, true]);
        for h in &o.houses {
            t.row(vec![
                h.name.clone(),
                pct0(h.alone),
                pct0(h.together),
                h.first_lifeline.as_ref().map(|l| names.get(l).cloned().unwrap_or_else(|| l.clone())).unwrap_or_else(|| "nothing".into()),
                h.median_first_day.map(|d| format!("{d:.0}")).unwrap_or_else(|| "lasts".into()),
                pct0(h.gives),
            ]);
            if weakest.as_ref().is_none_or(|w| h.together < w.2) {
                weakest = Some((h.name.clone(), name.clone(), h.together));
            }
        }
        r.sections.push(Section { title: format!("{name} (most likely {likely})"), note: None, lines: vec![], table: Some(t) });
    }
    if let Some((h, s, p)) = weakest.filter(|w| w.2 < 0.5) {
        r.need(
            format!("{h} lasts a {} in only {} of runs, even with the village sharing.", s.to_lowercase(), pct0(p)),
            rec(format!("Plan with {h} what would carry it through: a surplus held by the fellowship, or its own stores raised first."), "community", Some(format!("Village: carry {h} through a {}", s.to_lowercase()))).tier(2),
        );
    }
    let mut assumptions = vec![
        format!("Each run draws the length of the emergency between the scenario's short and long lengths, most often the likely one, and each household's real use as {:.0}% faster to {:.0}% slower than planned.", (1.0 - simulate::USE_LOW) * 100.0, (simulate::USE_HIGH - 1.0) * 100.0),
        "Together: each household keeps what it needs for the whole emergency first; only what is left over is shared, in proportion to each household's shortfall.".into(),
        "Only food, water and shelter, and energy (fuel) are shared between households; medicine and the other lifelines stay with the household that holds them.".into(),
        "Days are as each household last shared them, so an old share means old figures.".into(),
    ];
    if guessed {
        assumptions.push("A household that has not shared its head count is taken as 2.5 people (the U.S. average).".into());
    }
    if !left_out.is_empty() {
        assumptions.push(format!("Not in the simulation (no measured coverage shared): {}.", left_out.join(", ")));
    }
    r.sections.push(Section { title: "Assumptions".into(), note: None, lines: assumptions, table: None });
    r.sources.push(MONTE_CARLO.into());
    if guessed {
        r.sources.push(CENSUS.into());
    }
    Ok(r)
}

// ------------------------------------------------------------- SWOT

pub fn swot(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_swot", today, "Strengths, weaknesses, opportunities and threats of the whole village, for each kind of emergency.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    stale_needs(&mut r, &v);
    let teach: Vec<String> = {
        let mut set: BTreeSet<String> = BTreeSet::new();
        for h in &v.houses {
            for w in &h.workers {
                set.extend(w.teaches.iter().cloned());
            }
            for s in h.skills.iter().filter(|s| s.level >= 4) {
                set.insert(s.skill.clone());
            }
        }
        set.into_iter().take(8).collect()
    };
    let offers: Vec<String> = v.houses.iter().flat_map(|h| h.offers.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect();
    let board = crate::community::requests::board(conn, today)?;
    let open_offers: Vec<String> = board.incoming.iter().filter(|i| i.open && i.notice.kind == "offer").map(|i| format!("{} ({})", i.notice.what, i.notice.origin_name)).collect();
    let unsure: Vec<String> = v.houses.iter().filter(|h| !h.me && (h.trust == "unsure" || h.stale)).map(|h| h.name.clone()).collect();
    for s in crate::testrun::engine::scenarios() {
        let len = s.durations.likely.days as f64;
        let mut st = vec![];
        let mut wk = vec![];
        for (_, name) in lifelines() {
            let lasting: Vec<String> = v.houses.iter().filter(|h| cov(h, &name).and_then(|c| c.days).is_some_and(|d| d >= len)).map(|h| h.name.clone()).collect();
            let measured = v.houses.iter().filter(|h| cov(h, &name).and_then(|c| c.days).is_some()).count();
            if measured == 0 {
                continue;
            }
            if lasting.len() >= 2 {
                st.push(format!("{name}: {} households outlast the likely {}.", lasting.len(), s.durations.likely.label));
            } else if lasting.is_empty() {
                wk.push(format!("{name}: no household outlasts the likely {}.", s.durations.likely.label));
            } else {
                wk.push(format!("{name}: only {} outlasts it (a single point of failure).", lasting[0]));
            }
        }
        let first: Vec<String> = v
            .houses
            .iter()
            .filter_map(|h| h.coverage.as_ref()?.iter().filter_map(|c| c.days.map(|d| (c.lifeline.clone(), d))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, d)| *d < len).map(|(l, d)| format!("{} ({l}, day {d:.0})", h.name)))
            .collect();
        if !first.is_empty() {
            wk.push(format!("Run short before the end: {}.", first.join("; ")));
        }
        let mut op = vec![];
        if !offers.is_empty() {
            op.push(format!("Surplus the village shares: {}.", offers.join(", ")));
        }
        if !open_offers.is_empty() {
            op.push(format!("Offers open now: {}.", open_offers.join("; ")));
        }
        if !teach.is_empty() {
            op.push(format!("Skills someone can teach: {}.", teach.join(", ")));
        }
        let mut th: Vec<String> = s.threats.iter().take(3).cloned().collect();
        if !s.removes.is_empty() {
            th.insert(0, format!("It takes away: {}.", s.removes.join(", ")));
        }
        if !unsure.is_empty() {
            th.push(format!("Ties that count as unsure (old news or trust not reconfirmed): {}.", unsure.join(", ")));
        }
        let mut lines = vec![];
        let mut put = |label: &str, xs: Vec<String>| {
            if xs.is_empty() {
                lines.push(format!("{label}: none found."));
            } else {
                for x in xs {
                    lines.push(format!("{label}: {x}"));
                }
            }
        };
        put("Strength", st);
        put("Weakness", wk);
        put("Opportunity", op);
        put("Threat", th);
        r.sections.push(Section { title: format!("{} (likely {})", s.name, s.durations.likely.label), note: None, lines, table: None });
    }
    Ok(r)
}

// ------------------------------------------------------------- the eight principles

fn part(name: &str, score: Option<f64>, detail: impl Into<String>) -> super::build4::Part {
    super::build4::Part { name: name.into(), score: score.map(|s| s.clamp(0.0, 100.0)), detail: detail.into() }
}

fn frac(n: usize, of: usize) -> Option<f64> {
    (of > 0).then(|| n as f64 / of as f64 * 100.0)
}

pub fn principles(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("village_principles", today, "The eight principles at the scale of the village: each scored 0 to 100 from what households share, and said in words.")?;
    let v = village(conn, today)?;
    if no_village(&mut r, &v) {
        return Ok(r);
    }
    let others: Vec<&House> = v.houses.iter().filter(|h| !h.me).collect();
    let live: Vec<&crate::community::peers::PeerView> = v.peers.iter().filter(|p| p.revoked_on.is_none()).collect();
    let n_l = lifelines().len();
    let since = (parse_date(today)? - time::Duration::days(365)).to_string();
    let ledger: Vec<_> = crate::community::ledger::list(conn, None, today)?.into_iter().filter(|e| e.on_date.as_str() >= since.as_str()).collect();
    let target = crate::readiness::target_days(conn)? as f64;
    let sharing = v.houses.iter().filter(|h| h.coverage.is_some()).count();
    let sound_twice = lifelines().iter().filter(|(_, n)| v.houses.iter().filter(|h| cov(h, n).is_some_and(|c| c.status == "ok")).count() >= 2).count();
    let weakest = v.houses.iter().filter_map(|h| h.coverage.as_ref()?.iter().filter_map(|c| c.days).reduce(f64::min)).reduce(f64::min);
    let both_ways = live.iter().filter(|p| ledger.iter().any(|e| e.peer_id == p.id && e.direction == "given" && e.kind != "practice") && ledger.iter().any(|e| e.peer_id == p.id && e.direction == "received" && e.kind != "practice")).count();
    let practiced = live.iter().filter(|p| ledger.iter().any(|e| e.peer_id == p.id && e.kind == "practice")).count();
    let board = crate::community::requests::board(conn, today)?;
    let needs_in: Vec<_> = board.incoming.iter().filter(|i| i.notice.kind == "need").collect();
    let answered = needs_in.iter().filter(|i| i.my_answer.as_ref().is_some_and(|a| !a.withdrawn)).count();
    let fellowship = live.iter().filter(|p| p.level == "cooperation").count();
    let groups = v.houses.iter().filter(|h| h.group.is_some()).count();
    let confirmed = live.iter().filter(|p| p.trust == "confirmed").count();
    let fresh = others.iter().filter(|h| !h.stale).count();
    let skill_kinds: BTreeSet<String> = v.houses.iter().flat_map(|h| h.skills.iter().map(|s| s.skill.clone())).collect();
    let sim = {
        let (houses, _, _) = sim_houses(&v);
        (houses.len() >= 2).then(|| {
            let s = crate::testrun::engine::scenarios().into_iter().find(|s| s.id == "flood");
            s.map(|s| simulate::run(&houses, (s.durations.short.days as f64, s.durations.likely.days as f64, s.durations.long.days as f64), &format!("{today}/flood")))
        })
    }
    .flatten();

    let parts: Vec<(&str, &str, Vec<super::build4::Part>)> = vec![
        ("Systems Thinking", "Prudence", vec![
            part("Households sharing coverage", frac(sharing, v.houses.len()), format!("{sharing} of {}", v.houses.len())),
            part("Lifelines measured somewhere", frac(lifelines().iter().filter(|(_, n)| v.houses.iter().any(|h| cov(h, n).is_some_and(|c| c.status != "unmeasured"))).count(), n_l), "in at least one household"),
        ]),
        ("Resilience", "Fortitude", vec![
            part("Weakest household lifeline against the target", weakest.map(|d| d / target * 100.0), format!("{} of {target:.0} days", d1(weakest))),
            part("Lifelines sound in two households", frac(sound_twice, n_l), format!("{sound_twice} of {n_l}")),
        ]),
        ("Antifragility", "Temperance", vec![part("Households practiced with this year", frac(practiced, live.len()), format!("{practiced} of {}", live.len()))]),
        ("Communitarianism", "Charity and Justice", vec![
            part("Help both ways this year", frac(both_ways, live.len()), format!("{both_ways} of {} households", live.len())),
            part("Needs answered", frac(answered, needs_in.len()), format!("{answered} of {} needs that reached us", needs_in.len())),
        ]),
        ("Ecological Systems", "Piety", vec![
            part("A fellowship inside the village", Some(if fellowship > 0 { 100.0 } else { 0.0 }), format!("{fellowship} household{} in the fellowship", if fellowship == 1 { "" } else { "s" })),
            part("Groups reached (parish, CERT, co-op)", Some(if groups > 0 { 100.0 } else { 0.0 }), format!("{groups} household{} speak{} for a group", if groups == 1 { "" } else { "s" }, if groups == 1 { "s" } else { "" })),
        ]),
        ("Network Science", "Affability", vec![
            part("Trust reconfirmed within the year", frac(confirmed, live.len()), format!("{confirmed} of {}", live.len())),
            part("News fresher than 30 days", frac(fresh, others.len()), format!("{fresh} of {}", others.len())),
        ]),
        ("Complexity Science", "Humility", vec![
            part("Variety of skills shared", Some((skill_kinds.len() as f64 / 20.0 * 100.0).min(100.0)), format!("{} different skills (20 or more scores full)", skill_kinds.len())),
            part(
                "Households lasting a flood together (simulation)",
                sim.as_ref().map(|o| o.lasting_together / o.houses.len() as f64 * 100.0),
                sim.as_ref().map(|o| format!("{:.1} of {}", o.lasting_together, o.houses.len())).unwrap_or_else(|| "needs two households sharing coverage".into()),
            ),
        ]),
        ("Game Theory", "Gratitude", vec![part("Reciprocity: good returned for good", frac(both_ways, live.len().max(1)), "households with help both ways")]),
    ];
    let mut sum = Table::new(&["Principle", "Virtue", "Village score (0-100)"], &[false, false, true]);
    let mut low: Option<(String, f64)> = None;
    for (name, virtue, ps) in &parts {
        let score = super::build4::mean(ps);
        sum.row(vec![name.to_string(), virtue.to_string(), score.map(|s| format!("{s:.0}")).unwrap_or_else(|| "—".into())]);
        if let Some(s) = score {
            if low.as_ref().is_none_or(|l| s < l.1) {
                low = Some((name.to_string(), s));
            }
        }
        let mut t = Table::new(&["Part", "Score (0-100)", "From"], &[false, true, false]);
        for p in ps {
            t.row(vec![p.name.clone(), p.score.map(|s| format!("{s:.0}")).unwrap_or_else(|| "—".into()), p.detail.clone()]);
            if p.score.is_some_and(|s| s < 34.0) {
                r.need(format!("{name} in the village: {} is low ({}).", p.name.to_lowercase(), p.detail), rec(format!("Raise {} with the village ({name}).", p.name.to_lowercase()), "community", None).tier(3));
            }
        }
        r.sections.push(Section { title: format!("{name} ({virtue})"), note: None, lines: vec![], table: Some(t) });
    }
    r.sections.insert(
        0,
        Section {
            title: "The eight at a glance".into(),
            note: Some(low.map(|(n, s)| format!("Weakest in the village now: {n} ({s:.0}).")).unwrap_or_else(|| "Share more with paired households to score the principles.".into())),
            lines: vec![],
            table: Some(sum),
        },
    );
    r.sources.push("The principles in full: About › Principles.".into());
    r.sources.extend([QA.to_string(), RN.to_string()]);
    Ok(r)
}
