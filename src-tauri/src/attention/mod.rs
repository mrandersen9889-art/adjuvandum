//! Batch B (2026-11-23): what needs attention now, in two lists, for the
//! opening window and the "!" buttons with live counts.
//!
//! Nothing new is measured here. Each line reuses a figure the app already
//! works out (readiness lifelines, lots and their dates, tasks, goals, drills,
//! careers roles, help exchanged), sorted by the household's agreed rules:
//!
//! ```text
//! CRITICAL (red "!")                      CAUTION (yellow "!")
//! emergency declared, not ended           tasks due within 7 days
//! water under 3 days                      lots expiring within 30 days
//! a lifeline under 3 days                 goal check-ins due
//! expired food, water or medicine         water or a lifeline at 3 to 14 days
//! overdue tasks                           a drill or practice due
//! a prescription under 7 days             a medicine at 7 to 30 days, or a refill
//!                                           due within 7 days (supplements: caution only)
//! slipping goals (behind or overdue)      ties that count as unsure until reconfirmed
//! vital roles nobody holds (in an         vital roles nobody holds (one line,
//!   emergency)                              ordinary times)
//! ```
//!
//! There is no dismissing and no snoozing here: a line leaves only when the
//! thing itself is dealt with. The interface asks again after every save and
//! once at midnight (no polling).

#[cfg(test)]
mod tests;

use crate::household::relations::HOUSEHOLD;
use crate::inventory::{parse_date, InvError};
use crate::rhythm::{last_good, tasks};
use crate::{careers, emergency, planning, readiness};
use rusqlite::Connection;
use serde::Serialize;
use time::Duration;

/// A lifeline under this many days is critical (the 72-hour floor).
pub const CRITICAL_DAYS: f64 = 3.0;
/// From the floor up to this many days is a caution.
pub const CAUTION_DAYS: f64 = 14.0;
/// Tasks due within this many days are a caution.
pub const TASK_SOON_DAYS: i64 = 7;
/// Lots good for no more than this many days are a caution.
pub const EXPIRING_DAYS: i64 = 30;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    /// Stable identity, for lists and tests.
    pub key: String,
    /// "emergency", "water", "lifeline", "expired", "task", "role", "goal",
    /// "expiring", "checkin", "drill", "tie", "medicine" or "community".
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// The screen where it is dealt with, and a record to open there.
    pub screen: String,
    pub product_id: Option<String>,
    pub goal_id: Option<String>,
    pub person_id: Option<String>,
    /// A tie line: the window offers "Reconfirmed with them".
    pub reconfirm: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    pub today: String,
    pub critical: Vec<Alert>,
    pub caution: Vec<Alert>,
}

fn alert(key: String, kind: &str, title: String, detail: String, screen: &str) -> Alert {
    Alert { key, kind: kind.into(), title, detail, screen: screen.into(), product_id: None, goal_id: None, person_id: None, reconfirm: false }
}

fn days_word(d: f64) -> String {
    let d = (d * 10.0).floor() / 10.0;
    if (d - 1.0).abs() < 1e-9 { "1 day".into() } else { format!("{} days", if d.fract() == 0.0 { format!("{d:.0}") } else { format!("{d:.1}") }) }
}

