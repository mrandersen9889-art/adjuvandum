//! Batch H: Complexity Science at the household level.
//!
//! ```text
//! household_system ─ needs (power, water, fuel, internet, cell, a person, another system)
//!                  └ backups (an inventory item or a note, covering one kind of need)
//!        │
//!        └─► cascade(input fails) ─► round 1: systems that need it and have no backup fail
//!                                    round 2: systems that need THOSE systems fail ...
//!                                    covered: systems kept running by a backup
//! hazard_trigger ─ hazard, what to watch, the line, what we do before it (→ a plan)
//! cynefin ─ clear / complicated / complex / chaotic, on reviews (end of an emergency,
//!           drills, Hunker-Down reviews)
//! ```
//!
//! Nothing here is stored as a score: cascades are worked out each time from the
//! household's own entries.

#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

// ------------------------------------------------------- dependency chain

/// The kinds of need a household system can have, with how each reads.
pub const NEED_KINDS: &[(&str, &str)] = &[
    ("power", "Grid power"),
    ("water", "City water"),
    ("fuel", "Fuel (gas line, propane or delivery)"),
    ("internet", "Internet service"),
    ("cell", "Cell service"),
    ("person", "A person"),
    ("system", "Another system"),
];

pub fn need_label(kind: &str) -> &'static str {
    NEED_KINDS.iter().find(|(k, _)| *k == kind).map(|(_, l)| *l).unwrap_or("Something else")
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Need {
    pub kind: String,
    /// The person (kind "person") or the system (kind "system"); otherwise None.
    #[serde(rename = "ref")]
    pub reference: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Backup {
    /// The kind of need it covers.
    pub covers: String,
    pub product_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemInput {
    pub name: String,
    pub needs: Vec<Need>,
    pub backups: Vec<Backup>,
    pub vital: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupView {
    pub covers: String,
    pub text: String,
    /// False when it names an inventory item with none on hand.
    pub usable: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdSystem {
    pub id: String,
    #[serde(flatten)]
    pub input: SystemInput,
    /// Each need in words ("Grid power", "Kaia", "Phone charging").
    pub needs_text: Vec<String>,
    pub backups_text: Vec<BackupView>,
}

fn person_name(conn: &Connection, id: &str) -> Result<String, InvError> {
    Ok(conn
        .query_row("SELECT name FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get::<_, String>(0))
        .optional()?
        .unwrap_or_else(|| "someone no longer listed".into()))
}

fn product_on_hand(conn: &Connection, id: &str) -> Result<Option<(String, f64)>, InvError> {
    Ok(conn
        .query_row(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, (SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand l WHERE l.product_id = p.id)
             FROM product p WHERE p.id = ?1 AND p.deleted = 0",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn raw_systems(conn: &Connection) -> Result<Vec<(String, SystemInput)>, InvError> {
    let mut stmt = conn.prepare("SELECT id, name, needs, backups, vital, notes FROM household_system WHERE deleted = 0 ORDER BY sort, name")?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                SystemInput {
                    name: r.get(1)?,
                    needs: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
                    backups: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                    vital: r.get::<_, i64>(4)? == 1,
                    notes: r.get(5)?,
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn need_text(conn: &Connection, n: &Need, names: &BTreeMap<String, String>) -> Result<String, InvError> {
    Ok(match (n.kind.as_str(), &n.reference) {
        ("person", Some(id)) => person_name(conn, id)?,
        ("system", Some(id)) => names.get(id).cloned().unwrap_or_else(|| "a system no longer listed".into()),
        (k, _) => need_label(k).to_string(),
    })
}

fn backup_view(conn: &Connection, b: &Backup) -> Result<BackupView, InvError> {
    let mut parts = vec![];
    let mut usable = true;
    if let Some(pid) = &b.product_id {
        match product_on_hand(conn, pid)? {
            Some((name, qty)) => {
                usable = qty > 0.0;
                parts.push(if usable { name } else { format!("{name} (none on hand)") });
            }
            None => {
                usable = false;
                parts.push("an item no longer listed".into());
            }
        }
    }
    if let Some(n) = clean(&b.note) {
        parts.push(n);
    }
    // A note alone is the household's word that the backup exists.
    if b.product_id.is_none() && parts.is_empty() {
        usable = false;
    }
    Ok(BackupView { covers: b.covers.clone(), text: parts.join(": "), usable })
}

pub fn systems(conn: &Connection) -> Result<Vec<HouseholdSystem>, InvError> {
    let raw = raw_systems(conn)?;
    let names: BTreeMap<String, String> = raw.iter().map(|(id, s)| (id.clone(), s.name.clone())).collect();
    let mut out = vec![];
    for (id, input) in raw {
        let needs_text = input.needs.iter().map(|n| need_text(conn, n, &names)).collect::<Result<_, _>>()?;
        let backups_text = input.backups.iter().map(|b| backup_view(conn, b)).collect::<Result<_, _>>()?;
        out.push(HouseholdSystem { id, input, needs_text, backups_text });
    }
    Ok(out)
}

pub fn save_system(conn: &Connection, id: Option<&str>, s: &SystemInput) -> Result<String, InvError> {
    let name = s.name.trim();
    if name.is_empty() {
        return Err(bad("Name the system, such as \"Furnace\"."));
    }
    let mut needs = vec![];
    for n in &s.needs {
        if !NEED_KINDS.iter().any(|(k, _)| *k == n.kind) {
            return Err(bad("Each need is power, water, fuel, internet, cell service, a person or another system."));
        }
        let reference = clean(&n.reference);
        if (n.kind == "person" || n.kind == "system") && reference.is_none() {
            return Err(bad(if n.kind == "person" { "Choose the person it needs." } else { "Choose the system it needs." }));
        }
        if n.kind == "system" && reference.as_deref() == id {
            return Err(bad("A system can't need itself."));
        }
        let need = Need { kind: n.kind.clone(), reference: if n.kind == "person" || n.kind == "system" { reference } else { None } };
        if !needs.contains(&need) {
            needs.push(need);
        }
    }
    let mut backups = vec![];
    for b in &s.backups {
        let b = Backup { covers: b.covers.clone(), product_id: clean(&b.product_id), note: clean(&b.note) };
        if b.product_id.is_none() && b.note.is_none() {
            continue;
        }
        if !NEED_KINDS.iter().any(|(k, _)| *k == b.covers) {
            return Err(bad("Say which need the backup covers."));
        }
        backups.push(b);
    }
    let (needs_j, backups_j) = (serde_json::to_string(&needs).unwrap(), serde_json::to_string(&backups).unwrap());
    let now = now_iso();
    let id = match id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE household_system SET name = ?2, needs = ?3, backups = ?4, vital = ?5, notes = ?6, modified_at = ?7 WHERE id = ?1 AND deleted = 0",
                params![id, name, needs_j, backups_j, s.vital as i64, clean(&s.notes), now],
            )?;
            if n == 0 {
                return Err(bad("That system is no longer saved."));
            }
            id.to_string()
        }
        None => {
            let id = new_id();
            let sort: i64 = conn.query_row("SELECT COALESCE(MAX(sort), 0) + 1 FROM household_system", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO household_system (id, name, needs, backups, vital, notes, sort, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                params![id, name, needs_j, backups_j, s.vital as i64, clean(&s.notes), sort, now],
            )?;
            id
        }
    };
    db::log_change(conn, "household_system", Some(&id), "saved", &format!("Household system: {name}"))?;
    Ok(id)
}

pub fn delete_system(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE household_system SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "household_system", Some(id), "deleted", "Household system removed")?;
    Ok(())
}

// --------------------------------------------------------------- cascades

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fails {
    pub system: String,
    pub vital: bool,
    /// 1 = fails directly; 2 = fails because a system it needs failed; and so on.
    pub round: usize,
    /// What brought it down, in words.
    pub because: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Covered {
    pub system: String,
    pub by: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cascade {
    /// What fails first ("Grid power", "Kaia").
    pub input: String,
    pub need: Need,
    pub fails: Vec<Fails>,
    pub covered: Vec<Covered>,
    /// The longest chain: how many rounds the failure travels.
    pub depth: usize,
}

/// Every outside input the household's systems name: the basic kinds in use, then each person.
pub fn inputs(conn: &Connection) -> Result<Vec<Need>, InvError> {
    let mut kinds = BTreeSet::new();
    let mut people = BTreeSet::new();
    for (_, s) in raw_systems(conn)? {
        for n in s.needs {
            match n.kind.as_str() {
                "system" => {}
                "person" => {
                    if let Some(p) = n.reference {
                        people.insert(p);
                    }
                }
                k => {
                    kinds.insert(k.to_string());
                }
            }
        }
    }
    let mut out: Vec<Need> = NEED_KINDS.iter().filter(|(k, _)| kinds.contains(*k)).map(|(k, _)| Need { kind: k.to_string(), reference: None }).collect();
    out.extend(people.into_iter().map(|p| Need { kind: "person".into(), reference: Some(p) }));
    Ok(out)
}

/// What fails, round by round, when one input fails; and what backups keep running.
pub fn cascade(conn: &Connection, failed: &Need) -> Result<Cascade, InvError> {
    let views = systems(conn)?;
    let names: BTreeMap<String, String> = views.iter().map(|v| (v.id.clone(), v.input.name.clone())).collect();
    let input = need_text(conn, failed, &names)?;
    let mut down: BTreeMap<String, usize> = BTreeMap::new();
    let mut fails = vec![];
    let mut covered: BTreeMap<String, String> = BTreeMap::new();
    let mut round = 0;
    loop {
        round += 1;
        let mut new_down = vec![];
        for v in views.iter().filter(|v| !down.contains_key(&v.id)) {
            // The needs that are down this round.
            let hit: Vec<&Need> = v
                .input
                .needs
                .iter()
                .filter(|n| {
                    if n.kind == "system" {
                        n.reference.as_ref().is_some_and(|r| down.contains_key(r))
                    } else {
                        n.kind == failed.kind && n.reference == failed.reference
                    }
                })
                .collect();
            if hit.is_empty() {
                continue;
            }
            let mut uncovered = vec![];
            for n in hit {
                let backup = v.backups_text.iter().find(|b| b.covers == n.kind && b.usable);
                match backup {
                    Some(b) => {
                        covered.entry(v.input.name.clone()).or_insert_with(|| b.text.clone());
                    }
                    None => uncovered.push(n),
                }
            }
            if let Some(n) = uncovered.first() {
                let because = match (n.kind.as_str(), &n.reference) {
                    ("system", Some(r)) => format!("it needs {}", names.get(r).cloned().unwrap_or_default()),
                    _ => format!("it needs {}", input),
                };
                new_down.push((v.id.clone(), v.input.name.clone(), v.input.vital, because));
            }
        }
        if new_down.is_empty() {
            break;
        }
        for (id, name, vital, because) in new_down {
            covered.remove(&name);
            down.insert(id, round);
            fails.push(Fails { system: name, vital, round, because });
        }
    }
    let depth = fails.iter().map(|f| f.round).max().unwrap_or(0);
    Ok(Cascade {
        input,
        need: failed.clone(),
        fails,
        covered: covered.into_iter().map(|(system, by)| Covered { system, by }).collect(),
        depth,
    })
}

/// A cascade for every input in use, the widest first.
pub fn cascades(conn: &Connection) -> Result<Vec<Cascade>, InvError> {
    let mut out = inputs(conn)?.iter().map(|n| cascade(conn, n)).collect::<Result<Vec<_>, _>>()?;
    out.sort_by(|a, b| b.fails.len().cmp(&a.fails.len()).then(b.depth.cmp(&a.depth)));
    Ok(out)
}

// --------------------------------------------------------------- triggers

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TriggerInput {
    pub hazard: String,
    /// What to watch (a gauge, a forecast figure, an alert).
    pub watch: Option<String>,
    /// The line: the reading at which the household acts.
    pub line: Option<String>,
    /// What we do before it reaches us.
    pub action: Option<String>,
    pub plan_id: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trigger {
    pub id: String,
    #[serde(flatten)]
    pub input: TriggerInput,
    pub plan: Option<String>,
    /// Both the line and the action are set: the trigger is ready to use.
    pub set: bool,
}

pub fn triggers(conn: &Connection) -> Result<Vec<Trigger>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.hazard, t.watch, t.line, t.action, t.plan_id, p.title FROM hazard_trigger t
         LEFT JOIN emergency_plan p ON p.id = t.plan_id AND p.deleted = 0 WHERE t.deleted = 0 ORDER BY t.sort, t.hazard",
    )?;
    let rows = stmt.query_map([], |r| {
        let input = TriggerInput { hazard: r.get(1)?, watch: r.get(2)?, line: r.get(3)?, action: r.get(4)?, plan_id: r.get(5)? };
        let set = input.line.is_some() && input.action.is_some();
        Ok(Trigger { id: r.get(0)?, input, plan: r.get(6)?, set })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The triggers tied to one plan (shown beside it in Emergency mode).
pub fn triggers_for_plan(conn: &Connection, plan_id: &str) -> Result<Vec<Trigger>, InvError> {
    Ok(triggers(conn)?.into_iter().filter(|t| t.input.plan_id.as_deref() == Some(plan_id)).collect())
}

pub fn save_trigger(conn: &Connection, id: Option<&str>, t: &TriggerInput) -> Result<String, InvError> {
    let hazard = t.hazard.trim();
    if hazard.is_empty() {
        return Err(bad("Name the hazard, such as \"Flooding\"."));
    }
    let plan = clean(&t.plan_id);
    if let Some(p) = &plan {
        let ok: Option<String> = conn.query_row("SELECT id FROM emergency_plan WHERE id = ?1 AND deleted = 0", [p], |r| r.get(0)).optional()?;
        if ok.is_none() {
            return Err(bad("That plan is no longer saved."));
        }
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE hazard_trigger SET hazard = ?2, watch = ?3, line = ?4, action = ?5, plan_id = ?6, modified_at = ?7 WHERE id = ?1",
                params![id, hazard, clean(&t.watch), clean(&t.line), clean(&t.action), plan, now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            let sort: i64 = conn.query_row("SELECT COALESCE(MAX(sort), 0) + 1 FROM hazard_trigger", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO hazard_trigger (id, hazard, watch, line, action, plan_id, sort, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                params![id, hazard, clean(&t.watch), clean(&t.line), clean(&t.action), plan, sort, now],
            )?;
            id
        }
    };
    db::log_change(conn, "hazard_trigger", Some(&id), "saved", &format!("Trigger: {hazard}"))?;
    Ok(id)
}

pub fn delete_trigger(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE hazard_trigger SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "hazard_trigger", Some(id), "deleted", "Trigger removed")?;
    Ok(())
}

// ---------------------------------------------------------------- cynefin

/// Cynefin's four domains (Snowden, 1999; Snowden and Boone, 2007): the key,
/// the name, the one-line guide shown on reviews, and what fits the domain.
pub const DOMAINS: &[(&str, &str, &str, &str)] = &[
    ("clear", "Clear", "Cause and effect were plain; the right answer was known. Sense, categorize, respond: follow the plan.", "A written plan with steps"),
    ("complicated", "Complicated", "There was a right answer, but it took knowledge or an expert to find it. Sense, analyze, respond.", "Someone at hand with the skill, or an expert to call"),
    ("complex", "Complex", "Cause and effect showed only looking back. Probe, sense, respond: try small, safe steps and watch.", "Several independent ways to meet each need, and practice under stress"),
    ("chaotic", "Chaotic", "No time to think; acting came first, to stop the harm. Act, sense, respond.", "\"When it hits\" steps everyone has practiced"),
];

/// Checks an optional domain from a review form: None for blank.
pub fn domain(value: &Option<String>) -> Result<Option<String>, InvError> {
    match clean(value) {
        None => Ok(None),
        Some(v) if DOMAINS.iter().any(|(k, ..)| *k == v) => Ok(Some(v)),
        Some(_) => Err(bad("The kind of situation is clear, complicated, complex or chaotic.")),
    }
}

pub fn domain_name(key: &str) -> &'static str {
    DOMAINS.iter().find(|(k, ..)| *k == key).map(|d| d.1).unwrap_or("")
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DomainGuide {
    pub key: String,
    pub name: String,
    pub guide: String,
}

pub fn domain_guides() -> Vec<DomainGuide> {
    DOMAINS.iter().map(|(k, n, g, _)| DomainGuide { key: k.to_string(), name: n.to_string(), guide: g.to_string() }).collect()
}
