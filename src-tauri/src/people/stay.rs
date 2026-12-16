//! Who lives under our roof, and when (migration 0015; user decision,
//! 2026-11-19).
//!
//! ```text
//! outside contact ──take_in──► household circle ──depart──► Extended family (family)
//!                    (stay opens)                 (stay closes)  or Parish, town and civic (others)
//! ```
//!
//! Family proper is the household's ties of blood and marriage, adopted
//! children included. Renters, boarders, caregivers and visitors living with
//! us are not family; their tier is Parish, town and civic. While they live
//! here they are in the household circle, so food, water and Test Run count
//! them; when they leave, they move out of it and the figures follow.

use super::{bad, circle_of};
use crate::db::{self, new_id, now_iso};
use crate::household::relations::{self, FAMILY, HOUSEHOLD, MEMBER_KINDS};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const EXTENDED_FAMILY: &str = "c0000000-0000-4000-8000-000000000002";
pub const PARISH_TOWN_CIVIC: &str = "c0000000-0000-4000-8000-000000000004";

/// The tier names a household member can have.
pub const TIER_FAMILY: &str = "Family";
pub const TIER_PARISH: &str = "Parish, town and civic";

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stay {
    pub id: String,
    pub arrived_on: Option<String>,
    pub departed_on: Option<String>,
    pub member_kind: Option<String>,
    /// "boarder", "family", "prolonged visitor"...
    pub kind_label: String,
    pub notes: Option<String>,
}

fn kind_label(k: Option<&str>) -> String {
    match k {
        Some("family") => "family".into(),
        Some(k) => MEMBER_KINDS.iter().find(|(x, _)| *x == k).map(|(_, l)| l.to_string()).unwrap_or_else(|| "household member".into()),
        None => "household member".into(),
    }
}

