//! Typed two-way links.
//!
//! A link is one row: `from --link_type--> to`. Reading it from either end
//! gives the wording for that side, so "Generator needs Gasoline" shows on
//! the gasoline as "Used by Generator". Because there is only one row, a link
//! added on one record always appears on the other, and removing it removes
//! it from both.

use crate::db::{self, DbError};
use rusqlite::{params, Connection};
use serde::Serialize;

/// Each link type, with its wording from the "from" side and the "to" side.
/// Symmetric types read the same from both sides.
pub const KINDS: &[(&str, &str, &str, bool)] = &[
    // (type,           from side says,     to side says,         symmetric)
    ("needs",          "Needs",            "Used by",            false),
    ("substitute_for", "Substitute for",   "Can be replaced by", false),
    ("works_with",     "Works with",       "Works with",         true),
    ("look_alike_of",  "Look-alike of",    "Look-alike of",      true),
    ("teaches",        "Teaches",          "Taught by",          false),
    ("source",         "Source of",        "Comes from",         false),
    ("stored_at",      "Stored at",        "Stores",             false),
    ("part_of",        "Part of",          "Has part",           false),
    ("led_to",         "Led to",           "Came from",          false),
];

/// Record types a link can join: (type, table, how to name a row of it).
pub const ENTITY_TABLES: &[(&str, &str, &str)] = &[
    ("catalog_item", "catalog_item", "name"),
    ("product", "product", "name"),
    ("location", "location", "name"),
    ("person", "person", "name"),
    ("stress_event", "stress_event", "title"),
    ("guide", "guide", "title"),
    ("forage_find", "forage_find", "'Find, ' || found_on"),
    ("photo", "photo", "COALESCE(caption, 'Photo')"),
    ("practice_log", "practice_log", "'Practice, ' || practiced_on"),
    ("skill", "skill", "name"),
    ("task", "task_template", "name"),
    ("goal", "goal", "title"),
];

fn table_of(entity_type: &str) -> Option<&'static str> {
    ENTITY_TABLES.iter().find(|(t, _, _)| *t == entity_type).map(|(_, tbl, _)| *tbl)
}

fn kind(link_type: &str) -> Option<&'static (&'static str, &'static str, &'static str, bool)> {
    KINDS.iter().find(|k| k.0 == link_type)
}

/// Whether a record exists and is not marked deleted.
pub fn exists(conn: &Connection, entity_type: &str, id: &str) -> Result<bool, DbError> {
    let Some(tbl) = table_of(entity_type) else { return Ok(false) };
    Ok(conn.query_row(&format!("SELECT count(*) FROM {tbl} WHERE id = ?1 AND deleted = 0"), [id], |r| r.get::<_, i64>(0))? > 0)
}

fn name_of(conn: &Connection, entity_type: &str, id: &str) -> Result<String, DbError> {
    let Some(&(_, tbl, col)) = ENTITY_TABLES.iter().find(|(t, _, _)| *t == entity_type) else { return Ok(String::new()) };
    Ok(conn.query_row(&format!("SELECT {col} FROM {tbl} WHERE id = ?1"), [id], |r| r.get(0)).unwrap_or_default())
}

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("Unknown link type \"{0}\".")]
    UnknownType(String),
    #[error("That record no longer exists.")]
    Missing,
    #[error("A record can't be linked to itself.")]
    SelfLink,
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for LinkError {
    fn from(e: rusqlite::Error) -> Self {
        LinkError::Db(e.into())
    }
}

