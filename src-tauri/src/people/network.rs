//! Who is connected to whom, beyond the household (Phase 8 network inputs).
//!
//! ```text
//! contact_group ─< contact_group_member >─ person   the light way: "St. Mary's parish", "the school"
//! person ─< person_knows >─ person                   the detailed way: two people who know each other
//! ```
//!
//! The Network assessment reads both: a group counts as everyone in it
//! knowing one another, so clusters and the bridges between them show
//! without entering every pair by hand.

use crate::db::{self, new_id, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

fn person_exists(conn: &Connection, id: &str) -> Result<bool, InvError> {
    Ok(conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get::<_, i64>(0))? > 0)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    /// Everyone in it, household members included.
    pub members: Vec<Known>,
}

/// Every group, by name, with its members.
pub fn groups(conn: &Connection) -> Result<Vec<Group>, InvError> {
    let rows: Vec<(String, String, Option<String>)> = conn
        .prepare("SELECT id, name, notes FROM contact_group WHERE deleted = 0 ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, name, notes) in rows {
        let members = conn
            .prepare(
                "SELECT p.id, p.name FROM contact_group_member m JOIN person p ON p.id = m.person_id
                 WHERE m.group_id = ?1 AND m.deleted = 0 AND p.deleted = 0 ORDER BY p.name",
            )?
            .query_map([&id], |r| Ok(Known { id: r.get(0)?, name: r.get(1)? }))?
            .collect::<Result<_, _>>()?;
        out.push(Group { id, name, notes, members });
    }
    Ok(out)
}

/// Create (id None) or rename a group. Names are unique, ignoring case.
pub fn save_group(conn: &Connection, id: Option<&str>, name: &str, notes: Option<&str>) -> Result<String, InvError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(bad("A group needs a name."));
    }
    let clash: Option<String> = conn
        .query_row("SELECT id FROM contact_group WHERE name = ?1 COLLATE NOCASE AND deleted = 0", [name], |r| r.get(0))
        .optional()?;
    if clash.as_deref().is_some_and(|c| Some(c) != id) {
        return Err(bad(&format!("There is already a group called \"{name}\".")));
    }
    let notes = notes.map(str::trim).filter(|n| !n.is_empty());
    let now = now_iso();
    let id = match id {
        Some(id) => {
            let n = conn.execute("UPDATE contact_group SET name = ?2, notes = ?3, modified_at = ?4 WHERE id = ?1 AND deleted = 0", params![id, name, notes, now])?;
            if n == 0 {
                return Err(bad("That group no longer exists."));
            }
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute("INSERT INTO contact_group (id, name, notes, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?4)", params![id, name, notes, now])?;
            id
        }
    };
    db::log_change(conn, "contact_group", Some(&id), "saved", &format!("Group: {name}"))?;
    Ok(id)
}

pub fn delete_group(conn: &Connection, id: &str) -> Result<(), InvError> {
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE contact_group SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    tx.execute("UPDATE contact_group_member SET deleted = 1, modified_at = ?2 WHERE group_id = ?1", params![id, now])?;
    db::log_change(&tx, "contact_group", Some(id), "deleted", "Group removed")?;
    tx.commit()?;
    Ok(())
}

/// Put someone in a group (on) or take them out.
pub fn set_member(conn: &Connection, group_id: &str, person_id: &str, on: bool) -> Result<(), InvError> {
    let ok: i64 = conn.query_row("SELECT count(*) FROM contact_group WHERE id = ?1 AND deleted = 0", [group_id], |r| r.get(0))?;
    if ok == 0 {
        return Err(bad("That group no longer exists."));
    }
    if !person_exists(conn, person_id)? {
        return Err(bad("That person is no longer listed."));
    }
    let now = now_iso();
    conn.execute(
        "INSERT INTO contact_group_member (id, group_id, person_id, created_at, modified_at, deleted) VALUES (?1, ?2, ?3, ?4, ?4, ?5)
         ON CONFLICT(group_id, person_id) DO UPDATE SET deleted = excluded.deleted, modified_at = excluded.modified_at",
        params![new_id(), group_id, person_id, now, !on as i64],
    )?;
    Ok(())
}

