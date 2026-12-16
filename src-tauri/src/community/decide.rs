//! Who decides what the household shares (intake A2).
//!
//! Both spouses at the head of the household agree together. If one has died or is
//! missing, the other decides. If neither can, the next person in the household's
//! succession decides (the household calling order: heads first, then the oldest).
//! The point is that the leading people have talked it over; the app records who agreed.

use super::{bad, CResult};
use crate::db;
use crate::household::{relations, stages};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Decider {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Deciders {
    pub people: Vec<Decider>,
    /// In words: "Both spouses agree together." / "Mary decides: John is missing."
    pub why: String,
}

fn missing(conn: &Connection) -> CResult<Vec<String>> {
    let mut st = conn.prepare("SELECT id FROM person WHERE deleted = 0 AND missing_since IS NOT NULL")?;
    let v = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok(v)
}

fn name_of(conn: &Connection, id: &str) -> CResult<String> {
    Ok(conn.query_row("SELECT name FROM person WHERE id = ?1", [id], |r| r.get(0))?)
}

pub fn deciders(conn: &Connection, today: &str) -> CResult<Deciders> {
    let gone = missing(conn)?;
    let here = |id: &str| !gone.iter().any(|g| g == id);
    let Some(head) = stages::supreme_head(conn, today)? else {
        return Err(bad("Mark a head of household on the Household screen first: the heads decide what is shared."));
    };
    let rels = relations::list(conn).map_err(|e| InvError::Invalid(e.to_string()))?;
    const SPOUSE: &[&str] = &["husband", "wife", "spouse"];
    let spouse = rels
        .iter()
        .find(|r| r.person_id == head.id && SPOUSE.contains(&r.role.as_str()))
        .map(|r| r.other_id.clone())
        .or_else(|| rels.iter().find(|r| r.other_id == head.id && SPOUSE.contains(&r.role.as_str())).map(|r| r.person_id.clone()));
    let living = |id: &str| -> CResult<bool> {
        Ok(conn.query_row("SELECT COUNT(*) FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get::<_, i64>(0))? > 0)
    };
    let mut couple: Vec<String> = vec![head.id.clone()];
    if let Some(s) = spouse {
        if living(&s)? {
            couple.push(s);
        }
    }
    let present: Vec<String> = couple.iter().filter(|id| here(id)).cloned().collect();
    let people = |ids: &[String]| -> CResult<Vec<Decider>> { ids.iter().map(|id| Ok(Decider { id: id.clone(), name: name_of(conn, id)? })).collect() };
    match (couple.len(), present.len()) {
        (2, 2) => Ok(Deciders { people: people(&present)?, why: "Both spouses agree together.".into() }),
        (1, 1) => Ok(Deciders { people: people(&present)?, why: format!("{} decides as head of the household.", head.name) }),
        (2, 1) => {
            let away = couple.iter().find(|id| !here(id)).unwrap();
            Ok(Deciders { people: people(&present)?, why: format!("{} decides alone: {} is missing.", name_of(conn, &present[0])?, name_of(conn, away)?) })
        }
        _ => {
            // Neither can decide: the next in the household's succession who is an adult and present.
            let order = stages::household_order(conn, today)?;
            let next = order.people.iter().find(|p| here(&p.id) && !couple.contains(&p.id) && p.age.map_or(true, |a| a >= 18));
            match next {
                Some(p) => Ok(Deciders {
                    people: vec![Decider { id: p.id.clone(), name: p.name.clone() }],
                    why: format!("{} decides, next in the household's succession: the heads are missing.", p.name),
                }),
                None => Err(bad("No adult is present to decide for the household.")),
            }
        }
    }
}

/// Check that everyone who must agree has agreed; returns their names for the record.
pub fn check(conn: &Connection, today: &str, agreed: &[String]) -> CResult<String> {
    let d = deciders(conn, today)?;
    let missing: Vec<&str> = d.people.iter().filter(|p| !agreed.contains(&p.id)).map(|p| p.name.as_str()).collect();
    if !missing.is_empty() {
        return Err(bad(&if d.people.len() == 2 {
            format!("Both {} and {} need to agree: tick both names to show you have talked it over.", d.people[0].name, d.people[1].name)
        } else {
            format!("{} needs to agree first.", missing.join(" and "))
        }));
    }
    Ok(d.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(" and "))
}

/// Mark someone missing (Some(date)) or found (None). Their say passes to the next in line
/// while missing, and comes back the moment they are found.
pub fn set_missing(conn: &Connection, person_id: &str, since: Option<&str>) -> CResult<()> {
    if let Some(d) = since {
        parse_date(d)?;
    }
    let n = conn.execute("UPDATE person SET missing_since = ?1, modified_at = ?2 WHERE id = ?3 AND deleted = 0", params![since, db::now_iso(), person_id])?;
    if n == 0 {
        return Err(bad("That person is not on record."));
    }
    let name = name_of(conn, person_id)?;
    db::log_change(conn, "person", Some(person_id), "updated", &match since {
        Some(d) => format!("{name} marked missing since {d}"),
        None => format!("{name} found: no longer missing"),
    })?;
    Ok(())
}