/// Add a link. Adding one that already exists (in either direction, for a
/// symmetric type) does nothing and returns the existing link's id.
pub fn add(
    conn: &Connection,
    from: (&str, &str),
    link_type: &str,
    to: (&str, &str),
    notes: Option<&str>,
) -> Result<String, LinkError> {
    let k = kind(link_type).ok_or_else(|| LinkError::UnknownType(link_type.into()))?;
    if from == to {
        return Err(LinkError::SelfLink);
    }
    if !exists(conn, from.0, from.1)? || !exists(conn, to.0, to.1)? {
        return Err(LinkError::Missing);
    }
    // Symmetric links are stored once, in a fixed order.
    let (from, to) = if k.3 && (to.0, to.1) < (from.0, from.1) { (to, from) } else { (from, to) };
    let existing: Option<(String, i64)> = conn
        .query_row(
            "SELECT id, deleted FROM link WHERE from_type=?1 AND from_id=?2 AND link_type=?3 AND to_type=?4 AND to_id=?5",
            params![from.0, from.1, link_type, to.0, to.1],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    let now = db::now_iso();
    let id = match existing {
        Some((id, 0)) => return Ok(id),
        Some((id, _)) => {
            conn.execute("UPDATE link SET deleted = 0, notes = ?2, modified_at = ?3 WHERE id = ?1", params![id, notes, now])?;
            id
        }
        None => {
            let id = db::new_id();
            conn.execute(
                "INSERT INTO link (id, from_type, from_id, link_type, to_type, to_id, notes, created_at, modified_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![id, from.0, from.1, link_type, to.0, to.1, notes, now],
            )?;
            id
        }
    };
    let summary = format!("{} {} {}", name_of(conn, from.0, from.1)?, k.1.to_lowercase(), name_of(conn, to.0, to.1)?);
    db::log_change(conn, "link", Some(&id), "created", &summary)?;
    Ok(id)
}

/// Remove a link (marked deleted, so the removal can sync).
pub fn remove(conn: &Connection, link_id: &str) -> Result<(), LinkError> {
    let n = conn.execute("UPDATE link SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![link_id, db::now_iso()])?;
    if n == 0 {
        return Err(LinkError::Missing);
    }
    db::log_change(conn, "link", Some(link_id), "deleted", "Link removed")?;
    Ok(())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    pub id: String,
    pub link_type: String,
    /// Wording from this record's side: "Needs", "Used by", ...
    pub label: String,
    pub other_type: String,
    pub other_id: String,
    pub other_name: String,
    pub origin: String,
}

/// All links touching a record, worded from its side.
pub fn for_entity(conn: &Connection, entity_type: &str, id: &str) -> Result<Vec<LinkView>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, link_type, from_type, from_id, to_type, to_id, origin FROM link
         WHERE deleted = 0 AND ((from_type = ?1 AND from_id = ?2) OR (to_type = ?1 AND to_id = ?2))
         ORDER BY link_type, created_at",
    )?;
    let rows: Vec<(String, String, String, String, String, String, String)> = stmt
        .query_map(params![entity_type, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (lid, lt, ft, fid, tt, tid, origin) in rows {
        let k = kind(&lt).copied().unwrap_or(("?", "?", "?", false));
        let i_am_from = ft == entity_type && fid == id;
        let (label, ot, oid) = if i_am_from { (k.1, tt, tid) } else { (k.2, ft, fid) };
        let other_name = name_of(conn, &ot, &oid)?;
        out.push(LinkView { id: lid, link_type: lt, label: label.into(), other_type: ot, other_id: oid, other_name, origin });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    fn fresh() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        (dir, conn)
    }

    fn product(conn: &Connection, name: &str) -> String {
        let id = db::new_id();
        conn.execute(
            "INSERT INTO product (id, name, category_id, created_at, modified_at)
             VALUES (?1, ?2, 'ca000000-0000-4000-8000-000000000003', 'x', 'x')",
            params![id, name],
        )
        .unwrap();
        id
    }

    #[test]
    fn a_link_added_on_one_record_appears_on_the_other() {
        let (_d, c) = fresh();
        let gen = product(&c, "Generator");
        let gas = product(&c, "Gasoline");
        add(&c, ("product", &gen), "needs", ("product", &gas), None).unwrap();

        let on_gen = for_entity(&c, "product", &gen).unwrap();
        let on_gas = for_entity(&c, "product", &gas).unwrap();
        assert_eq!(on_gen.len(), 1);
        assert_eq!((on_gen[0].label.as_str(), on_gen[0].other_name.as_str()), ("Needs", "Gasoline"));
        assert_eq!((on_gas[0].label.as_str(), on_gas[0].other_name.as_str()), ("Used by", "Generator"));

        // Removing it from one side removes it from both.
        remove(&c, &on_gas[0].id).unwrap();
        assert!(for_entity(&c, "product", &gen).unwrap().is_empty());
    }

    #[test]
    fn symmetric_links_are_stored_once() {
        let (_d, c) = fresh();
        let a = product(&c, "Hammer");
        let b = product(&c, "Nails");
        let id1 = add(&c, ("product", &a), "works_with", ("product", &b), None).unwrap();
        let id2 = add(&c, ("product", &b), "works_with", ("product", &a), None).unwrap();
        assert_eq!(id1, id2);
        assert_eq!(for_entity(&c, "product", &b).unwrap()[0].label, "Works with");
    }

    #[test]
    fn bad_links_are_refused() {
        let (_d, c) = fresh();
        let a = product(&c, "Hammer");
        assert!(matches!(add(&c, ("product", &a), "needs", ("product", &a), None), Err(LinkError::SelfLink)));
        assert!(matches!(add(&c, ("product", &a), "needs", ("product", "nope"), None), Err(LinkError::Missing)));
        assert!(matches!(add(&c, ("product", &a), "likes", ("product", &a), None), Err(LinkError::UnknownType(_))));
    }

    #[test]
    fn every_kind_is_allowed_by_the_schema() {
        let (_d, c) = fresh();
        let a = product(&c, "A");
        let b = product(&c, "B");
        for k in KINDS {
            add(&c, ("product", &a), k.0, ("product", &b), None).unwrap();
        }
    }
}