pub fn attention(conn: &Connection, today_s: &str) -> Result<Attention, InvError> {
    let today = parse_date(today_s)?;
    let (mut critical, mut caution) = (vec![], vec![]);
    let emergency_on = emergency::is_active(conn);

    // A declared emergency not yet ended.
    if let Ok(s) = emergency::state(conn) {
        if s.active {
            critical.push(alert(
                "emergency".into(),
                "emergency",
                format!("Emergency declared: {}", s.scenario_name),
                format!("Declared {}. End it on Emergency home when it is over.", s.started_on),
                "emergency",
            ));
        }
    }

    // Lifelines: under 3 days is critical, 3 to 14 a caution.
    let r = readiness::compute(conn, today_s)?;
    if r.members > 0 {
        // Water on its own line (user decision 2026-11-24). Food, Water, Shelter is listed
        // too only when something other than water sets its figure.
        match r.water.days {
            Some(d) if d < CRITICAL_DAYS => critical.push(alert("water".into(), "water",
                if r.water.stored_gal <= 1e-9 { "No stored water".into() } else { "Water: under 72 hours".into() },
                format!("{} left at 1 gallon per person per day.", days_word(d)), "readiness")),
            Some(d) if d < CAUTION_DAYS => caution.push(alert("water".into(), "water", "Water: under 2 weeks".into(),
                format!("{} left at 1 gallon per person per day.", days_word(d)), "readiness")),
            _ => {}
        }
        // Water to refresh, and water no one gave a size to (it counts as nothing): Inventory › Water.
        let w = crate::inventory::water::view(conn, today_s)?;
        if w.due > 0 {
            let names: Vec<String> = w.groups.iter().filter(|g| g.due).map(|g| format!("{}{}", g.container, g.place.as_ref().map(|p| format!(" ({p})")).unwrap_or_default())).collect();
            caution.push(alert("water-refresh".into(), "water", if w.due == 1 { "Water to refresh".into() } else { format!("{} groups of water to refresh", w.due) }, format!("{}. Empty, clean and refill, then press Refilled today (Inventory › Water).", names.join("; ")), "inventory"));
        }
        if w.unknown > 0 {
            caution.push(alert("water-size".into(), "water", "Water with no size recorded".into(), "It counts as no water until its container size is recorded (Inventory › Water).".into(), "inventory"));
        }
        for l in &r.lifelines {
            let Some(d) = l.days else { continue };
            if l.limiting.as_deref() == Some("Water") {
                continue;
            }
            let why = l.limiting.as_deref().map(|x| format!(", set by {x}")).unwrap_or_default();
            if d < CRITICAL_DAYS {
                critical.push(alert(format!("lifeline:{}", l.id), "lifeline", format!("{}: under 72 hours", l.name), format!("{} left{why}.", days_word(d)), "readiness"));
            } else if d < CAUTION_DAYS {
                caution.push(alert(format!("lifeline:{}", l.id), "lifeline", format!("{}: under 2 weeks", l.name), format!("{} left{why}.", days_word(d)), "readiness"));
            }
        }
    }

    // Lots: expired food, water or medicine is critical; anything expiring within 30 days a caution.
    let mut stmt = conn.prepare(
        "SELECT l.id, p.id, COALESCE(p.brand || ' ', '') || p.name, c.code, l.on_hand, l.expires_on, l.date_type, p.attributes, p.unit
         FROM lot_on_hand l JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
         WHERE p.deleted = 0 AND l.on_hand > 1e-9 AND l.expires_on IS NOT NULL AND l.date_type != 'none'
         ORDER BY l.expires_on",
    )?;
    #[allow(clippy::type_complexity)]
    let lots: Vec<(String, String, String, i64, f64, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))?
        .collect::<Result<_, _>>()?;
    for (lot, pid, name, code, qty, exp, dtype, attrs, unit) in lots {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let grace = attrs.get("grace_days").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
        let Some(last) = last_good(&exp, &dtype, grace) else { continue };
        let qty = if qty.fract() == 0.0 { format!("{qty:.0}") } else { format!("{qty:.2}") };
        if last < today {
            if code == 1 || code == 2 {
                let mut a = alert(format!("expired:{lot}"), "expired", format!("Expired: {name}"),
                    format!("{qty} {unit} past {exp}. Remove it, or record it under Take › Expired."), "inventory");
                a.product_id = Some(pid);
                critical.push(a);
            }
        } else if last <= today + Duration::days(EXPIRING_DAYS) {
            let mut a = alert(format!("expiring:{lot}"), "expiring", format!("Use or give soon: {name}"), format!("{qty} {unit} good through {last}."), "inventory");
            a.product_id = Some(pid);
            caution.push(a);
        }
    }

    // Medicines and supplements (batch C): a prescription under 7 days is critical; 7 to 30
    // days, or a refill date within 7 days, a caution; supplements are never more than a caution.
    for m in crate::medicine::meds(conn, today_s)?.into_iter().filter(|m| m.active) {
        let who = if m.person_id.is_some() { format!(" for {}", m.person) } else { String::new() };
        let mut a = alert(format!("med:{}", m.id), "medicine", format!("{}{who}", m.product), m.status_note.clone(), "medicines");
        a.product_id = Some(m.product_id.clone());
        a.person_id = m.person_id.clone();
        match m.status.as_str() {
            "critical" => critical.push(a),
            "caution" => caution.push(a),
            _ => {}
        }
    }

    // Tasks: overdue is critical; due within 7 days a caution.
    for t in tasks::tasks(conn, today_s)? {
        let Some(due) = t.next_due.as_deref() else { continue };
        let Ok(d) = parse_date(due) else { continue };
        if t.overdue {
            critical.push(alert(format!("task:{}", t.id), "task", format!("Overdue task: {}", t.name), format!("Was due {due}."), "tasks"));
        } else if d <= today + Duration::days(TASK_SOON_DAYS) {
            caution.push(alert(format!("task:{}", t.id), "task", format!("Task due: {}", t.name), format!("Due {due}."), "tasks"));
        }
    }

    // Vital roles nobody in the household holds: ONE line, a caution in ordinary times and
    // critical once an emergency is declared (user decision 2026-11-24: less noise).
    let gaps = careers::orientation::vital_gaps(conn, today_s)?;
    if !gaps.is_empty() {
        let a = alert(
            "roles".into(),
            "role",
            format!("{} vital role{} nobody in the household holds", gaps.len(), if gaps.len() == 1 { "" } else { "s" }),
            format!("{}. Take them up on Household profiles (What they bring).", gaps.join(", ")),
            "household",
        );
        if emergency_on { critical.push(a) } else { caution.push(a) }
    }

    // Goals: slipping is critical; a check-in due a caution.
    for g in planning::goals(conn, today_s)?.into_iter().filter(|g| g.status == "active") {
        if g.overdue || g.behind {
            let mut a = alert(
                format!("goal:{}", g.id),
                "goal",
                format!("Goal slipping: {}", g.title),
                if g.overdue {
                    format!("Past its target {}; {:.0}% done.", g.target_date, g.progress_pct)
                } else {
                    format!("{:.0}% done; {:.0}% expected by now.", g.progress_pct, g.expected_pct)
                },
                "goals",
            );
            a.goal_id = Some(g.id.clone());
            critical.push(a);
        }
        if g.checkin_due {
            let mut a = alert(format!("checkin:{}", g.id), "checkin", format!("Check in on goal: {}", g.title),
                format!("Due {}.", g.next_checkin.clone().unwrap_or_default()), "goals");
            a.goal_id = Some(g.id.clone());
            caution.push(a);
        }
    }

    // Drills and practice stressors due.
    for d in emergency::drill_reminders(conn, today_s)? {
        caution.push(alert(d.key, "drill", d.title, d.detail, "plans"));
    }

    // Ties that count as unsure until reconfirmed (people/trust.rs): a "yes" or "likely" with no
    // confirmation or help in a year, or someone known only through another, never confirmed.
    let names: std::collections::HashMap<String, String> = conn
        .prepare("SELECT id, name FROM person WHERE deleted = 0 AND circle_id != ?1")?
        .query_map([HOUSEHOLD], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut stale: Vec<(String, String, String)> = crate::people::trust::states(conn, today_s)?
        .into_iter()
        .filter(|(_, t)| t.stale)
        .filter_map(|(id, t)| names.get(&id).map(|n| (n.clone(), id, t.note.unwrap_or_default())))
        .collect();
    stale.sort();
    for (name, id, note) in stale {
        let mut a = alert(format!("tie:{id}"), "tie", format!("Counts as unsure until reconfirmed: {name}"), note, "relationships");
        a.person_id = Some(id);
        a.reconfirm = true;
        caution.push(a);
    }

    // Phase 9: paired households (caution only). A share left to go stale is a reason to visit.
    if crate::community::identity::me(conn)?.is_some() {
        for p in crate::community::peers::list(conn, today_s)?.into_iter().filter(|p| p.revoked_on.is_none()) {
            if p.trust == "unsure" {
                caution.push(alert(format!("peer-trust:{}", p.id), "community", format!("Reconfirm trust with {} in person", p.name), "A year has passed: until you meet and reconfirm, they count as unsure.".into(), "community"));
            }
            if p.close_due {
                caution.push(alert(format!("peer-close:{}", p.id), "community", format!("Still close with {}?", p.name), "Each household in your fellowship is checked twice a year.".into(), "fellowship"));
            }
            if p.received.as_ref().is_some_and(|r| r.stale) {
                caution.push(alert(format!("peer-stale:{}", p.id), "community", format!("Swap news with {} again", p.name), "What they shared is more than 30 days old; it is removed at 90.".into(), "community"));
            }
        }
        for r in crate::community::ledger::list(conn, None, today_s)?.into_iter().filter(|r| r.overdue) {
            let who = if r.direction == "given" { format!("{} has our {}", r.peer, r.what) } else { format!("Return {} to {}", r.what, r.peer) };
            caution.push(alert(format!("loan:{}", r.id), "community", who, format!("The loan was due back {}.", r.return_due.unwrap_or_default()), "community"));
        }
        // The Table: a loan due back within a week, on both sides (each household holds the same entry).
        let week = (today + time::Duration::days(7)).to_string();
        for r in crate::community::ledger::list(conn, None, today_s)?
            .into_iter()
            .filter(|r| r.kind == "loan" && r.returned_on.is_none() && !r.overdue && r.return_due.as_deref().is_some_and(|d| d <= week.as_str()))
        {
            let who = if r.direction == "given" { format!("{} is due back from {}", r.what, r.peer) } else { format!("Return {} to {}", r.what, r.peer) };
            caution.push(alert(format!("loan-soon:{}", r.id), "community", who, format!("Due back {}.", r.return_due.unwrap_or_default()), "community"));
        }
        // Work or a lesson agreed at the Table, within a week or past.
        for (id, title, due, _) in crate::community::exchange::due_lines(conn, today_s, 7)? {
            let detail = if due.as_str() < today_s { format!("Agreed at the Table for {due}; not yet marked done.") } else { format!("Agreed at the Table for {due}.") };
            caution.push(alert(format!("table-line:{id}"), "community", title, detail, "community"));
        }
        // Goods from the Table waiting at "Just received" until checked and put away (author, 2026-11-30).
        let waiting = crate::community::exchange::received(conn)?;
        if !waiting.is_empty() {
            let n = waiting.len();
            let from: std::collections::BTreeSet<&str> = waiting.iter().map(|r| r.peer.as_str()).collect();
            caution.push(alert(
                "just-received".into(),
                "community",
                format!("{} from the Table to put away", if n == 1 { "1 thing".to_string() } else { format!("{n} things") }),
                format!("From {}. Check each one's name, category and dates, and choose where it is kept (Inventory › Just received).", from.into_iter().collect::<Vec<_>>().join(" and ")),
                "inventory",
            ));
        }
        // Stage 2: an urgent need from another household, until answered. Red once an emergency is declared.
        let declared = crate::emergency::is_active(conn);
        for (who, what) in crate::community::requests::urgent_needs(conn, today_s)? {
            let a = alert(format!("need:{who}:{what}"), "community", format!("{who} asks for help: {what}"), "An urgent need. Answer \"We can help\" on Village › Records › Requests if you can.".into(), "community");
            if declared {
                critical.push(a);
            } else {
                caution.push(a);
            }
        }
    }

    Ok(Attention { today: today_s.into(), critical, caution })
}
