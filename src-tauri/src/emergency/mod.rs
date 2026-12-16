//! Phase 7: Emergency Plans, drills, and Emergency mode (spec, "Emergency Plans";
//! "Emergency mode"; Systems-thinking review, "Emergency preparedness").
//!
//! ```text
//! data/reference/plans.json ──first use──► emergency_plan (+ a drill each)
//! emergency_plan ─< plan_role (person, duty)       household_setting 'comms_plan'
//! child_pickup (child, place, who may pick up)     utility_shutoff (where, tool → product)
//! drill ─< drill_log (when, minutes, what went wrong, why, what changes)
//! household_setting 'emergency' ──► rations: daily use vs plan → suggest 2/3, the household confirms
//!                               └─► reminders: warnings escalate to critical while it lasts
//! ```

pub mod network;
#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso};
use crate::inventory::{parse_date, InvError};
use crate::readiness::{self, REDUCED_RATION};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), InvError> {
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![key, value, now_iso()],
    )?;
    Ok(())
}

fn add_days(day: &str, n: i64) -> Result<String, InvError> {
    Ok((parse_date(day)? + time::Duration::days(n)).to_string())
}

fn json_list(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

// ------------------------------------------------------------ defaults

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct PlanSource {
    pub n: i64,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
struct DefaultPlan {
    event: String,
    title: String,
    scenarios: Vec<String>,
    drill_every_days: i64,
    source: i64,
    steps: Vec<String>,
    #[serde(default)]
    after_steps: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Defaults {
    sources: Vec<PlanSource>,
    plans: Vec<DefaultPlan>,
}

fn defaults() -> Defaults {
    serde_json::from_str(include_str!("../../../data/reference/plans.json")).expect("data/reference/plans.json")
}

pub fn sources() -> Vec<PlanSource> {
    defaults().sources
}

/// Days until a new plan's first drill is due: a month to learn the plan first (draft).
pub const FIRST_DRILL_IN_DAYS: i64 = 30;

/// The first time plans are opened, write the starting plans and a drill for each.
pub fn ensure_defaults(conn: &Connection, today: &str) -> Result<(), InvError> {
    let any: i64 = conn.query_row("SELECT count(*) FROM emergency_plan", [], |r| r.get(0))?;
    if any > 0 {
        fill_after_steps_once(conn)?;
        return add_new_starters_once(conn, today);
    }
    let tx = db::Atomic::begin(conn)?;
    let now = now_iso();
    let due = add_days(today, FIRST_DRILL_IN_DAYS)?;
    for (i, p) in defaults().plans.into_iter().enumerate() {
        let id = new_id();
        tx.execute(
            "INSERT INTO emergency_plan (id, event, title, scenarios, steps, after_steps, notes, sort, created_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![
                id,
                p.event,
                p.title,
                serde_json::to_string(&p.scenarios).unwrap(),
                serde_json::to_string(&p.steps).unwrap(),
                serde_json::to_string(&p.after_steps).unwrap(),
                format!("Steps from source {}.", p.source),
                i as i64,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO drill (id, plan_id, kind, name, every_days, next_due, created_at, modified_at) VALUES (?1, ?2, 'drill', ?3, ?4, ?5, ?6, ?6)",
            params![new_id(), id, format!("{} drill", p.title), p.drill_every_days, due, now],
        )?;
    }
    db::log_change(&tx, "emergency_plan", None, "created", "Starting Emergency Plans and drills")?;
    set_setting(&tx, "plan_after_steps_filled", "1")?;
    set_setting(&tx, "plan_starters_2026_12", "1")?;
    tx.commit()?;
    Ok(())
}

/// Starting plans added later (walk-through F22, 2026-12-09: winter storm and extended power outage) join a
/// household that already has plans, once, with a drill each, unless a plan for that event was ever made.
fn add_new_starters_once(conn: &Connection, today: &str) -> Result<(), InvError> {
    if setting(conn, "plan_starters_2026_12")?.is_some() {
        return Ok(());
    }
    let tx = db::Atomic::begin(conn)?;
    let now = now_iso();
    let due = add_days(today, FIRST_DRILL_IN_DAYS)?;
    let mut sort: i64 = tx.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM emergency_plan", [], |r| r.get(0))?;
    let mut added = vec![];
    for p in defaults().plans.into_iter().filter(|p| matches!(p.event.as_str(), "winter_storm" | "power_outage")) {
        let had: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM emergency_plan WHERE event = ?1)", [&p.event], |r| r.get(0))?;
        if had {
            continue;
        }
        let id = new_id();
        tx.execute(
            "INSERT INTO emergency_plan (id, event, title, scenarios, steps, after_steps, notes, sort, created_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![id, p.event, p.title, serde_json::to_string(&p.scenarios).unwrap(), serde_json::to_string(&p.steps).unwrap(), serde_json::to_string(&p.after_steps).unwrap(), format!("Steps from source {}.", p.source), sort, now],
        )?;
        tx.execute(
            "INSERT INTO drill (id, plan_id, kind, name, every_days, next_due, created_at, modified_at) VALUES (?1, ?2, 'drill', ?3, ?4, ?5, ?6, ?6)",
            params![new_id(), id, format!("{} drill", p.title), p.drill_every_days, due, now],
        )?;
        sort += 1;
        added.push(p.title);
    }
    if !added.is_empty() {
        db::log_change(&tx, "emergency_plan", None, "created", &format!("Starting plans added: {}", added.join(", ")))?;
    }
    set_setting(&tx, "plan_starters_2026_12", "1")?;
    tx.commit()?;
    Ok(())
}

/// Plans made before "Afterward" steps existed get the starting ones, once, where the
/// household has not written any (2026-11-20). A plan emptied on purpose later stays empty.
fn fill_after_steps_once(conn: &Connection) -> Result<(), InvError> {
    if setting(conn, "plan_after_steps_filled")?.is_some() {
        return Ok(());
    }
    let tx = db::Atomic::begin(conn)?;
    for p in defaults().plans {
        tx.execute(
            "UPDATE emergency_plan SET after_steps = ?2, modified_at = ?3 WHERE event = ?1 AND after_steps = '[]' AND deleted = 0",
            params![p.event, serde_json::to_string(&p.after_steps).unwrap(), now_iso()],
        )?;
    }
    set_setting(&tx, "plan_after_steps_filled", "1")?;
    db::log_change(&tx, "emergency_plan", None, "updated", "Starting plans: added Afterward steps")?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------- plans

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanInput {
    pub event: String,
    pub title: String,
    pub scenarios: Vec<String>,
    pub shelter_spot: Option<String>,
    pub exits: Option<String>,
    pub meet_near: Option<String>,
    pub meet_far: Option<String>,
    pub destination: Option<String>,
    pub routes: Option<String>,
    /// "When it hits": the minutes or hours of the event itself.
    pub steps: Vec<String>,
    /// "Afterward": the aftermath, when supplies and recovery matter.
    pub after_steps: Vec<String>,
    pub notes: Option<String>,
    /// "Protect the fuel for leaving" (author, 2026-12-10): None follows the default.
    pub protect_leaving: Option<bool>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    #[serde(flatten)]
    pub input: PlanInput,
    pub modified_at: String,
    /// Whether this plan protects the fuel kept for leaving, and why (its own choice or the default).
    pub protect: Protect,
}

/// "Protect the fuel for leaving" (author, 2026-12-10): "if its a minor situation there may not need to be a
/// need to protect leaving reserve at all, the circumstances almost switch." On, the fuel each vehicle keeps for
/// leaving is held back first, then the generator, and small engines go without first. Off, the generator comes
/// first, then the vehicles, and small engines still go without first.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Protect {
    pub on: bool,
    /// The household chose it (true), or it follows the default.
    pub own: bool,
    pub why: String,
}

/// Days a plan's longest scenario likely lasts.
fn likely_days(scenarios: &[String]) -> i64 {
    let all = crate::testrun::engine::scenarios();
    scenarios.iter().filter_map(|id| all.iter().find(|s| &s.id == id)).map(|s| s.durations.likely.days).max().unwrap_or(0)
}

/// The default: on for evacuation (bug-out) and for plans whose scenarios last more than 3 days; off for short ones.
pub fn protect_default(event: &str, scenarios: &[String]) -> Protect {
    let e = event.to_lowercase();
    if e.contains("evacuat") || e.contains("bug") || e.contains("leav") {
        return Protect { on: true, own: false, why: "on by default for leaving home".into() };
    }
    let d = likely_days(scenarios);
    if d > 3 {
        Protect { on: true, own: false, why: format!("on by default: likely {d} days, more than 3") }
    } else {
        Protect { on: false, own: false, why: "off by default for a short hunker-down".into() }
    }
}

fn protect_of(event: &str, scenarios: &[String], own: Option<bool>) -> Protect {
    match own {
        Some(on) => Protect { on, own: true, why: format!("{} by the plan's own choice", if on { "on" } else { "off" }) },
        None => protect_default(event, scenarios),
    }
}

/// For a Hunker-Down Test of one scenario at a length: the first plan that answers the scenario and made its own
/// choice decides; otherwise on when the run lasts more than 3 days.
pub fn protect_leaving_for(conn: &Connection, scenario: &str, days: i64, today: &str) -> Result<Protect, InvError> {
    for p in plans(conn, today)?.into_iter().filter(|p| p.input.scenarios.iter().any(|s| s == scenario)) {
        if p.protect.own {
            return Ok(Protect { why: format!("{} › {}", p.input.title, p.protect.why), ..p.protect });
        }
    }
    Ok(if days > 3 {
        Protect { on: true, own: false, why: format!("on by default: {days} days, more than 3") }
    } else {
        Protect { on: false, own: false, why: format!("off by default: {days} day{}, a short hunker-down", if days == 1 { "" } else { "s" }) }
    })
}

pub fn plans(conn: &Connection, today: &str) -> Result<Vec<Plan>, InvError> {
    ensure_defaults(conn, today)?;
    let mut stmt = conn.prepare(
        "SELECT id, event, title, scenarios, shelter_spot, exits, meet_near, meet_far, destination, routes, steps, notes, modified_at, after_steps, protect_leaving
         FROM emergency_plan WHERE deleted = 0 ORDER BY sort, title",
    )?;
    let rows = stmt.query_map([], |r| {
        let event: String = r.get(1)?;
        let scenarios = json_list(&r.get::<_, String>(3)?);
        let own: Option<bool> = r.get::<_, Option<i64>>(14)?.map(|v| v == 1);
        Ok(Plan {
            protect: protect_of(&event, &scenarios, own),
            id: r.get(0)?,
            input: PlanInput {
                event,
                title: r.get(2)?,
                scenarios,
                shelter_spot: r.get(4)?,
                exits: r.get(5)?,
                meet_near: r.get(6)?,
                meet_far: r.get(7)?,
                destination: r.get(8)?,
                routes: r.get(9)?,
                steps: json_list(&r.get::<_, String>(10)?),
                after_steps: json_list(&r.get::<_, String>(13)?),
                notes: r.get(11)?,
                protect_leaving: own,
            },
            modified_at: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_plan(conn: &Connection, id: Option<&str>, p: &PlanInput) -> Result<String, InvError> {
    let title = p.title.trim();
    if title.is_empty() {
        return Err(bad("Give the plan a name, such as \"Tornado\"."));
    }
    let event = if p.event.trim().is_empty() { title.to_lowercase().replace(' ', "_") } else { p.event.trim().to_string() };
    let tidy = |xs: &[String]| xs.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<String>>();
    let steps = tidy(&p.steps);
    let after = serde_json::to_string(&tidy(&p.after_steps)).unwrap();
    let now = now_iso();
    let vals = params![
        event,
        title,
        serde_json::to_string(&p.scenarios).unwrap(),
        clean(&p.shelter_spot),
        clean(&p.exits),
        clean(&p.meet_near),
        clean(&p.meet_far),
        clean(&p.destination),
        clean(&p.routes),
        serde_json::to_string(&steps).unwrap(),
        clean(&p.notes),
        now,
    ];
    let id = match id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE emergency_plan SET event = ?1, title = ?2, scenarios = ?3, shelter_spot = ?4, exits = ?5, meet_near = ?6, meet_far = ?7,
                        destination = ?8, routes = ?9, steps = ?10, notes = ?11, modified_at = ?12 WHERE id = ?13 AND deleted = 0",
                rusqlite::params_from_iter(vals.iter().copied().chain(std::iter::once(&id as &dyn rusqlite::ToSql))),
            )?;
            if n == 0 {
                return Err(bad("That plan is no longer saved."));
            }
            conn.execute("UPDATE emergency_plan SET after_steps = ?2 WHERE id = ?1", params![id, after])?;
            id.to_string()
        }
        None => {
            let id = new_id();
            let sort: i64 = conn.query_row("SELECT COALESCE(max(sort), -1) + 1 FROM emergency_plan", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO emergency_plan (event, title, scenarios, shelter_spot, exits, meet_near, meet_far, destination, routes, steps, notes, created_at, modified_at, id, sort)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, ?13, ?14)",
                rusqlite::params_from_iter(vals.iter().copied().chain([&id as &dyn rusqlite::ToSql, &sort as &dyn rusqlite::ToSql])),
            )?;
            conn.execute("UPDATE emergency_plan SET after_steps = ?2 WHERE id = ?1", params![id, after])?;
            id
        }
    };
    conn.execute("UPDATE emergency_plan SET protect_leaving = ?2 WHERE id = ?1", params![id, p.protect_leaving.map(|b| b as i64)])?;
    db::log_change(conn, "emergency_plan", Some(&id), "saved", &format!("Emergency plan: {title}"))?;
    Ok(id)
}

pub fn delete_plan(conn: &Connection, id: &str) -> Result<(), InvError> {
    let now = now_iso();
    conn.execute("UPDATE emergency_plan SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    conn.execute("UPDATE plan_role SET deleted = 1, modified_at = ?2 WHERE plan_id = ?1 AND deleted = 0", params![id, now])?;
    conn.execute("UPDATE drill SET plan_id = NULL, modified_at = ?2 WHERE plan_id = ?1", params![id, now])?;
    db::log_change(conn, "emergency_plan", Some(id), "deleted", "Emergency plan removed")?;
    Ok(())
}

// ---------------------------------------------------------------- roles

pub const DUTIES: &[(&str, &str)] = &[
    ("children", "Gets the children"),
    ("go_bags", "Gets the go-bags"),
    ("medicine", "Gets the medicine"),
    ("documents", "Gets the documents"),
    ("pets", "Gets the pets"),
    ("shutoffs", "Shuts off the utilities"),
    ("communications", "Calls the out-of-town contact"),
    // Walk-through F23 (author, 2026-12-08).
    ("care", "Cares for someone who needs care"),
    ("heat", "Keeps the heat and fuel"),
    // Author, 2026-12-10: in every plan, tied to the Terms understanding that the household keeps "a robust way
    // to charge" the computer this app runs on (welcome/mod.rs).
    ("power", "Gets the computer and backup energy sources"),
    ("other", "Other"),
];

pub fn duty_label(key: &str) -> &'static str {
    DUTIES.iter().find(|(k, _)| *k == key).map(|(_, l)| *l).unwrap_or("Other")
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RoleInput {
    pub plan_id: Option<String>,
    pub person_id: String,
    pub duty: String,
    pub detail: Option<String>,
    /// The lead for this duty (true) or a backup (false). Defaults to lead.
    #[serde(default = "yes")]
    pub lead: bool,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub plan_id: Option<String>,
    pub person_id: String,
    pub person: String,
    pub duty: String,
    pub duty_label: String,
    pub detail: Option<String>,
    pub lead: bool,
}

pub fn roles(conn: &Connection) -> Result<Vec<Role>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.plan_id, r.person_id, p.name, r.duty, r.detail, r.lead FROM plan_role r JOIN person p ON p.id = r.person_id
         WHERE r.deleted = 0 AND p.deleted = 0 ORDER BY r.plan_id IS NOT NULL, r.duty, p.name",
    )?;
    let rows = stmt.query_map([], |r| {
        let duty: String = r.get(4)?;
        Ok(Role { id: r.get(0)?, plan_id: r.get(1)?, person_id: r.get(2)?, person: r.get(3)?, duty_label: duty_label(&duty).into(), duty, detail: r.get(5)?, lead: r.get::<_, i64>(6)? == 1 })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_role(conn: &Connection, id: Option<&str>, r: &RoleInput) -> Result<String, InvError> {
    if !DUTIES.iter().any(|(k, _)| *k == r.duty) {
        return Err(bad("Choose a duty."));
    }
    let name: Option<String> = conn.query_row("SELECT name FROM person WHERE id = ?1 AND deleted = 0", [&r.person_id], |x| x.get(0)).optional()?;
    let name = name.ok_or_else(|| bad("Choose who does it."))?;
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE plan_role SET plan_id = ?2, person_id = ?3, duty = ?4, detail = ?5, modified_at = ?6, lead = ?7 WHERE id = ?1",
                params![id, r.plan_id, r.person_id, r.duty, clean(&r.detail), now, r.lead],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO plan_role (id, plan_id, person_id, duty, detail, created_at, modified_at, lead) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
                params![id, r.plan_id, r.person_id, r.duty, clean(&r.detail), now, r.lead],
            )?;
            id
        }
    };
    db::log_change(conn, "plan_role", Some(&id), "saved", &format!("Role: {name}, {}", duty_label(&r.duty)))?;
    Ok(id)
}

pub fn delete_role(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE plan_role SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "plan_role", Some(id), "deleted", "Role removed")?;
    Ok(())
}

// ------------------------------------------------------- communications

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Comms {
    /// Radio channels or frequencies, in order of use ("GMRS 20", "146.520 MHz").
    pub radio_channels: Option<String>,
    /// When to check in ("on the hour for 5 minutes, 8 a.m. to 8 p.m.").
    pub checkin_times: Option<String>,
    pub out_of_town_id: Option<String>,
    pub out_of_town_note: Option<String>,
    /// Person ids, in calling order.
    pub calling_order: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContactLine {
    pub id: String,
    pub name: String,
    pub phone: Option<String>,
    pub radio: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommsView {
    pub plan: Comms,
    pub out_of_town: Option<ContactLine>,
    pub calling_order: Vec<ContactLine>,
}

fn contact(conn: &Connection, id: &str) -> Result<Option<ContactLine>, InvError> {
    Ok(conn
        .query_row("SELECT id, name, phone, radio FROM person WHERE id = ?1 AND deleted = 0", [id], |r| {
            Ok(ContactLine { id: r.get(0)?, name: r.get(1)?, phone: r.get(2)?, radio: r.get(3)? })
        })
        .optional()?)
}

pub fn comms(conn: &Connection) -> Result<CommsView, InvError> {
    let plan: Comms = setting(conn, "comms_plan")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let out_of_town = match &plan.out_of_town_id {
        Some(id) => contact(conn, id)?,
        None => None,
    };
    let mut calling_order = vec![];
    for id in &plan.calling_order {
        if let Some(c) = contact(conn, id)? {
            calling_order.push(c);
        }
    }
    Ok(CommsView { plan, out_of_town, calling_order })
}

pub fn save_comms(conn: &Connection, c: &Comms) -> Result<(), InvError> {
    let mut c = c.clone();
    c.radio_channels = clean(&c.radio_channels);
    c.checkin_times = clean(&c.checkin_times);
    c.out_of_town_note = clean(&c.out_of_town_note);
    c.notes = clean(&c.notes);
    let mut seen = std::collections::HashSet::new();
    c.calling_order.retain(|id| seen.insert(id.clone()));
    let in_house = |id: &str| -> bool {
        conn.query_row("SELECT circle_id FROM person WHERE id = ?1", [id], |r| r.get::<_, String>(0)).map(|c| c == crate::household::relations::HOUSEHOLD).unwrap_or(false)
    };
    // The household has its own order (heads first, then oldest to youngest); this list is for outside people.
    c.calling_order.retain(|id| !in_house(id));
    if c.out_of_town_id.as_deref().is_some_and(in_house) {
        return Err(bad("The out-of-town contact should live outside the household, and outside the area."));
    }
    set_setting(conn, "comms_plan", &serde_json::to_string(&c).unwrap())?;
    db::log_change(conn, "household_setting", None, "saved", "Communications plan")?;
    Ok(())
}

// --------------------------------------------------------- child pickup

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PickupInput {
    pub child_id: String,
    pub place: String,
    pub arrangement: Option<String>,
    pub authorized: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pickup {
    pub id: String,
    #[serde(flatten)]
    pub input: PickupInput,
    pub child: String,
    pub authorized_names: Vec<String>,
}

pub fn pickups(conn: &Connection) -> Result<Vec<Pickup>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT k.id, k.child_id, p.name, k.place, k.arrangement, k.authorized, k.notes FROM child_pickup k JOIN person p ON p.id = k.child_id
         WHERE k.deleted = 0 ORDER BY p.name, k.place",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, String>(5)?, r.get::<_, Option<String>>(6)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for (id, child_id, child, place, arrangement, auth, notes) in rows {
        let authorized = json_list(&auth);
        let mut authorized_names = vec![];
        for a in &authorized {
            if let Some(c) = contact(conn, a)? {
                authorized_names.push(c.name);
            }
        }
        out.push(Pickup { id, input: PickupInput { child_id, place, arrangement, authorized, notes }, child, authorized_names });
    }
    Ok(out)
}

pub fn save_pickup(conn: &Connection, id: Option<&str>, k: &PickupInput) -> Result<String, InvError> {
    let place = k.place.trim();
    if place.is_empty() {
        return Err(bad("Name the school or daycare."));
    }
    let child: Option<String> = conn.query_row("SELECT name FROM person WHERE id = ?1 AND deleted = 0", [&k.child_id], |r| r.get(0)).optional()?;
    let child = child.ok_or_else(|| bad("Choose the child."))?;
    let now = now_iso();
    let auth = serde_json::to_string(&k.authorized).unwrap();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE child_pickup SET child_id = ?2, place = ?3, arrangement = ?4, authorized = ?5, notes = ?6, modified_at = ?7 WHERE id = ?1",
                params![id, k.child_id, place, clean(&k.arrangement), auth, clean(&k.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO child_pickup (id, child_id, place, arrangement, authorized, notes, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![id, k.child_id, place, clean(&k.arrangement), auth, clean(&k.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "child_pickup", Some(&id), "saved", &format!("Pickup: {child} at {place}"))?;
    Ok(id)
}

pub fn delete_pickup(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE child_pickup SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "child_pickup", Some(id), "deleted", "Pickup arrangement removed")?;
    Ok(())
}

// ------------------------------------------------------ utility shutoffs

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ShutoffInput {
    pub utility: String,
    pub name: String,
    pub location_id: Option<String>,
    pub where_text: Option<String>,
    pub tool_product_id: Option<String>,
    pub tool_text: Option<String>,
    pub steps: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shutoff {
    pub id: String,
    #[serde(flatten)]
    pub input: ShutoffInput,
    pub location: Option<String>,
    pub tool: Option<String>,
    /// The tool is linked to inventory but none is on hand.
    pub tool_missing: bool,
}

pub fn shutoffs(conn: &Connection) -> Result<Vec<Shutoff>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT u.id, u.utility, u.name, u.location_id, u.where_text, u.tool_product_id, u.tool_text, u.steps, u.notes, l.name, p.name,
                (SELECT COALESCE(sum(h.on_hand), 0) FROM lot_on_hand h WHERE h.product_id = u.tool_product_id)
         FROM utility_shutoff u LEFT JOIN location l ON l.id = u.location_id LEFT JOIN product p ON p.id = u.tool_product_id
         WHERE u.deleted = 0 ORDER BY u.utility, u.name",
    )?;
    let rows = stmt.query_map([], |r| {
        let tool_id: Option<String> = r.get(5)?;
        let on_hand: f64 = r.get(11)?;
        Ok(Shutoff {
            id: r.get(0)?,
            tool_missing: tool_id.is_some() && on_hand <= 1e-9,
            input: ShutoffInput {
                utility: r.get(1)?,
                name: r.get(2)?,
                location_id: r.get(3)?,
                where_text: r.get(4)?,
                tool_product_id: tool_id,
                tool_text: r.get(6)?,
                steps: r.get(7)?,
                notes: r.get(8)?,
            },
            location: r.get(9)?,
            tool: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_shutoff(conn: &Connection, id: Option<&str>, u: &ShutoffInput) -> Result<String, InvError> {
    if !["electric", "gas", "water", "propane", "other"].contains(&u.utility.as_str()) {
        return Err(bad("Choose the utility."));
    }
    let name = if u.name.trim().is_empty() { format!("{} shutoff", capital(&u.utility)) } else { u.name.trim().to_string() };
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE utility_shutoff SET utility = ?2, name = ?3, location_id = ?4, where_text = ?5, tool_product_id = ?6, tool_text = ?7, steps = ?8, notes = ?9, modified_at = ?10 WHERE id = ?1",
                params![id, u.utility, name, u.location_id, clean(&u.where_text), u.tool_product_id, clean(&u.tool_text), clean(&u.steps), clean(&u.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO utility_shutoff (id, utility, name, location_id, where_text, tool_product_id, tool_text, steps, notes, created_at, modified_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                params![id, u.utility, name, u.location_id, clean(&u.where_text), u.tool_product_id, clean(&u.tool_text), clean(&u.steps), clean(&u.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "utility_shutoff", Some(&id), "saved", &format!("Utility shutoff: {name}"))?;
    Ok(id)
}

pub fn delete_shutoff(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE utility_shutoff SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "utility_shutoff", Some(id), "deleted", "Utility shutoff removed")?;
    Ok(())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ---------------------------------------------------------------- drills

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DrillInput {
    pub plan_id: Option<String>,
    /// "drill", or "practice" for a practice stressor (lights-off weekend, eat-from-storage week).
    pub kind: String,
    pub name: String,
    pub every_days: i64,
    pub next_due: String,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrillLog {
    pub id: String,
    pub drill_id: String,
    /// When it was practiced (UTC, ISO 8601, with time).
    pub done_at: String,
    pub minutes: Option<f64>,
    pub went_wrong: Option<String>,
    pub why: Option<String>,
    pub what_changes: Option<String>,
    pub cynefin: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Drill {
    pub id: String,
    #[serde(flatten)]
    pub input: DrillInput,
    pub plan: Option<String>,
    pub overdue: bool,
    pub logs: Vec<DrillLog>,
}

pub fn drills(conn: &Connection, today: &str) -> Result<Vec<Drill>, InvError> {
    ensure_defaults(conn, today)?;
    let mut stmt = conn.prepare(
        "SELECT d.id, d.plan_id, d.kind, d.name, d.every_days, d.next_due, d.notes, p.title FROM drill d
         LEFT JOIN emergency_plan p ON p.id = d.plan_id AND p.deleted = 0 WHERE d.deleted = 0 ORDER BY d.next_due, d.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                DrillInput { plan_id: r.get(1)?, kind: r.get(2)?, name: r.get(3)?, every_days: r.get(4)?, next_due: r.get(5)?, notes: r.get(6)? },
                r.get::<_, Option<String>>(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut logs = conn.prepare(
        "SELECT id, drill_id, done_at, minutes, went_wrong, why, what_changes, cynefin FROM drill_log WHERE drill_id = ?1 AND deleted = 0 ORDER BY done_at DESC",
    )?;
    let mut out = vec![];
    for (id, input, plan) in rows {
        let l = logs
            .query_map([&id], |r| {
                Ok(DrillLog { id: r.get(0)?, drill_id: r.get(1)?, done_at: r.get(2)?, minutes: r.get(3)?, went_wrong: r.get(4)?, why: r.get(5)?, what_changes: r.get(6)?, cynefin: r.get(7)? })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        out.push(Drill { overdue: input.next_due.as_str() <= today, id, input, plan, logs: l });
    }
    Ok(out)
}

pub fn save_drill(conn: &Connection, id: Option<&str>, d: &DrillInput) -> Result<String, InvError> {
    let name = d.name.trim();
    if name.is_empty() {
        return Err(bad("Name the drill."));
    }
    if d.every_days < 1 {
        return Err(bad("How often: at least every day."));
    }
    parse_date(&d.next_due).map_err(|_| bad("Give the next date as YYYY-MM-DD."))?;
    let kind = if d.kind == "practice" { "practice" } else { "drill" };
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE drill SET plan_id = ?2, kind = ?3, name = ?4, every_days = ?5, next_due = ?6, notes = ?7, modified_at = ?8 WHERE id = ?1",
                params![id, d.plan_id, kind, name, d.every_days, d.next_due, clean(&d.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO drill (id, plan_id, kind, name, every_days, next_due, notes, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![id, d.plan_id, kind, name, d.every_days, d.next_due, clean(&d.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "drill", Some(&id), "saved", &format!("Drill: {name}"))?;
    Ok(id)
}

pub fn delete_drill(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE drill SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "drill", Some(id), "deleted", "Drill removed")?;
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DrillLogInput {
    pub drill_id: String,
    /// When it was practiced (UTC, ISO 8601); empty = now.
    pub done_at: Option<String>,
    pub minutes: Option<f64>,
    pub went_wrong: Option<String>,
    pub why: Option<String>,
    pub what_changes: Option<String>,
    /// Batch H: the kind of situation it was (Cynefin), optional.
    pub cynefin: Option<String>,
}

/// Log a drill as practiced. The next one comes due `every_days` after `today`.
pub fn log_drill(conn: &Connection, l: &DrillLogInput, today: &str) -> Result<String, InvError> {
    let (name, every): (String, i64) = conn
        .query_row("SELECT name, every_days FROM drill WHERE id = ?1 AND deleted = 0", [&l.drill_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| bad("That drill is no longer saved."))?;
    if l.minutes.is_some_and(|m| m < 0.0) {
        return Err(bad("Time taken can't be negative."));
    }
    let done_at = clean(&l.done_at).unwrap_or_else(now_iso);
    let cynefin = crate::complexity::domain(&l.cynefin)?;
    let tx = db::Atomic::begin(conn)?;
    let id = new_id();
    let now = now_iso();
    tx.execute(
        "INSERT INTO drill_log (id, drill_id, done_at, minutes, went_wrong, why, what_changes, created_at, modified_at, cynefin) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
        params![id, l.drill_id, done_at, l.minutes, clean(&l.went_wrong), clean(&l.why), clean(&l.what_changes), now, cynefin],
    )?;
    tx.execute("UPDATE drill SET next_due = ?2, modified_at = ?3 WHERE id = ?1", params![l.drill_id, add_days(today, every)?, now])?;
    db::log_change(&tx, "drill_log", Some(&id), "practiced", &format!("Drill practiced: {name}"))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_drill_log(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE drill_log SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "drill_log", Some(id), "deleted", "Drill log entry removed")?;
    Ok(())
}

/// Overdue drills, for the open-time digest (spec: "a reminder flags overdue drills").
pub fn drill_reminders(conn: &Connection, today: &str) -> Result<Vec<crate::rhythm::Reminder>, InvError> {
    let mut stmt = conn.prepare("SELECT id, kind, name, next_due FROM drill WHERE deleted = 0 AND next_due <= ?1 ORDER BY next_due")?;
    let rows = stmt.query_map([today], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
    let mut out = vec![];
    for row in rows {
        let (id, kind, name, due) = row?;
        let what = if kind == "practice" { "Practice stressor" } else { "Drill" };
        out.push(crate::rhythm::Reminder {
            key: format!("drill:{id}:{due}"),
            tier: "warning".into(),
            kind: "drill".into(),
            title: format!("{what} due: {name}"),
            detail: format!("Due {due}. Practice it, then log how long it took and what went wrong."),
            checklist: vec![],
            since: Some(due),
            new_since_last: false,
            screen: "plans".into(),
            product_id: None,
            can_done: false,
            max_snooze_days: 14,
        });
    }
    Ok(out)
}

// ------------------------------------------------------- emergency state

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EmergencyState {
    pub active: bool,
    /// A Test Run scenario id, or None for "another emergency".
    pub scenario: Option<String>,
    pub scenario_name: String,
    /// "short", "likely" or "long": the scenario's lengths.
    pub expected: String,
    pub expected_days: i64,
    pub expected_label: String,
    /// When it was declared (UTC, ISO 8601), and the household's local day.
    pub started_at: String,
    pub started_on: String,
    /// "normal" or "reduced" (2/3 of energy need). Water is never rationed.
    pub rations: String,
    pub rations_at: Option<String>,
    pub stress_event_id: String,
    /// "hits" while a sudden event is happening (the plan's "When it hits" steps), then
    /// "aftermath" (its "Afterward" steps, supplies and the day count). Slow-building events
    /// start in the aftermath. Empty on emergencies declared before 2026-11-20: the aftermath.
    pub phase: String,
    /// What the moment it hits looks like, from the scenario ("Under 10 minutes ...").
    pub impact: Option<String>,
    /// When the aftermath began: the day count runs from here.
    pub aftermath_on: Option<String>,
    pub aftermath_at: Option<String>,
    /// Who has been reached during this emergency (tiered calling; Phase 8).
    pub reached: Vec<String>,
    /// The arc: "event" (it hits), "acute", "recovery" or "rebuilding". Empty on
    /// emergencies declared before Phase 8: read as the phase ("hits" = event, else acute).
    pub stage: String,
    /// When each stage began: [stage, UTC time], oldest first.
    pub stages: Vec<(String, String)>,
}

/// The six stages of an emergency's arc, in order, with what each asks of the household.
/// Preparedness is the time with no emergency; adaptation is the after-action review.
pub const STAGES: &[(&str, &str, &str)] = &[
    ("preparedness", "Preparedness", "Ordinary time: stock, skills, ties and drills."),
    ("event", "Event", "It hits: minutes to hours. Shelter, grab, go."),
    ("acute", "Acute", "The first days: water, warmth, medicine, and reaching each other. Close ties carry the household."),
    ("recovery", "Recovery", "Weeks: restoring routines and supplies, helping neighbors. Bridging ties matter more."),
    ("rebuilding", "Rebuilding", "Months: repairs, work, school, aid. Linking ties to agencies and institutions matter most."),
    ("adaptation", "Adaptation", "After: what changes, so the next one goes better."),
];

pub fn stage_label(key: &str) -> &'static str {
    STAGES.iter().find(|s| s.0 == key).map(|s| s.1).unwrap_or("Acute")
}

impl EmergencyState {
    pub fn in_aftermath(&self) -> bool {
        self.phase != "hits"
    }
    /// The first day of the aftermath (the day count's day 1).
    pub fn day_one(&self) -> &str {
        self.aftermath_on.as_deref().unwrap_or(&self.started_on)
    }
}

/// The evacuation (bug out) "scenario": only the kits go; tested on the Bug out screen.
pub const BUG_OUT: &str = "bug_out";

/// Without a scenario, an emergency is planned for two weeks (draft; matches the default target rung).
pub const UNNAMED_EMERGENCY_DAYS: i64 = 14;

pub fn state(conn: &Connection) -> Result<EmergencyState, InvError> {
    Ok(setting(conn, "emergency")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn is_active(conn: &Connection) -> bool {
    state(conn).map(|s| s.active).unwrap_or(false)
}

/// Whether Emergency mode (the app-wide view) was on when the app last closed.
/// The app reopens the way it was left (user request 2026-11-23), not merely
/// because an emergency is still declared. Kept in the encrypted database.
pub fn mode_on(conn: &Connection) -> Result<bool, InvError> {
    Ok(setting(conn, "emergency_mode")?.as_deref() == Some("on"))
}

pub fn set_mode(conn: &Connection, on: bool) -> Result<(), InvError> {
    set_setting(conn, "emergency_mode", if on { "on" } else { "off" })
}

fn stress_kind(scenario: Option<&str>) -> &'static str {
    match scenario {
        Some("power_outage" | "grid_down") => "outage",
        Some("winter_storm" | "tornado" | "flood" | "extreme_heat") => "weather",
        Some("pandemic") => "illness",
        Some("job_loss" | "economic_panic") => "shortage",
        _ => "other",
    }
}

/// Declare an emergency: start the day count, tighten reminders, and open a stress event.
pub fn start(conn: &Connection, scenario: Option<&str>, expected: &str, today: &str) -> Result<EmergencyState, InvError> {
    if is_active(conn) {
        return Err(bad("An emergency is already in progress. End it first."));
    }
    parse_date(today)?;
    // An evacuation (bug out) has its own lengths: 1, 3, 7 or 30 days (user decision 2026-11-20).
    let bug_out = scenario == Some(BUG_OUT);
    let expected = if bug_out {
        if ["1", "3", "7", "30"].contains(&expected) { expected } else { "3" }
    } else if ["short", "likely", "long"].contains(&expected) {
        expected
    } else {
        "likely"
    };
    let (name, days, label, impact) = match scenario {
        Some(BUG_OUT) => {
            let d: i64 = expected.parse().unwrap_or(3);
            (
                "Evacuation (bug out)".to_string(),
                d,
                format!("{d} day{}", if d == 1 { "" } else { "s" }),
                Some("Leaving the house: grab what's on the grab list, in tier order, then go.".to_string()),
            )
        }
        Some(id) => {
            let s = crate::testrun::engine::scenarios().into_iter().find(|s| s.id == id).ok_or_else(|| bad("Unknown scenario."))?;
            let d = s.durations.resolve(expected).ok_or_else(|| bad("Unknown length."))?;
            (s.name.clone(), d.days, d.label.clone(), s.impact.clone())
        }
        None => ("Emergency".to_string(), UNNAMED_EMERGENCY_DAYS, "2 weeks".to_string(), None),
    };
    let hits = impact.is_some();
    let tx = db::Atomic::begin(conn)?;
    // Declaring puts the app in Emergency mode.
    set_mode(&tx, true)?;
    let now = now_iso();
    let ev = new_id();
    tx.execute(
        "INSERT INTO stress_event (id, kind, title, started_on, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![ev, stress_kind(scenario), format!("Emergency: {name}"), today, now],
    )?;
    let st = EmergencyState {
        active: true,
        scenario: scenario.map(String::from),
        scenario_name: name.clone(),
        expected: expected.into(),
        expected_days: days,
        expected_label: label,
        aftermath_on: (!hits).then(|| today.to_string()),
        aftermath_at: (!hits).then(|| now.clone()),
        started_at: now,
        started_on: today.into(),
        rations: "normal".into(),
        rations_at: None,
        stress_event_id: ev.clone(),
        phase: if hits { "hits" } else { "aftermath" }.into(),
        stage: if hits { "event" } else { "acute" }.into(),
        stages: vec![(if hits { "event" } else { "acute" }.into(), now_iso())],
        impact,
        reached: vec![],
    };
    set_setting(&tx, "emergency", &serde_json::to_string(&st).unwrap())?;
    db::log_change(&tx, "stress_event", Some(&ev), "started", &format!("Emergency declared: {name}"))?;
    tx.commit()?;
    Ok(st)
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EndInput {
    pub what_happened: Option<String>,
    pub why: Option<String>,
    pub what_changes: Option<String>,
    /// Batch H: the kind of situation it was (Cynefin), optional.
    pub cynefin: Option<String>,
    /// The network audit: which ties held, which broke, which are new.
    #[serde(flatten)]
    pub ties: network::TieAudit,
}

/// End the emergency, with its after-action review (what happened, why, what changes).
pub fn end(conn: &Connection, review: &EndInput, today: &str) -> Result<String, InvError> {
    let st = state(conn)?;
    if !st.active {
        return Err(bad("No emergency is in progress."));
    }
    let (held, broke, new) = review.ties.clean(conn)?.json();
    let cynefin = crate::complexity::domain(&review.cynefin)?;
    let mut stages = st.stages.clone();
    stages.push(("adaptation".into(), now_iso()));
    let tx = db::Atomic::begin(conn)?;
    // Ending an emergency leaves Emergency mode (user decision 2026-11-23).
    set_mode(&tx, false)?;
    tx.execute(
        "UPDATE stress_event SET ended_on = ?2, what_happened = ?3, why = ?4, what_changes = ?5, modified_at = ?6,
           ties_held = ?7, ties_broke = ?8, ties_new = ?9, stages = ?10, cynefin = ?11 WHERE id = ?1",
        params![
            st.stress_event_id, today, clean(&review.what_happened), clean(&review.why), clean(&review.what_changes), now_iso(), held, broke, new,
            serde_json::to_string(&stages).unwrap(), cynefin
        ],
    )?;
    tx.execute("DELETE FROM household_setting WHERE key = 'emergency'", [])?;
    db::log_change(&tx, "stress_event", Some(&st.stress_event_id), "ended", &format!("Emergency ended: {}", st.scenario_name))?;
    tx.commit()?;
    Ok(st.stress_event_id)
}

/// The sudden event has passed ("It has passed"): switch to the aftermath and start the day count.
pub fn passed(conn: &Connection, today: &str) -> Result<EmergencyState, InvError> {
    let mut st = state(conn)?;
    if !st.active {
        return Err(bad("No emergency is in progress."));
    }
    if st.in_aftermath() {
        return Err(bad("The emergency is already in its aftermath."));
    }
    parse_date(today)?;
    st.phase = "aftermath".into();
    st.aftermath_on = Some(today.into());
    st.aftermath_at = Some(now_iso());
    st.stage = "acute".into();
    st.stages.push(("acute".into(), now_iso()));
    set_setting(conn, "emergency", &serde_json::to_string(&st).unwrap())?;
    db::log_change(conn, "stress_event", Some(&st.stress_event_id), "updated", &format!("{} has passed: aftermath begins", st.scenario_name))?;
    Ok(st)
}

/// Move the emergency on to "recovery" or "rebuilding" (or back to "acute"),
/// once the sudden event has passed. Ending it is adaptation: the review.
pub fn set_stage(conn: &Connection, stage: &str) -> Result<EmergencyState, InvError> {
    let mut st = state(conn)?;
    if !st.active {
        return Err(bad("No emergency is in progress."));
    }
    if !st.in_aftermath() {
        return Err(bad("First mark that it has passed."));
    }
    if !["acute", "recovery", "rebuilding"].contains(&stage) {
        return Err(bad("The stages after the event are acute, recovery and rebuilding. End the emergency to review it."));
    }
    if current_stage(&st) == stage {
        return Ok(st);
    }
    st.stage = stage.into();
    st.stages.push((stage.into(), now_iso()));
    set_setting(conn, "emergency", &serde_json::to_string(&st).unwrap())?;
    db::log_change(conn, "stress_event", Some(&st.stress_event_id), "updated", &format!("{}: {}", st.scenario_name, stage_label(stage)))?;
    Ok(st)
}

/// The stage now: "preparedness" with no emergency; older emergencies without a stage read from their phase.
pub fn current_stage(st: &EmergencyState) -> &str {
    if !st.active {
        "preparedness"
    } else if !st.stage.is_empty() {
        &st.stage
    } else if st.in_aftermath() {
        "acute"
    } else {
        "event"
    }
}

/// The household confirms a ration level ("normal" or "reduced").
pub fn set_rations(conn: &Connection, level: &str) -> Result<EmergencyState, InvError> {
    let mut st = state(conn)?;
    if !st.active {
        return Err(bad("Rations are set during an emergency. Declare one first."));
    }
    if level != "normal" && level != "reduced" {
        return Err(bad("Rations are normal or reduced."));
    }
    st.rations = level.into();
    st.rations_at = Some(now_iso());
    set_setting(conn, "emergency", &serde_json::to_string(&st).unwrap())?;
    let what = if level == "reduced" { "Reduced rations (2/3 of energy need) confirmed" } else { "Normal rations confirmed" };
    db::log_change(conn, "household_setting", None, "saved", what)?;
    Ok(st)
}

/// Reminder kinds that escalate from warning to critical during an emergency (spec: "In
/// Emergency mode, thresholds tighten: warnings can escalate to critical"). Reviews and
/// paperwork (rotation, seasonal, birthdays, certificates, goals, gifts) do not.
pub const ESCALATE: &[&str] = &["expiring", "water", "out", "reorder", "spare", "task", "drill", "unsecured", "weapon_check"];
/// A critical reminder can be snoozed at most this long.
const CRITICAL_SNOOZE_DAYS: i64 = 3;

pub fn escalate(reminders: &mut [crate::rhythm::Reminder]) {
    for r in reminders.iter_mut() {
        if r.tier == "warning" && ESCALATE.contains(&r.kind.as_str()) {
            r.tier = "critical".into();
            r.max_snooze_days = r.max_snooze_days.min(CRITICAL_SNOOZE_DAYS);
            r.detail = format!("{} Raised to critical during the emergency.", r.detail);
        }
    }
}

// ----------------------------------------------------------------- rations

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonRation {
    pub name: String,
    pub normal_kcal: f64,
    pub reduced_kcal: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// "reduced" or "normal".
    pub to: String,
    pub why: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rations {
    pub level: String,
    pub people: Vec<PersonRation>,
    pub incomplete_profiles: Vec<String>,
    /// Household energy need a day, at normal and at the current level.
    pub need_kcal_day: f64,
    pub plan_kcal_day: f64,
    /// Food days at normal and at reduced rations; the nutrient that runs out first.
    pub food_days: Option<f64>,
    pub food_days_reduced: Option<f64>,
    pub limiting: Option<String>,
    /// Counted without the fridge and freezer when the scenario takes the grid.
    pub shelf_stable_only: bool,
    /// Food logged as used since the emergency began, per day.
    pub actual_kcal_day: Option<f64>,
    /// Food days at the pace actually eaten, when it is faster than plan.
    pub pace_days: Option<f64>,
    pub day: i64,
    pub expected_days: i64,
    pub remaining_days: i64,
    pub water_days: Option<f64>,
    pub suggestion: Option<Suggestion>,
    pub notes: Vec<String>,
}

/// Logged use counts as "faster than plan" above this share of the plan.
pub const PACE_TOLERANCE: f64 = 1.10;

fn kcal_used_since(conn: &Connection, since: &str) -> Result<f64, InvError> {
    let mut stmt = conn.prepare(
        "SELECT r.quantity, p.attributes, c.code, s.name FROM stock_reduction r
         JOIN lot l ON l.id = r.lot_id JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
         LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE r.deleted = 0 AND r.reason = 'used' AND r.occurred_on >= ?1",
    )?;
    let rows = stmt.query_map([since], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?)))?;
    let mut kcal = 0.0;
    for row in rows {
        let (qty, attrs, code, sub) = row?;
        if code != 1 || matches!(sub.as_deref(), Some("Water") | Some("Filters")) {
            continue;
        }
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let servings = readiness::num(&attrs, "servings_per_container").unwrap_or(0.0);
        let per = crate::usda::nutrition(&attrs).per_serving.into_iter().find(|v| v.key == "calories").and_then(|v| v.amount).unwrap_or(0.0);
        kcal += qty * servings * per;
    }
    Ok(kcal)
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Daily use compared with the plan, and whether to change the ration level. The app
/// only suggests; the household confirms (user decision, 2026-11-20).
pub fn rations(conn: &Connection, today: &str) -> Result<Rations, InvError> {
    let st = state(conn)?;
    let level = if st.active { st.rations.clone() } else { "normal".into() };
    let (members, incomplete_profiles) = readiness::load_members(conn, today)?;
    let people: Vec<PersonRation> = members
        .iter()
        .filter_map(|m| m.needs.get("calories").map(|k| PersonRation { name: m.name.clone(), normal_kcal: k.round(), reduced_kcal: (k * REDUCED_RATION).round() }))
        .collect();
    let need: f64 = people.iter().map(|p| p.normal_kcal).sum();
    let factor = if level == "reduced" { REDUCED_RATION } else { 1.0 };

    let scenario = st.scenario.as_deref().and_then(|id| crate::testrun::engine::scenarios().into_iter().find(|s| s.id == id));
    let shelf_stable_only = scenario.as_ref().is_some_and(|s| s.grid_lost_day.is_some());
    let rd = readiness::compute(conn, today)?;
    let figs = if shelf_stable_only { &rd.shelf_stable } else { &rd.with_power };
    // Rations are set by energy (2/3 of each person's energy need), so calories decide; another
    // nutrient that runs out first is named in a note, since cutting portions does not fix it.
    let kcal = figs.nutrients.iter().find(|n| n.key == "calories");
    let food_days = kcal.and_then(|n| n.days);
    let food_days_reduced = kcal.and_then(|n| n.reduced_days);

    // The day count runs from the start of the aftermath; while a sudden event is hitting it is day 0.
    let day = if st.active && st.in_aftermath() { (parse_date(today)? - parse_date(st.day_one())?).whole_days() + 1 } else { 0 };
    let expected_days = if st.active { st.expected_days } else { 0 };
    let remaining_days = if day == 0 { expected_days } else { (expected_days - day + 1).max(0) };

    let mut notes = vec!["Water is never rationed: drink to need.".to_string()];
    let head = &figs.calories_and_macros;
    if let (Some(name), Some(d)) = (&head.limiting, head.days) {
        if name != "Calories" && food_days.is_some_and(|f| d < f) {
            notes.push(format!("{name} runs out first, in {} days. Cutting portions does not fix that: add food with {}.", round1(d), name.to_lowercase()));
        }
    }
    let (mut actual, mut pace_days) = (None, None);
    if st.active && day >= 1 {
        let used = kcal_used_since(conn, st.day_one())?;
        if used > 0.0 {
            let a = used / day as f64;
            actual = Some(a.round());
            let plan = need * factor;
            if plan > 0.0 && a > plan * PACE_TOLERANCE {
                // The food left lasts (days at this level) × plan ÷ actual.
                let at_level = if level == "reduced" { food_days_reduced } else { food_days };
                pace_days = at_level.map(|d| round1(d * plan / a));
                notes.push(format!("Eating faster than plan: about {} kcal a day logged against {} planned.", a.round(), plan.round()));
            }
        } else {
            notes.push("No food has been logged as used since the emergency began; take food from stock to compare use with plan.".into());
        }
    }

    let suggestion = if !st.active || food_days.is_none() || need <= 0.0 {
        None
    } else {
        let normal = food_days.unwrap();
        let reduced = food_days_reduced.unwrap_or(normal / REDUCED_RATION);
        let horizon_now = pace_days.unwrap_or(if level == "reduced" { reduced } else { normal });
        let rem = remaining_days as f64;
        if level == "normal" && horizon_now < rem {
            Some(Suggestion {
                to: "reduced".into(),
                why: format!(
                    "Food lasts {} days at normal rations, but {} is expected to last {} more days. At 2/3 rations it lasts {} days.",
                    round1(horizon_now),
                    st.scenario_name,
                    remaining_days,
                    round1(reduced)
                ),
            })
        } else if level == "reduced" && pace_days.is_none() && normal >= rem {
            Some(Suggestion { to: "normal".into(), why: format!("Food now lasts {} days at normal rations, which covers the {} days expected to remain.", round1(normal), remaining_days) })
        } else {
            None
        }
    };

    Ok(Rations {
        level,
        people,
        incomplete_profiles,
        need_kcal_day: need,
        plan_kcal_day: (need * factor).round(),
        food_days: food_days.map(round1),
        food_days_reduced: food_days_reduced.map(round1),
        limiting: head.limiting.clone(),
        shelf_stable_only,
        actual_kcal_day: actual,
        pace_days,
        day,
        expected_days,
        remaining_days,
        water_days: rd.water.days.map(round1),
        suggestion,
        notes,
    })
}

// ------------------------------------------------------- plan walk-through

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanWalk {
    pub plan_id: String,
    pub title: String,
    pub steps: Vec<String>,
    pub after_steps: Vec<String>,
    pub roles: Vec<String>,
    /// What the plan is missing for this event.
    pub gaps: Vec<String>,
    pub last_drill: Option<String>,
    pub drill_overdue: bool,
}

/// The plans that answer a Test Run scenario, with their gaps (spec: "Running a scenario's
/// Test Run walks through its plan as well as its supplies").
pub fn walk(conn: &Connection, scenario: &str, today: &str) -> Result<Vec<PlanWalk>, InvError> {
    let all_roles = roles(conn)?;
    let all_drills = drills(conn, today)?;
    let comms = comms(conn)?;
    let care_needed: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM person WHERE deleted = 0 AND needs_care = 1 AND circle_id = 'c0000000-0000-4000-8000-000000000001')", [], |r| r.get(0)).unwrap_or(false);
    let mut out = vec![];
    for p in plans(conn, today)?.into_iter().filter(|p| p.input.scenarios.iter().any(|s| s == scenario)) {
        let i = &p.input;
        let mut gaps = vec![];
        let need = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
        match i.event.as_str() {
            "tornado" | "shelter_in_place" if need(&i.shelter_spot) => gaps.push("No shelter spot named.".into()),
            "fire" if need(&i.exits) => gaps.push("No exit routes named.".into()),
            _ => {}
        }
        if i.event == "fire" && need(&i.meet_near) {
            gaps.push("No outside meeting spot.".into());
        }
        if i.event == "evacuation" {
            if need(&i.meet_far) {
                gaps.push("No meeting point outside the neighborhood.".into());
            }
            if need(&i.destination) {
                gaps.push("No out-of-region destination.".into());
            }
            if need(&i.routes) {
                gaps.push("No routes.".into());
            }
        }
        if i.after_steps.is_empty() {
            gaps.push("No 'Afterward' steps for the aftermath.".into());
        }
        let roles: Vec<String> = all_roles.iter().filter(|r| r.plan_id.is_none() || r.plan_id.as_deref() == Some(&p.id)).map(|r| format!("{}: {}", r.person, r.duty_label)).collect();
        if roles.is_empty() {
            gaps.push("No roles: who gets the children, go-bags, medicine and documents.".into());
        }
        if comms.out_of_town.is_none() {
            gaps.push("No out-of-town contact in the communications plan.".into());
        }
        // The two duties added with the walk-through (F23): someone to care for those who need it, and in
        // the cold and dark, someone to keep the heat and fuel.
        let mine = |d: &str| all_roles.iter().any(|r| r.duty == d && (r.plan_id.is_none() || r.plan_id.as_deref() == Some(&p.id)));
        if care_needed && !mine("care") {
            gaps.push("No one cares for the household member who needs care.".into());
        }
        if !mine("power") {
            gaps.push("No one gets the computer and backup energy sources.".into());
        }
        if matches!(i.event.as_str(), "winter_storm" | "power_outage") && !mine("heat") {
            gaps.push("No one keeps the heat and fuel.".into());
        }
        let drill = all_drills.iter().find(|d| d.input.plan_id.as_deref() == Some(&p.id));
        let last_drill = drill.and_then(|d| d.logs.first()).map(|l| l.done_at.clone());
        let drill_overdue = drill.is_some_and(|d| d.overdue);
        if drill.is_none() {
            gaps.push("No drill scheduled.".into());
        } else if drill_overdue {
            gaps.push("Its drill is overdue.".into());
        }
        out.push(PlanWalk { plan_id: p.id.clone(), title: i.title.clone(), steps: i.steps.clone(), after_steps: i.after_steps.clone(), roles, gaps, last_drill, drill_overdue });
    }
    Ok(out)
}

// ---------------------------------------------------------------- undesignated roles

/// A duty a plan needs that nobody holds yet (author, 2026-12-10: "if a plan requires a role that hasn't been
/// designated yet I suppose that alert should have a home ('Undesignated Roles' tab or section) within Household
/// for us to chose a drop down as to who might take the role, however lets not force designations because household
/// members might not be able to competently fill it at the moment"). Shown, never required.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Undesignated {
    pub duty: String,
    pub duty_label: String,
    /// Why the plans need it, in words.
    pub why: String,
    /// The plans that need it.
    pub plans: Vec<String>,
}

/// The duties each plan needs, from the household and the event: children if any are under 18, care if someone
/// needs care, medicine if anyone takes a medicine on schedule, communications always; go-bags and documents for
/// leaving and fire; shutoffs for leaving, fire, flood and earthquake; heat and fuel for winter storms and outages.
pub fn undesignated(conn: &Connection, today: &str) -> Result<Vec<Undesignated>, InvError> {
    let people = crate::household::list(conn, today).map_err(|e| bad(&e.to_string()))?;
    let children = people.iter().any(|p| p.age_years.is_some_and(|a| a < 18));
    let care = people.iter().any(|p| p.needs_care);
    let medicine: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM med_plan WHERE deleted = 0)", [], |r| r.get(0)).unwrap_or(false);
    let all_roles = roles(conn)?;
    let mut out: Vec<Undesignated> = vec![];
    for p in plans(conn, today)? {
        let e = p.input.event.as_str();
        let leaving = matches!(e, "evacuation" | "fire");
        let mut need: Vec<(&str, &str)> = vec![
            ("communications", "every plan needs someone to call the out-of-town contact"),
            ("power", "every plan needs someone to bring the computer this app is on and the means to charge it"),
        ];
        if children {
            need.push(("children", "the household has children"));
        }
        if care {
            need.push(("care", "someone in the household needs care"));
        }
        if medicine {
            need.push(("medicine", "someone takes a medicine on schedule"));
        }
        if leaving {
            need.push(("go_bags", "leaving home takes the go-bags"));
            need.push(("documents", "leaving home takes the documents"));
        }
        if leaving || matches!(e, "flood" | "earthquake") {
            need.push(("shutoffs", "the utilities may need shutting off"));
        }
        if matches!(e, "winter_storm" | "power_outage") {
            need.push(("heat", "a winter storm or outage needs the heat and fuel kept"));
        }
        for (duty, why) in need {
            if all_roles.iter().any(|r| r.duty == duty && (r.plan_id.is_none() || r.plan_id.as_deref() == Some(&p.id))) {
                continue;
            }
            match out.iter_mut().find(|u| u.duty == duty) {
                Some(u) => u.plans.push(p.input.title.clone()),
                None => out.push(Undesignated { duty: duty.into(), duty_label: duty_label(duty).into(), why: why.into(), plans: vec![p.input.title.clone()] }),
            }
        }
    }
    Ok(out)
}
