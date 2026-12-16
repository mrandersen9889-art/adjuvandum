//! What can't be counted, and the traps that counting falls into (Phase 8;
//! spec, Systems-thinking review).
//!
//! ```text
//! monthly_checkin ─► morale, health, relationships, faith or meaning: a note
//!                    and an optional 1-5 rating each, once a month
//! traps()         ─► the built-in trap alerts (systems archetypes):
//!                    drift to low performance   targets lowered
//!                    rule beating               a reminder snoozed again and again
//!                    shifting the burden        buying, but no skill practiced or way of producing added
//!                    success to the successful  one category taking most of the spending while a basic need is short
//!                    seeking the wrong goal     spending up while days covered stay flat
//! ```
//! Escalation and the tragedy of the commons wait for the community layer
//! (Phase 9): they concern stockpiling against, and overusing, what others hold.

use crate::db::{new_id, now_iso};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

// ------------------------------------------------------------ check-ins

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Checkin {
    /// 'YYYY-MM'
    pub month: String,
    pub morale: Option<i64>,
    pub morale_note: Option<String>,
    pub health: Option<i64>,
    pub health_note: Option<String>,
    pub relationships: Option<i64>,
    pub relationships_note: Option<String>,
    pub faith: Option<i64>,
    pub faith_note: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Checkins {
    /// This month's, if done.
    pub this_month: Option<Checkin>,
    /// No check-in yet this month.
    pub due: bool,
    /// The last twelve, newest first.
    pub recent: Vec<Checkin>,
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}

/// Save this month's check-in (or a past month's), replacing what was there.
pub fn save_checkin(conn: &Connection, c: &Checkin) -> Result<(), InvError> {
    if c.month.len() != 7 || parse_date(&format!("{}-01", c.month)).is_err() {
        return Err(bad("Month: use a month like 2026-11."));
    }
    for v in [c.morale, c.health, c.relationships, c.faith].into_iter().flatten() {
        if !(1..=5).contains(&v) {
            return Err(bad("Ratings run from 1 to 5."));
        }
    }
    let all_empty = [c.morale, c.health, c.relationships, c.faith].iter().all(Option::is_none)
        && [&c.morale_note, &c.health_note, &c.relationships_note, &c.faith_note].iter().all(|n| clean(n).is_none());
    if all_empty {
        return Err(bad("Write a note or choose a rating for at least one."));
    }
    let now = now_iso();
    conn.execute(
        "INSERT INTO monthly_checkin (id, month, morale, morale_note, health, health_note, relationships, relationships_note, faith, faith_note, created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)
         ON CONFLICT(month) DO UPDATE SET morale=excluded.morale, morale_note=excluded.morale_note, health=excluded.health, health_note=excluded.health_note,
           relationships=excluded.relationships, relationships_note=excluded.relationships_note, faith=excluded.faith, faith_note=excluded.faith_note,
           modified_at=excluded.modified_at",
        params![
            new_id(), c.month, c.morale, clean(&c.morale_note), c.health, clean(&c.health_note), c.relationships, clean(&c.relationships_note), c.faith,
            clean(&c.faith_note), now
        ],
    )?;
    crate::db::log_change(conn, "monthly_checkin", None, "saved", &format!("Monthly check-in, {}", c.month))?;
    Ok(())
}

fn read(r: &rusqlite::Row) -> rusqlite::Result<Checkin> {
    Ok(Checkin {
        month: r.get(0)?,
        morale: r.get(1)?,
        morale_note: r.get(2)?,
        health: r.get(3)?,
        health_note: r.get(4)?,
        relationships: r.get(5)?,
        relationships_note: r.get(6)?,
        faith: r.get(7)?,
        faith_note: r.get(8)?,
    })
}

const COLS: &str = "month, morale, morale_note, health, health_note, relationships, relationships_note, faith, faith_note";

pub fn checkins(conn: &Connection, today: &str) -> Result<Checkins, InvError> {
    let month = &today[..7];
    let this_month = conn.query_row(&format!("SELECT {COLS} FROM monthly_checkin WHERE month = ?1"), [month], read).optional()?;
    let recent = conn.prepare(&format!("SELECT {COLS} FROM monthly_checkin ORDER BY month DESC LIMIT 12"))?.query_map([], read)?.collect::<Result<_, _>>()?;
    Ok(Checkins { due: this_month.is_none(), this_month, recent })
}

// ------------------------------------------------------------ traps

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trap {
    /// drift, rule_beating, shifting_burden, success_to_successful, wrong_goal
    pub key: String,
    pub name: String,
    pub text: String,
    /// What to do instead.
    pub remedy: String,
}

fn spend(conn: &Connection, from: &str, to: &str) -> Result<f64, InvError> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(l.cost_cents), 0) FROM lot l JOIN product p ON p.id = l.product_id WHERE l.deleted = 0 AND p.deleted = 0 AND l.acquired_on > ?1 AND l.acquired_on <= ?2
           AND (l.currency IS NULL OR l.currency = ?3)",
        params![from, to, crate::money::household(conn)?],
        |r| r.get::<_, i64>(0),
    )? as f64
        / 100.0)
}

