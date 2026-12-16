//! Finds: plants and mushrooms found in the wild.
//!
//! Every find passes `safety::check_find` before it is written, and the
//! forage_find table's own CHECK constraints refuse a mushroom row without
//! the full identification checklist, so no code path can skip it. A find is
//! either harvested or a sighting ("seen here, not taken"). Dangerous plants,
//! deadly fungi and anything unidentified can only ever be sightings. A
//! carrot-family plant can be harvested only from the household's own
//! garden (planted, not wild); a wild one is a sighting. The app never confirms a find as safe.

use super::safety::{self, SafetyAck};
use crate::db::{self, new_id, now_iso, DbError};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FindInput {
    /// The catalog entry it was identified as; None = not identified.
    pub catalog_item_id: Option<String>,
    /// "plant" or "fungus". A catalog fungus is always "fungus", whatever is sent.
    pub kind: String,
    pub found_on: String,
    pub place: Option<String>,
    pub location_id: Option<String>,
    pub person_id: Option<String>,
    pub harvested: bool,
    pub amount: Option<String>,
    pub notes: Option<String>,
    pub safety: SafetyAck,
}

pub fn save_find(conn: &Connection, f: &FindInput) -> Result<String, InvError> {
    parse_date(&f.found_on)?;
    let gates = match &f.catalog_item_id {
        Some(id) => Some(safety::gates(conn, id)?.ok_or_else(|| InvError::Invalid("That catalog entry no longer exists.".into()))?),
        None => None,
    };
    let kind = if gates.as_ref().is_some_and(|g| g.fungus) { "fungus" } else { f.kind.as_str() };
    if kind != "plant" && kind != "fungus" {
        return Err(InvError::Invalid("Say whether it is a plant or a mushroom.".into()));
    }
    let problems = safety::check_find(gates.as_ref(), kind, f.harvested, &f.safety);
    if !problems.is_empty() {
        return Err(InvError::Invalid(problems.join(" ")));
    }
    let m = &f.safety.mushroom;
    let id = new_id();
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO forage_find (id, catalog_item_id, kind, found_on, place, location_id, person_id, harvested, amount, notes,
           look_alike_seen, spore_print_color, check_spore_print, check_base_cup, check_cross_section, check_habitat, garden_grown,
           created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?18,?17,?17)",
        params![
            id, f.catalog_item_id, kind, f.found_on, f.place.as_deref().map(str::trim).filter(|s| !s.is_empty()), f.location_id,
            f.person_id, f.harvested as i64, f.amount, f.notes, f.safety.look_alike_seen as i64,
            m.spore_print_color.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            m.spore_print as i64, m.base_cup as i64, m.cross_section as i64, m.habitat as i64, now,
            (f.harvested && f.safety.not_foraged && gates.as_ref().is_some_and(|g| g.carrot_family)) as i64
        ],
    )?;
    super::index(&tx, "forage_find", &id)?;
    let what = gates.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| format!("unidentified {kind}"));
    let how = match (f.harvested, f.safety.not_foraged) {
        (true, true) => "harvested from the garden",
        (true, false) => "harvested",
        _ => "sighting",
    };
    db::log_change(&tx, "forage_find", Some(&id), "created", &format!("Find logged: {what} ({how}), {}", f.found_on))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_find(conn: &Connection, id: &str) -> Result<(), InvError> {
    let n = conn.execute("UPDATE forage_find SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![id, now_iso()])?;
    if n == 0 {
        return Err(InvError::Invalid("That find no longer exists.".into()));
    }
    super::index(conn, "forage_find", id)?;
    db::log_change(conn, "forage_find", Some(id), "deleted", "Find removed")?;
    Ok(())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FindRow {
    pub id: String,
    pub catalog_item_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub found_on: String,
    pub place: Option<String>,
    pub person: Option<String>,
    pub harvested: bool,
    pub amount: Option<String>,
    pub notes: Option<String>,
    pub spore_print_color: Option<String>,
    pub garden_grown: bool,
    pub recorded_at: String,
}

const SELECT: &str = "SELECT f.id, f.catalog_item_id, COALESCE(c.name, 'Unidentified ' || CASE f.kind WHEN 'fungus' THEN 'mushroom' ELSE 'plant' END),
    f.kind, f.found_on, COALESCE(f.place, l.name), p.name, f.harvested, f.amount, f.notes, f.spore_print_color, f.garden_grown, f.created_at
  FROM forage_find f LEFT JOIN catalog_item c ON c.id = f.catalog_item_id LEFT JOIN person p ON p.id = f.person_id
  LEFT JOIN location l ON l.id = f.location_id WHERE f.deleted = 0";

fn row(r: &rusqlite::Row) -> rusqlite::Result<FindRow> {
    Ok(FindRow {
        id: r.get(0)?,
        catalog_item_id: r.get(1)?,
        name: r.get(2)?,
        kind: r.get(3)?,
        found_on: r.get(4)?,
        place: r.get(5)?,
        person: r.get(6)?,
        harvested: r.get(7)?,
        amount: r.get(8)?,
        notes: r.get(9)?,
        spore_print_color: r.get(10)?,
        garden_grown: r.get(11)?,
        recorded_at: r.get(12)?,
    })
}

pub fn finds(conn: &Connection) -> Result<Vec<FindRow>, DbError> {
    let mut stmt = conn.prepare(&format!("{SELECT} ORDER BY f.found_on DESC, f.created_at DESC"))?;
    let rows = stmt.query_map([], row)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn for_item(conn: &Connection, catalog_item_id: &str) -> Result<Vec<FindRow>, DbError> {
    let mut stmt = conn.prepare(&format!("{SELECT} AND f.catalog_item_id = ?1 ORDER BY f.found_on DESC"))?;
    let rows = stmt.query_map([catalog_item_id], row)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn find(conn: &Connection, id: &str) -> Result<Option<FindRow>, DbError> {
    Ok(conn.query_row(&format!("{SELECT} AND f.id = ?1"), [id], row).optional()?)
}
