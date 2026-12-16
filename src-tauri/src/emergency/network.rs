//! Emergency Plans inputs for the network (Phase 8, step 1), and tiered
//! calling in Emergency mode.
//!
//! ```text
//! emergency_route                       routes to the meeting points, destination, hospital
//! household_setting 'succession'        who coordinates, in order, if the head of household can't
//! household_setting 'tiered_calling'    "1" (default) or "0"
//! EmergencyState.reached                who has been reached during this emergency
//! ```
//!
//! Tiered calling (user decision 2026-11-21: optional, recommended, on by
//! default): call the household first, then the bridges (the calling order
//! and the out-of-town contact), then the wider circles. Until someone outside
//! the household is reached, Emergency mode warns: a household should keep at
//! least one outside connection.

use super::{bad, clean, set_setting, setting, state};
use crate::db::{self, new_id, now_iso};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- routes

pub const GOES_TO: &[(&str, &str)] = &[
    ("meet_near", "Meeting spot near home"),
    ("meet_far", "Meeting point outside the neighborhood"),
    ("destination", "Out-of-region destination"),
    ("hospital", "Hospital or clinic"),
    ("shelter", "Public shelter"),
    ("other", "Somewhere else"),
];

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RouteInput {
    /// None: the route serves any plan.
    pub plan_id: Option<String>,
    pub name: String,
    pub goes_to: String,
    pub to_text: Option<String>,
    pub via: Option<String>,
    /// "foot", "vehicle" or "either".
    pub mode: Option<String>,
    pub miles: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub id: String,
    pub plan_id: Option<String>,
    pub name: String,
    pub goes_to: String,
    pub goes_to_label: String,
    pub to_text: Option<String>,
    pub via: Option<String>,
    pub mode: String,
    pub miles: Option<f64>,
    pub notes: Option<String>,
}

