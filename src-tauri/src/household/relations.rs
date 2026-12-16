//! How household members are related: "Jacob is husband to Kaia, father to
//! Felix and Clara." Each pair has one relationship, stored once in each
//! direction so it reads naturally from either person. Entering one side
//! writes the other, worded by that person's sex.

use super::{bad, HouseholdError};
use crate::db::{self, new_id, now_iso};
use rusqlite::{params, Connection};
use serde::Serialize;

/// The household circle (migration 0002). Everyone else is an outside contact.
pub const HOUSEHOLD: &str = "c0000000-0000-4000-8000-000000000001";

/// The roles a person can be chosen as, in the order the form lists them.
pub const ROLES: &[(&str, &str)] = &[
    ("husband", "Husband"),
    ("wife", "Wife"),
    ("father", "Father"),
    ("mother", "Mother"),
    ("son", "Son"),
    ("daughter", "Daughter"),
    ("grandparent", "Grandparent"),
    ("grandchild", "Grandchild"),
    ("sibling", "Sibling"),
    ("sibling_in_law", "Sibling-in-law"),
    ("other_relative", "Other relative"),
    ("household_member", "Household member"),
    // Written only as the reverse of another choice:
    ("spouse", "Spouse"),
    ("parent", "Parent"),
    ("child", "Child"),
    ("hosts", "Host"),
];

pub const MEMBER_KINDS: &[(&str, &str)] =
    &[("renter", "renter"), ("boarder", "boarder"), ("caregiver", "caregiver"), ("prolonged_visitor", "prolonged visitor"), ("other", "other")];

pub fn label(role: &str) -> &'static str {
    ROLES.iter().find(|(k, _)| *k == role).map(|(_, l)| *l).unwrap_or_else(|| crate::people::role_label(role))
}

/// The reverse role, worded by the sex of the person it describes.
pub fn inverse(role: &str, sex: Option<&str>) -> &'static str {
    let by_sex = |m: &'static str, f: &'static str, n: &'static str| match sex {
        Some("male") => m,
        Some("female") => f,
        _ => n,
    };
    match role {
        "husband" | "wife" | "spouse" => by_sex("husband", "wife", "spouse"),
        "father" | "mother" | "parent" => by_sex("son", "daughter", "child"),
        "son" | "daughter" | "child" => by_sex("father", "mother", "parent"),
        "grandparent" => "grandchild",
        "grandchild" => "grandparent",
        "household_member" => "hosts",
        "hosts" => "household_member",
        other => ROLES.iter().find(|(k, _)| *k == other).map(|(k, _)| *k).unwrap_or("other_relative"),
    }
}

fn is_parent_child(role: &str) -> bool {
    ["father", "mother", "parent", "son", "daughter", "child"].contains(&role)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub person_id: String,
    pub other_id: String,
    pub other: String,
    /// What `person_id` is to `other_id`.
    pub role: String,
    pub label: String,
    pub member_kind: Option<String>,
    pub adopted: bool,
}