/// The trap alerts that apply today.
pub fn traps(conn: &Connection, today: &str) -> Result<Vec<Trap>, InvError> {
    let day = |n: i64| -> Result<String, InvError> { Ok((parse_date(today)? + time::Duration::days(n)).to_string()) };
    let mut out = vec![];
    let h = crate::rhythm::honesty_report(conn, today)?;
    let since90 = day(-90)?;
    let lowered: Vec<_> = h.lowered_targets.iter().filter(|l| l.on.as_str() > since90.as_str()).collect();
    if !lowered.is_empty() {
        out.push(Trap {
            key: "drift".into(),
            name: "Drift to low performance".into(),
            text: format!("A target was lowered {} time{} in the last 90 days.", lowered.len(), if lowered.len() == 1 { "" } else { "s" }),
            remedy: "Let standards rise with your best months, never fall with your worst.".into(),
        });
    }
    if h.repeated > 0 {
        out.push(Trap {
            key: "rule_beating".into(),
            name: "Rule beating".into(),
            text: format!("{} reminder{} snoozed more than once.", h.repeated, if h.repeated == 1 { " has been" } else { "s have been" }),
            remedy: "Snoozing keeps a score green without changing anything. Do it, or decide it doesn't matter and say why.".into(),
        });
    }
    let bought: i64 = conn.query_row(
        "SELECT count(*) FROM lot l JOIN product p ON p.id = l.product_id WHERE l.deleted = 0 AND p.deleted = 0 AND l.acquired_on > ?1",
        [&since90],
        |r| r.get(0),
    )?;
    let practiced: i64 =
        conn.query_row("SELECT count(*) FROM person_skill WHERE deleted = 0 AND (last_practiced > ?1 OR modified_at > ?1)", [&since90], |r| r.get(0))?;
    let produced: i64 =
        conn.query_row("SELECT count(*) FROM pathway WHERE deleted = 0 AND kind IN ('produced', 'skill') AND created_at > ?1", [&since90], |r| r.get(0))?;
    if bought >= 10 && practiced == 0 && produced == 0 {
        out.push(Trap {
            key: "shifting_burden".into(),
            name: "Shifting the burden".into(),
            text: format!("{bought} things were bought in the last 90 days, but no skill was practiced and no way of producing was added."),
            remedy: "Buying treats the symptom. Practice a skill, save seed, or add a way to make or grow what you keep buying.".into(),
        });
    }
    let by_cat: Vec<(String, f64)> = conn
        .prepare(
            "SELECT c.name, SUM(l.cost_cents) / 100.0 FROM lot l JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
             WHERE l.deleted = 0 AND p.deleted = 0 AND l.acquired_on > ?1 AND l.cost_cents > 0 AND (l.currency IS NULL OR l.currency = ?2) GROUP BY c.id ORDER BY 2 DESC",
        )?
        .query_map(params![&since90, crate::money::household(conn)?], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let total: f64 = by_cat.iter().map(|c| c.1).sum();
    if let Some((top, amt)) = by_cat.first() {
        let r = crate::readiness::compute(conn, today)?;
        let basic_short = r.lifelines.iter().any(|l| l.maslow_tier == 1 && matches!(l.status.as_str(), "low" | "out"));
        if total >= 100.0 && amt / total >= 0.6 && basic_short && !top.starts_with("Food") {
            out.push(Trap {
                key: "success_to_successful".into(),
                name: "Success to the successful".into(),
                text: format!("{top} took {:.0}% of the last 90 days' spending while a most-basic need is still under target.", amt / total * 100.0),
                remedy: "Fund the lowest unmet need first: water, food and warmth before the rest.".into(),
            });
        }
    }
    let (last30, prev30) = (spend(conn, &day(-30)?, today)?, spend(conn, &day(-60)?, &day(-30)?)?);
    let snaps = super::snapshots(conn, "monthly", 3)?;
    if last30 > prev30 * 1.2 && last30 >= 50.0 && snaps.len() >= 2 {
        let (a, b) = (snaps[snaps.len() - 2].1.food_days, snaps[snaps.len() - 1].1.food_days);
        if let (Some(a), Some(b)) = (a, b) {
            if b <= a {
                out.push(Trap {
                    key: "wrong_goal".into(),
                    name: "Seeking the wrong goal".into(),
                    text: format!("Spending rose (${last30:.0} in the last 30 days, ${prev30:.0} the 30 before), but days of food covered did not ({a:.1} to {b:.1})."),
                    remedy: "Measure results, not effort: buy what adds days, pathways or skills, not just more things.".into(),
                });
            }
        }
    }
    Ok(out)
}