pub fn routes(conn: &Connection) -> Result<Vec<Route>, InvError> {
    Ok(conn
        .prepare("SELECT id, plan_id, name, goes_to, to_text, via, mode, miles, notes FROM emergency_route WHERE deleted = 0 ORDER BY sort, goes_to, name")?
        .query_map([], |r| {
            let goes_to: String = r.get(3)?;
            Ok(Route {
                id: r.get(0)?,
                plan_id: r.get(1)?,
                name: r.get(2)?,
                goes_to_label: GOES_TO.iter().find(|g| g.0 == goes_to).map(|g| g.1).unwrap_or("Somewhere else").into(),
                goes_to,
                to_text: r.get(4)?,
                via: r.get(5)?,
                mode: r.get(6)?,
                miles: r.get(7)?,
                notes: r.get(8)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

pub fn save_route(conn: &Connection, id: Option<&str>, r: &RouteInput) -> Result<String, InvError> {
    let name = r.name.trim();
    if name.is_empty() {
        return Err(bad("A route needs a name, such as \"North on 72nd to the church\"."));
    }
    if !GOES_TO.iter().any(|g| g.0 == r.goes_to) {
        return Err(bad("Choose where the route goes."));
    }
    let mode = r.mode.as_deref().unwrap_or("either");
    if !["foot", "vehicle", "either"].contains(&mode) {
        return Err(bad("A route is on foot, by vehicle, or either."));
    }
    if r.miles.is_some_and(|m| !(0.0..=5000.0).contains(&m)) {
        return Err(bad("Miles: enter a distance from 0 up."));
    }
    if let Some(p) = &r.plan_id {
        let n: i64 = conn.query_row("SELECT count(*) FROM emergency_plan WHERE id = ?1 AND deleted = 0", [p], |x| x.get(0))?;
        if n == 0 {
            return Err(bad("That plan no longer exists."));
        }
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE emergency_route SET plan_id=?2, name=?3, goes_to=?4, to_text=?5, via=?6, mode=?7, miles=?8, notes=?9, modified_at=?10 WHERE id=?1 AND deleted=0",
                params![id, r.plan_id, name, r.goes_to, clean(&r.to_text), clean(&r.via), mode, r.miles, clean(&r.notes), now],
            )?;
            if n == 0 {
                return Err(bad("That route no longer exists."));
            }
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO emergency_route (id, plan_id, name, goes_to, to_text, via, mode, miles, notes, created_at, modified_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)",
                params![id, r.plan_id, name, r.goes_to, clean(&r.to_text), clean(&r.via), mode, r.miles, clean(&r.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "emergency_route", Some(&id), "saved", &format!("Route: {name}"))?;
    Ok(id)
}

pub fn delete_route(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE emergency_route SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "emergency_route", Some(id), "deleted", "Route removed")?;
    Ok(())
}

// ------------------------------------------------------------ succession

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Successor {
    pub id: String,
    pub name: String,
    /// In the household, or an outside contact (a godparent, a grandparent nearby).
    pub household: bool,
}

/// Who coordinates the plan, in order: the head of household first, then
/// whoever takes over if they can't.
pub fn succession(conn: &Connection) -> Result<Vec<Successor>, InvError> {
    let ids: Vec<String> = setting(conn, "succession")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut out = vec![];
    for id in ids {
        let row: Option<(String, String)> = rusqlite::OptionalExtension::optional(conn.query_row(
            "SELECT name, circle_id FROM person WHERE id = ?1 AND deleted = 0",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ))?;
        if let Some((name, circle)) = row {
            out.push(Successor { id, name, household: circle == HOUSEHOLD });
        }
    }
    Ok(out)
}

pub fn save_succession(conn: &Connection, ids: &[String]) -> Result<(), InvError> {
    let mut seen = std::collections::HashSet::new();
    let mut keep = vec![];
    for id in ids {
        let n: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))?;
        if n == 0 {
            return Err(bad("One of the people in the order is no longer listed."));
        }
        if seen.insert(id.clone()) {
            keep.push(id.clone());
        }
    }
    set_setting(conn, "succession", &serde_json::to_string(&keep).unwrap())?;
    db::log_change(conn, "household_setting", None, "saved", "Succession order")?;
    Ok(())
}

// --------------------------------------------------------- tiered calling

/// Tiered calling is on unless the household turned it off.
pub fn tiered_calling(conn: &Connection) -> Result<bool, InvError> {
    Ok(setting(conn, "tiered_calling")?.as_deref() != Some("0"))
}

pub fn set_tiered_calling(conn: &Connection, on: bool) -> Result<(), InvError> {
    set_setting(conn, "tiered_calling", if on { "1" } else { "0" })
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallLine {
    pub id: String,
    pub name: String,
    pub phone: Option<String>,
    pub radio: Option<String>,
    pub circle: String,
    pub trust: Option<String>,
    pub reached: bool,
    /// Household only: who they stay with ("stays with Jacob: oldest adult").
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallTier {
    pub key: String,
    pub title: String,
    pub people: Vec<CallLine>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Calling {
    pub on: bool,
    /// Household, then bridges (calling order and out-of-town contact), then the wider circles.
    pub tiers: Vec<CallTier>,
    /// Someone outside the household has been reached during this emergency.
    pub outside_reached: bool,
    /// The warning to show, while an emergency is on and nobody outside has been reached.
    pub warning: Option<String>,
}

type Row = (String, String, Option<String>, Option<String>, String, Option<String>);

fn line(r: &Row, reached: &[String]) -> CallLine {
    CallLine {
        id: r.0.clone(),
        name: r.1.clone(),
        phone: r.2.clone(),
        radio: r.3.clone(),
        circle: crate::people::circle_name(&r.4).to_string(),
        trust: r.5.clone(),
        reached: reached.contains(&r.0),
        note: None,
    }
}

/// The calling list for Emergency mode, in tiers.
pub fn calling(conn: &Connection, today: &str) -> Result<Calling, InvError> {
    let on = tiered_calling(conn)?;
    let st = state(conn)?;
    let reached = st.reached.clone();
    let rows: Vec<Row> = conn
        .prepare("SELECT id, name, phone, radio, circle_id, trust FROM person WHERE deleted = 0 ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let trust = crate::people::trust::states(conn, today)?;
    let rows: Vec<Row> = rows.into_iter().map(|mut r| { r.5 = crate::people::trust::counted(&trust, &r.0).map(String::from); r }).collect();
    let comms = super::comms(conn)?;
    let mut bridges: Vec<String> = comms.plan.calling_order.clone();
    if let Some(o) = &comms.plan.out_of_town_id {
        if !bridges.contains(o) {
            bridges.push(o.clone());
        }
    }
    let order = crate::household::stages::household_order(conn, today)?;
    let household: Vec<CallLine> = order
        .people
        .iter()
        .filter_map(|h| rows.iter().find(|r| r.0 == h.id).map(|r| (h, r)))
        .map(|(h, r)| {
            let mut l = line(r, &reached);
            l.note = h.stays_with.as_ref().map(|w| format!("stays with {w}: {}", h.stays_reason.as_deref().unwrap_or("")));
            l
        })
        .collect();
    let bridge_lines: Vec<CallLine> =
        bridges.iter().filter_map(|id| rows.iter().find(|r| &r.0 == id && r.4 != HOUSEHOLD)).map(|r| line(r, &reached)).collect();
    // The wider circles: everyone else who might come, closest circle and surest first; "no" is left out.
    let rank = |t: &Option<String>| match t.as_deref() {
        Some("yes") => 0,
        Some("likely") => 1,
        None => 2,
        Some("unsure") => 3,
        _ => 4,
    };
    let circles = crate::people::CIRCLES;
    let circle_rank = |c: &str| circles.iter().position(|(id, _)| *id == c).unwrap_or(99);
    let mut wider: Vec<&Row> = rows.iter().filter(|r| r.4 != HOUSEHOLD && !bridges.contains(&r.0) && r.5.as_deref() != Some("no")).collect();
    wider.sort_by(|a, b| rank(&a.5).cmp(&rank(&b.5)).then(circle_rank(&a.4).cmp(&circle_rank(&b.4))).then(a.1.cmp(&b.1)));
    let tiers = vec![
        CallTier { key: "household".into(), title: "1. The household".into(), people: household },
        CallTier { key: "bridges".into(), title: "2. Your bridges: the calling order and out-of-town contact".into(), people: bridge_lines },
        CallTier { key: "wider".into(), title: "3. The wider circles".into(), people: wider.into_iter().map(|r| line(r, &reached)).collect() },
    ];
    let outside_reached = rows.iter().any(|r| r.4 != HOUSEHOLD && reached.contains(&r.0));
    let warning = (on && st.active && !outside_reached)
        .then(|| "No one outside the household has been reached yet. Keep at least one outside connection: work down the calling tiers.".to_string());
    Ok(Calling { on, tiers, outside_reached, warning })
}

/// Mark someone reached (or not) during the emergency in progress.
pub fn set_reached(conn: &Connection, person_id: &str, reached: bool, today: &str) -> Result<Calling, InvError> {
    let mut st = state(conn)?;
    if !st.active {
        return Err(bad("No emergency is in progress."));
    }
    st.reached.retain(|x| x != person_id);
    if reached {
        st.reached.push(person_id.to_string());
    }
    set_setting(conn, "emergency", &serde_json::to_string(&st).unwrap())?;
    calling(conn, today)
}

// ------------------------------------------------------------ tie audit

/// The network audit after a drill, test or real event: which ties held,
/// which broke, and which are new. Person ids; unknown ids are dropped.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TieAudit {
    pub ties_held: Vec<String>,
    pub ties_broke: Vec<String>,
    pub ties_new: Vec<String>,
}

impl TieAudit {
    /// Keep only people still listed, each once, in one list only (the last answer wins: new, then broke, then held).
    pub fn clean(&self, conn: &Connection) -> Result<TieAudit, InvError> {
        let mut seen = std::collections::HashSet::new();
        let mut keep = |ids: &[String]| -> Result<Vec<String>, InvError> {
            let mut out = vec![];
            for id in ids {
                let n: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))?;
                if n > 0 && seen.insert(id.clone()) {
                    out.push(id.clone());
                }
            }
            Ok(out)
        };
        let ties_new = keep(&self.ties_new)?;
        let ties_broke = keep(&self.ties_broke)?;
        let ties_held = keep(&self.ties_held)?;
        Ok(TieAudit { ties_held, ties_broke, ties_new })
    }

    pub fn json(&self) -> (String, String, String) {
        let j = |v: &Vec<String>| serde_json::to_string(v).unwrap();
        (j(&self.ties_held), j(&self.ties_broke), j(&self.ties_new))
    }
}