/// Every stay of a person, latest first.
pub fn of(conn: &Connection, person: &str) -> Result<Vec<Stay>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT id, arrived_on, departed_on, member_kind, notes FROM stay WHERE deleted = 0 AND person_id = ?1
         ORDER BY departed_on IS NOT NULL, COALESCE(departed_on, arrived_on) DESC",
    )?;
    let rows = stmt.query_map([person], |r| {
        let k: Option<String> = r.get(3)?;
        Ok(Stay { id: r.get(0)?, arrived_on: r.get(1)?, departed_on: r.get(2)?, kind_label: kind_label(k.as_deref()), member_kind: k, notes: r.get(4)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Is this household member family proper: tied by blood or marriage
/// (adoption included) to someone else in the household? A member with no
/// ties at all (say, the only person entered so far) counts as family; a
/// member whose only tie is "household member" does not.
pub fn is_family(conn: &Connection, person: &str) -> Result<bool, InvError> {
    if has_family_tie(conn, person)? {
        return Ok(true);
    }
    let n: i64 = conn.query_row(
        &format!(
            "SELECT count(*) FROM person_relation r JOIN person o ON o.id = r.other_id
             WHERE r.deleted = 0 AND o.deleted = 0 AND o.circle_id = '{HOUSEHOLD}' AND r.person_id = ?1 AND r.role = 'household_member'"
        ),
        [person],
        |r| r.get(0),
    )?;
    Ok(n == 0)
}

/// Tied by blood or marriage to someone in the household.
fn has_family_tie(conn: &Connection, person: &str) -> Result<bool, InvError> {
    let roles = |list: &[&str]| list.iter().map(|r| format!("'{r}'")).collect::<Vec<_>>().join(",");
    let count = |set: String| -> rusqlite::Result<i64> {
        conn.query_row(
            &format!(
                "SELECT count(*) FROM person_relation r JOIN person o ON o.id = r.other_id
                 WHERE r.deleted = 0 AND o.deleted = 0 AND o.circle_id = '{HOUSEHOLD}' AND r.person_id = ?1 AND r.role IN ({set})"
            ),
            [person],
            |r| r.get(0),
        )
    };
    Ok(count(roles(FAMILY))? > 0)
}

/// The tier of someone living with us: Family, or Parish, town and civic.
pub fn tier(conn: &Connection, person: &str) -> Result<&'static str, InvError> {
    Ok(if is_family(conn, person)? { TIER_FAMILY } else { TIER_PARISH })
}

fn open_stay(conn: &Connection, person: &str) -> Result<Option<(String, Option<String>)>, InvError> {
    Ok(conn
        .query_row("SELECT id, arrived_on FROM stay WHERE deleted = 0 AND person_id = ?1 AND departed_on IS NULL", [person], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?)
}

/// The day someone still living with us arrived, if recorded.
pub fn living_since(conn: &Connection, person: &str) -> Result<Option<String>, InvError> {
    Ok(open_stay(conn, person)?.and_then(|s| s.1))
}

fn date(d: &str, what: &str) -> Result<String, InvError> {
    let d = d.trim();
    parse_date(d).map_err(|_| bad(&format!("{what}: use a date like 2026-11-19.")))?;
    Ok(d.to_string())
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct TakeIn {
    pub person_id: String,
    pub arrived_on: String,
    /// family, renter, boarder, caregiver, prolonged_visitor or other.
    pub member_kind: String,
    /// The family member who takes them in; the household relationship then
    /// reaches the whole family. Defaults to the oldest family member.
    pub host_id: Option<String>,
    pub notes: Option<String>,
}

/// Someone comes to live with us. An outside contact moves into the
/// household; a household member already here (a boarder entered on the
/// Household screen) just gets their arrival recorded.
pub fn take_in(conn: &Connection, t: &TakeIn) -> Result<(), InvError> {
    let arrived = date(&t.arrived_on, "Arrived")?;
    let kind = t.member_kind.as_str();
    if kind != "family" && !MEMBER_KINDS.iter().any(|(k, _)| *k == kind) {
        return Err(bad("Choose how they live with us: family, renter, boarder, caregiver, prolonged visitor or other."));
    }
    let circle = circle_of(conn, &t.person_id)?;
    if open_stay(conn, &t.person_id)?.is_some() {
        return Err(bad("They already live with us. Record their departure first."));
    }
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    if circle != HOUSEHOLD {
        let family: Vec<String> = tx
            .prepare("SELECT id FROM person WHERE deleted = 0 AND circle_id = ?1 ORDER BY birth_date IS NULL, birth_date, name")?
            .query_map([HOUSEHOLD], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut hosts = vec![];
        for f in &family {
            if is_family(&tx, f)? {
                hosts.push(f.clone());
            }
        }
        if hosts.is_empty() {
            return Err(bad("Add the family on the Household screen first."));
        }
        tx.execute("UPDATE person SET circle_id = ?2, modified_at = ?3 WHERE id = ?1", params![t.person_id, HOUSEHOLD, now])?;
        if kind == "family" {
            if !has_family_tie(&tx, &t.person_id)? {
                return Err(bad("Family must be related by blood or marriage: set how they are related (son, aunt, cousin...) under How we know them, then take them in."));
            }
        } else {
            let host = match &t.host_id {
                Some(h) if hosts.contains(h) => h.clone(),
                Some(_) => return Err(bad("The host must be a family member who lives here.")),
                None => hosts[0].clone(),
            };
            relations::set(&tx, &t.person_id, &host, Some("household_member"), Some(kind), false).map_err(|e| bad(&e.to_string()))?;
        }
    }
    tx.execute(
        "INSERT INTO stay (id, person_id, arrived_on, member_kind, notes, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![new_id(), t.person_id, arrived, kind, super::text(&t.notes), now],
    )?;
    db::log_change(&tx, "stay", Some(&t.person_id), "arrived", &format!("Came to live with us on {arrived}"))?;
    tx.commit()?;
    Ok(())
}

/// Someone who lived with us leaves. Family move to Extended family; others
/// to Parish, town and civic. Their household-member ties end; ties of blood
/// and marriage stay. Returns the tier they moved to.
pub fn depart(conn: &Connection, person: &str, departed_on: &str) -> Result<&'static str, InvError> {
    let departed = date(departed_on, "Left")?;
    if circle_of(conn, person)? != HOUSEHOLD {
        return Err(bad("They don't live with us now."));
    }
    let left: i64 = conn.query_row("SELECT count(*) FROM person WHERE deleted = 0 AND circle_id = ?1 AND id != ?2", params![HOUSEHOLD, person], |r| r.get(0))?;
    if left == 0 {
        return Err(bad("The household can't be left empty."));
    }
    let family = is_family(conn, person)?;
    let kind: Option<String> = conn
        .query_row(
            "SELECT member_kind FROM person_relation WHERE deleted = 0 AND person_id = ?1 AND role = 'household_member' LIMIT 1",
            [person],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    match open_stay(&tx, person)? {
        Some((id, arrived)) => {
            if arrived.as_deref().is_some_and(|a| a > departed.as_str()) {
                return Err(bad("They can't leave before they arrived."));
            }
            tx.execute("UPDATE stay SET departed_on = ?2, modified_at = ?3 WHERE id = ?1", params![id, departed, now])?;
        }
        None => {
            let k = if family { Some("family".to_string()) } else { kind };
            tx.execute(
                "INSERT INTO stay (id, person_id, departed_on, member_kind, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![new_id(), person, departed, k, now],
            )?;
        }
    }
    tx.execute(
        "UPDATE person_relation SET deleted = 1, modified_at = ?2 WHERE deleted = 0 AND (person_id = ?1 OR other_id = ?1) AND role IN ('household_member', 'hosts')",
        params![person, now],
    )?;
    let (to, tier) = if family { (EXTENDED_FAMILY, "Extended family") } else { (PARISH_TOWN_CIVIC, TIER_PARISH) };
    tx.execute("UPDATE person SET circle_id = ?2, head_of_household = 0, modified_at = ?3 WHERE id = ?1", params![person, to, now])?;
    db::log_change(&tx, "stay", Some(person), "departed", &format!("Left on {departed}; now {tier}"))?;
    tx.commit()?;
    Ok(tier)
}