pub fn groups_of(conn: &Connection, person_id: &str) -> Result<Vec<GroupRef>, InvError> {
    Ok(conn
        .prepare(
            "SELECT g.id, g.name FROM contact_group_member m JOIN contact_group g ON g.id = m.group_id
             WHERE m.person_id = ?1 AND m.deleted = 0 AND g.deleted = 0 ORDER BY g.name",
        )?
        .query_map([person_id], |r| Ok(GroupRef { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

fn pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b { (a, b) } else { (b, a) }
}

/// Record that two people know each other (on), or remove the link.
pub fn set_knows(conn: &Connection, a: &str, b: &str, on: bool) -> Result<(), InvError> {
    if a == b {
        return Err(bad("Choose two different people."));
    }
    if !person_exists(conn, a)? || !person_exists(conn, b)? {
        return Err(bad("That person is no longer listed."));
    }
    let (a, b) = pair(a, b);
    let now = now_iso();
    conn.execute(
        "INSERT INTO person_knows (id, a_id, b_id, created_at, modified_at, deleted) VALUES (?1, ?2, ?3, ?4, ?4, ?5)
         ON CONFLICT(a_id, b_id) DO UPDATE SET deleted = excluded.deleted, modified_at = excluded.modified_at",
        params![new_id(), a, b, now, !on as i64],
    )?;
    Ok(())
}

/// The people someone is recorded as knowing (not counting shared groups).
pub fn knows_of(conn: &Connection, person_id: &str) -> Result<Vec<Known>, InvError> {
    Ok(conn
        .prepare(
            "SELECT p.id, p.name FROM person_knows k
             JOIN person p ON p.id = CASE WHEN k.a_id = ?1 THEN k.b_id ELSE k.a_id END
             WHERE (k.a_id = ?1 OR k.b_id = ?1) AND k.deleted = 0 AND p.deleted = 0 ORDER BY p.name",
        )?
        .query_map([person_id], |r| Ok(Known { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

/// Every recorded link between two people: knows-links, plus every pair
/// who share a group. Each pair once, smaller id first.
pub fn all_links(conn: &Connection) -> Result<Vec<(String, String)>, InvError> {
    let mut out: std::collections::BTreeSet<(String, String)> = conn
        .prepare(
            "SELECT k.a_id, k.b_id FROM person_knows k JOIN person a ON a.id = k.a_id JOIN person b ON b.id = k.b_id
             WHERE k.deleted = 0 AND a.deleted = 0 AND b.deleted = 0",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for g in groups(conn)? {
        for (i, x) in g.members.iter().enumerate() {
            for y in &g.members[i + 1..] {
                let (a, b) = pair(&x.id, &y.id);
                out.insert((a.to_string(), b.to_string()));
            }
        }
    }
    Ok(out.into_iter().collect())
}

// ------------------------------------------------ a lighter "also knows" (batch A)

#[derive(Debug, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickContact {
    pub name: String,
    pub trade: Option<String>,
    /// Skills they are known for; recorded at "Practiced" until the household knows more.
    pub skills: Vec<String>,
    /// The contact (or household member) who knows them.
    pub met_through: Option<String>,
    /// "person" or "organization".
    pub contact_kind: Option<String>,
}

/// Someone the household hasn't met: a name, a trade and skills are enough.
/// They go in the outer tier (Parish, town and civic) until the household
/// meets them and updates the relation, linked to whoever knows them.
pub fn quick_contact(conn: &Connection, q: &QuickContact) -> Result<String, InvError> {
    if q.name.trim().is_empty() {
        return Err(bad("Each person needs a name."));
    }
    if let Some(m) = &q.met_through {
        if !person_exists(conn, m)? {
            return Err(bad("That person is no longer listed."));
        }
    }
    let tx = db::Atomic::begin(conn)?;
    let id = crate::people::save(
        conn,
        None,
        &crate::people::ContactInput {
            name: q.name.trim().into(),
            circle_id: "c0000000-0000-4000-8000-000000000004".into(),
            trade: q.trade.clone(),
            contact_kind: q.contact_kind.clone(),
            ..Default::default()
        },
    )?;
    conn.execute("UPDATE person SET met_through = ?2 WHERE id = ?1", params![id, q.met_through])?;
    for s in q.skills.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        crate::planning::save_person_skill(
            conn,
            &crate::planning::PersonSkillInput { person_id: id.clone(), skill: s.into(), level: 2, need: None, maslow_tier: None, last_practiced: None, notes: Some("Recorded from what others say; update the level once you know.".into()) },
        )?;
    }
    if let Some(m) = &q.met_through {
        set_knows(conn, &id, m, true)?;
    }
    tx.commit()?;
    Ok(id)
}

#[cfg(test)]
mod quick_tests {
    use super::*;
    use crate::crypto::DbKey;

    #[test]
    fn a_lighter_entry_lands_in_the_outer_tier_linked_to_who_knows_them() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let craig = crate::people::save(&c, None, &crate::people::ContactInput { name: "Craig".into(), circle_id: "c0000000-0000-4000-8000-000000000002".into(), ..Default::default() }).unwrap();
        assert!(quick_contact(&c, &QuickContact { name: " ".into(), ..Default::default() }).is_err());
        let bob = quick_contact(&c, &QuickContact { name: "Bob".into(), trade: Some("Welder".into()), skills: vec!["Welding".into(), " ".into()], met_through: Some(craig.clone()), contact_kind: None }).unwrap();
        let circle: String = c.query_row("SELECT circle_id FROM person WHERE id = ?1", [&bob], |r| r.get(0)).unwrap();
        assert_eq!(circle, "c0000000-0000-4000-8000-000000000004");
        assert_eq!(knows_of(&c, &craig).unwrap()[0].name, "Bob");
        let n: i64 = c.query_row("SELECT count(*) FROM person_skill WHERE person_id = ?1 AND level = 2", [&bob], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }
}