fn sex_of(conn: &Connection, id: &str) -> Result<Option<String>, HouseholdError> {
    use rusqlite::OptionalExtension;
    conn.query_row("SELECT sex FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get::<_, Option<String>>(0))
        .optional()?
        .ok_or_else(|| bad("That person is no longer in the household."))
}

/// Set (or with `role` None, clear) what `person` is to `other`. The reverse is written too.
pub fn set(conn: &Connection, person: &str, other: &str, role: Option<&str>, member_kind: Option<&str>, adopted: bool) -> Result<(), HouseholdError> {
    if person == other {
        return Err(bad("A person can't be related to themselves."));
    }
    sex_of(conn, person)?;
    sex_of(conn, other)?;
    for id in [person, other] {
        let circle: String = conn.query_row("SELECT circle_id FROM person WHERE id = ?1", [id], |r| r.get(0))?;
        if circle != HOUSEHOLD {
            return Err(bad("That person is outside the household; set the relationship on the Relationships screen."));
        }
    }
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    use rusqlite::OptionalExtension;
    let old: Option<String> = tx
        .query_row("SELECT role FROM person_relation WHERE deleted = 0 AND person_id = ?1 AND other_id = ?2", params![person, other], |r| r.get(0))
        .optional()?;
    clear_pair(&tx, person, other, &now)?;
    // A household member (renter, boarder, caregiver...) belongs to the whole
    // family: everyone joined to the host by marriage or blood. Clearing it
    // from one family member clears it from all.
    let member_side = |r: &str| match r {
        "household_member" => Some((person, other)),
        "hosts" => Some((other, person)),
        _ => None,
    };
    if role.is_none() {
        if let Some((m, h)) = old.as_deref().and_then(member_side) {
            for f in family(&tx, h)? {
                clear_pair(&tx, m, &f, &now)?;
            }
        }
    }
    if let Some(role) = role {
        if !ROLES.iter().any(|(k, _)| *k == role) {
            return Err(bad("Choose a relationship from the list."));
        }
        let kind = if role == "household_member" || role == "hosts" {
            Some(member_kind.filter(|k| MEMBER_KINDS.iter().any(|(x, _)| x == k)).unwrap_or("other"))
        } else {
            None
        };
        let adopted = adopted && is_parent_child(role);
        // The reverse describes `other`, so it is worded by other's sex.
        let other_sex = sex_of(&tx, other)?;
        let forward = role;
        let back = inverse(forward, other_sex.as_deref());
        insert_pair(&tx, person, other, forward, back, kind, adopted, &now)?;
        if let Some((m, h)) = member_side(role) {
            for f in family(&tx, h)?.into_iter().filter(|f| f != m && f != h) {
                clear_pair(&tx, m, &f, &now)?;
                let f_sex = sex_of(&tx, &f)?;
                insert_pair(&tx, m, &f, "household_member", inverse("household_member", f_sex.as_deref()), kind, false, &now)?;
            }
        } else {
            // A new family tie: everyone the family hosts now relates to this person too.
            sync_members(&tx, person, &now)?;
        }
    }
    db::log_change(&tx, "person_relation", Some(person), if role.is_some() { "set" } else { "cleared" }, "Household relationship")?;
    tx.commit()?;
    Ok(())
}

/// Family roles: ties of marriage or blood.
pub(crate) const FAMILY: &[&str] = &[
    "husband", "wife", "spouse", "father", "mother", "parent", "son", "daughter", "child", "grandparent", "grandchild", "sibling", "sibling_in_law",
    "other_relative",
];

/// Everyone joined to `person` by family ties, `person` included.
fn family(conn: &Connection, person: &str) -> Result<Vec<String>, HouseholdError> {
    let mut seen = vec![person.to_string()];
    let mut i = 0;
    while i < seen.len() {
        let next: Vec<String> = conn
            .prepare(&format!(
                "SELECT r.other_id FROM person_relation r JOIN person o ON o.id = r.other_id
                 WHERE r.deleted = 0 AND o.deleted = 0 AND o.circle_id = '{HOUSEHOLD}' AND r.person_id = ?1 AND r.role IN ({})",
                FAMILY.iter().map(|r| format!("'{r}'")).collect::<Vec<_>>().join(",")
            ))?
            .query_map([&seen[i]], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for n in next {
            if !seen.contains(&n) {
                seen.push(n);
            }
        }
        i += 1;
    }
    Ok(seen)
}

pub(crate) fn clear_pair(conn: &Connection, a: &str, b: &str, now: &str) -> Result<(), HouseholdError> {
    conn.execute(
        "UPDATE person_relation SET deleted = 1, modified_at = ?3
         WHERE deleted = 0 AND ((person_id = ?1 AND other_id = ?2) OR (person_id = ?2 AND other_id = ?1))",
        params![a, b, now],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_pair(conn: &Connection, a: &str, b: &str, forward: &str, back: &str, kind: Option<&str>, adopted: bool, now: &str) -> Result<(), HouseholdError> {
    for (x, y, r) in [(a, b, forward), (b, a, back)] {
        conn.execute(
            "INSERT INTO person_relation (id, person_id, other_id, role, member_kind, adopted, created_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![new_id(), x, y, r, kind, adopted, now],
        )?;
    }
    Ok(())
}

/// Make every household member of the family containing `person` a household member to all of it.
fn sync_members(conn: &Connection, person: &str, now: &str) -> Result<(), HouseholdError> {
    let fam = family(conn, person)?;
    let mut members: Vec<(String, Option<String>)> = vec![];
    for f in &fam {
        let rows: Vec<(String, Option<String>)> = conn
            .prepare("SELECT person_id, member_kind FROM person_relation WHERE deleted = 0 AND role = 'household_member' AND other_id = ?1")?
            .query_map([f], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for m in rows {
            if !members.iter().any(|x| x.0 == m.0) && !fam.contains(&m.0) {
                members.push(m);
            }
        }
    }
    for (m, kind) in members {
        for f in &fam {
            let has: i64 = conn.query_row(
                "SELECT count(*) FROM person_relation WHERE deleted = 0 AND person_id = ?1 AND other_id = ?2",
                params![m, f],
                |r| r.get(0),
            )?;
            if has == 0 {
                let f_sex = sex_of(conn, f)?;
                insert_pair(conn, &m, f, "household_member", inverse("household_member", f_sex.as_deref()), kind.as_deref(), false, now)?;
            }
        }
    }
    Ok(())
}

/// Every relationship among current household members (outside contacts are listed by `people`).
pub fn list(conn: &Connection) -> Result<Vec<Relation>, HouseholdError> {
    let mut stmt = conn.prepare(
        "SELECT r.person_id, r.other_id, o.name, r.role, r.member_kind, r.adopted
         FROM person_relation r JOIN person p ON p.id = r.person_id JOIN person o ON o.id = r.other_id
         WHERE r.deleted = 0 AND p.deleted = 0 AND o.deleted = 0 AND p.circle_id = ?1 AND o.circle_id = ?1
         ORDER BY o.birth_date IS NULL, o.birth_date, o.name",
    )?;
    let rows = stmt.query_map([HOUSEHOLD], |r| {
        let role: String = r.get(3)?;
        Ok(Relation {
            person_id: r.get(0)?,
            other_id: r.get(1)?,
            other: r.get(2)?,
            label: label(&role).to_string(),
            role,
            member_kind: r.get(4)?,
            adopted: r.get::<_, i64>(5)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::household::{save, PersonInput};

    #[test]
    fn one_entry_writes_both_sides_worded_by_sex() {
        let dir = tempfile::tempdir().unwrap();
        let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let p = |name: &str, sex: Option<&str>| {
            save(&c, None, &PersonInput { name: name.into(), sex: sex.map(Into::into), ..Default::default() }, "2026-11-18").unwrap()
        };
        let jacob = p("Jacob", Some("male"));
        let kaia = p("Kaia", Some("female"));
        let felix = p("Felix", Some("male"));
        let clara = p("Clara", Some("female"));
        let baby = p("Baby", None);

        set(&c, &jacob, &kaia, Some("husband"), None, false).unwrap();
        set(&c, &jacob, &felix, Some("father"), None, false).unwrap();
        set(&c, &clara, &jacob, Some("daughter"), None, true).unwrap();
        set(&c, &kaia, &baby, Some("mother"), None, false).unwrap();

        let all = list(&c).unwrap();
        let of = |a: &str, b: &str| all.iter().find(|r| r.person_id == a && r.other_id == b).map(|r| (r.label.clone(), r.adopted));
        assert_eq!(of(&kaia, &jacob), Some(("Wife".into(), false)));
        assert_eq!(of(&felix, &jacob), Some(("Son".into(), false)));
        assert_eq!(of(&jacob, &clara), Some(("Father".into(), true)), "the adopted note shows from both sides");
        assert_eq!(of(&baby, &kaia), Some(("Child".into(), false)), "sex not set: child");

        // Changing one side replaces both; clearing removes both.
        set(&c, &felix, &clara, Some("sibling"), None, false).unwrap();
        assert_eq!(of_list(&c, &clara, &felix), Some("Sibling".into()));
        set(&c, &felix, &clara, None, None, false).unwrap();
        assert_eq!(of_list(&c, &clara, &felix), None);

        // A renter reverses to "Host", and keeps its kind.
        let sam = p("Sam", Some("male"));
        set(&c, &sam, &jacob, Some("household_member"), Some("renter"), false).unwrap();
        let all = list(&c).unwrap();
        let back = all.iter().find(|r| r.person_id == jacob && r.other_id == sam).unwrap();
        assert_eq!((back.label.as_str(), back.member_kind.as_deref()), ("Host", Some("renter")));

        // Sam rents from Jacob, so he is a household member to the whole family.
        let all = list(&c).unwrap();
        for f in [&kaia, &felix, &clara, &baby] {
            let r = all.iter().find(|r| r.person_id == sam && &r.other_id == f).expect("renter to every family member");
            assert_eq!(r.member_kind.as_deref(), Some("renter"));
        }
        // A new family member joins: Sam is a household member to them too.
        let newborn = p("Newborn", None);
        set(&c, &kaia, &newborn, Some("mother"), None, false).unwrap();
        assert!(list(&c).unwrap().iter().any(|r| r.person_id == sam && r.other_id == newborn));
        // Clearing it from one family member clears it from all.
        set(&c, &sam, &kaia, None, None, false).unwrap();
        assert!(!list(&c).unwrap().iter().any(|r| r.person_id == sam || r.other_id == sam));

        assert!(set(&c, &jacob, &jacob, Some("sibling"), None, false).is_err());
    }

    fn of_list(c: &Connection, a: &str, b: &str) -> Option<String> {
        list(c).unwrap().into_iter().find(|r| r.person_id == a && r.other_id == b).map(|r| r.label)
    }
}
