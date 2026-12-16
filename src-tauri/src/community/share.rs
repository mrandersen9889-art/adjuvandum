//! What one household tells another (spec: "What is shared").
//!
//! Nothing goes out until the deciders turn a category on for that household. Then:
//!
//! | category       | Community (paired)                      | Cooperation (close friends)  |
//! |----------------|-----------------------------------------|------------------------------|
//! | coverage       | days per FEMA lifeline                  | same                         |
//! | offers / needs | category-level lists only               | same                         |
//! | skills         | counts by skill, no names               | with names                   |
//! | employability  | named: careers, roles, what they teach  | same                         |
//! | town           | never                                   | town only, never the street  |
//! | contacts       | only those ticked one by one            | same                         |
//! | ledger         | entries between the two households      | same                         |
//! | requests       | the needs and offers posted to them, and answers (chosen per request) | same |
//!
//! Exact items, quantities and storage locations are never shared.

use super::{bad, CResult};
use crate::household::relations::HOUSEHOLD;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const CATEGORIES: &[(&str, &str)] = &[
    ("coverage", "Days of coverage per lifeline"),
    ("offers", "What we have extra (by category)"),
    ("needs", "What we lack (by lifeline)"),
    ("skills", "Skills (with names only in the fellowship)"),
    ("employability", "Each person's work, roles and what they can teach"),
    ("town", "Our town (fellowship only)"),
    ("contacts", "Outside contacts, ticked one by one"),
    ("ledger", "The aid ledger between us"),
];

pub fn valid_category(c: &str) -> bool {
    CATEGORIES.iter().any(|(k, _)| *k == c)
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub lifeline: String,
    pub days: Option<f64>,
    /// "ok", "low", "out" or "unmeasured".
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SkillShare {
    pub skill: String,
    pub level: i64,
    pub count: usize,
    /// Named only in a cooperation.
    #[serde(default)]
    pub people: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Worker {
    pub person: String,
    /// Short tag from the person's random ID, to tell apart people of the same name.
    pub tag: String,
    pub careers: Vec<String>,
    pub roles: Vec<String>,
    pub teaches: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ContactShare {
    pub name: String,
    pub phone: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AidShare {
    pub id: String,
    /// From the side of the household that wrote it.
    pub direction: String,
    pub kind: String,
    pub what: String,
    pub for_whom: Option<String>,
    pub on_date: String,
    pub return_due: Option<String>,
    pub returned_on: Option<String>,
    pub author: String,
    pub deleted: bool,
    pub modified_at: String,
    #[serde(default)]
    pub quantity: Option<f64>,
}

/// One household's share, as sent and as stored on receipt.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub v: u32,
    pub household: String,
    #[serde(default)]
    pub group: Option<String>,
    pub made: String,
    /// The level the sender holds the receiver at.
    pub level: String,
    #[serde(default)]
    pub coverage: Option<Vec<Coverage>>,
    #[serde(default)]
    pub offers: Option<Vec<String>>,
    #[serde(default)]
    pub needs: Option<Vec<String>>,
    #[serde(default)]
    pub skills: Option<Vec<SkillShare>>,
    #[serde(default)]
    pub employability: Option<Vec<Worker>>,
    #[serde(default)]
    pub town: Option<String>,
    #[serde(default)]
    pub contacts: Option<Vec<ContactShare>>,
    #[serde(default)]
    pub ledger: Option<Vec<AidShare>>,
    /// "It arrived" marks on entries the receiver wrote.
    #[serde(default)]
    pub acks: Option<Vec<super::ledger::Ack>>,
    /// How many people the coverage feeds (no names), sent with coverage: for the village simulation.
    #[serde(default)]
    pub people: Option<u32>,
    /// Needs and offers posted to this household, and ones passed along for a group (stage 2).
    #[serde(default)]
    pub requests: Option<Vec<super::requests::Notice>>,
    /// "We can help" answers.
    #[serde(default)]
    pub answers: Option<Vec<super::requests::Answer>>,
}

/// "K7Q3": four characters from the person's random ID. Shown beside a name when two
/// people in the community share it (intake B5).
pub fn person_tag(person_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(format!("adjuvandum/v1/person/{person_id}").as_bytes());
    data_encoding::BASE32_NOPAD.encode(&d[..3])[..4].to_string()
}

/// People who opted out of sharing their work and roles (setting `community_employability_optout`).
pub fn optouts(conn: &Connection) -> CResult<BTreeSet<String>> {
    use rusqlite::OptionalExtension;
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'community_employability_optout'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn set_optout(conn: &Connection, person_id: &str, out: bool) -> CResult<()> {
    let mut set = optouts(conn)?;
    if out {
        set.insert(person_id.to_string());
    } else {
        set.remove(person_id);
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('community_employability_optout', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        rusqlite::params![serde_json::to_string(&set).unwrap(), crate::db::now_iso()],
    )?;
    Ok(())
}

fn members(conn: &Connection) -> CResult<Vec<(String, String)>> {
    let mut st = conn.prepare("SELECT id, name FROM person WHERE deleted = 0 AND circle_id = ?1 AND missing_since IS NULL ORDER BY birth_date IS NULL, birth_date, name")?;
    let v = st.query_map([HOUSEHOLD], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Days per lifeline, from Readiness.
pub fn coverage(conn: &Connection, today: &str) -> CResult<Vec<Coverage>> {
    let r = crate::readiness::compute(conn, today)?;
    Ok(r.lifelines.iter().map(|l| Coverage { lifeline: l.name.clone(), days: l.days.map(|d| (d * 10.0).round() / 10.0), status: l.status.clone() }).collect())
}

/// What the household has extra, by category: the giving surplus and giving reserve.
pub fn offers(conn: &Connection, today: &str) -> CResult<Vec<String>> {
    let g = crate::rhythm::giving::giving(conn, today)?;
    let mut set: BTreeSet<String> = g.surplus.iter().chain(g.reserve.iter()).filter(|x| x.givable > 1e-9).map(|x| x.category.clone()).collect();
    for n in &g.near_expiry {
        if let Ok(c) = conn.query_row(
            "SELECT c.name FROM product p JOIN category c ON c.id = p.category_id WHERE p.id = ?1",
            [&n.product_id],
            |r| r.get::<_, String>(0),
        ) {
            set.insert(c);
        }
    }
    if !g.teachers.is_empty() {
        set.insert("Teaching a skill".into());
    }
    Ok(set.into_iter().collect())
}

/// What it lacks: lifelines under the target rung or out.
pub fn needs(conn: &Connection, today: &str) -> CResult<Vec<String>> {
    let r = crate::readiness::compute(conn, today)?;
    Ok(r.lifelines.iter().filter(|l| l.status == "low" || l.status == "out").map(|l| l.name.clone()).collect())
}

pub fn skills(conn: &Connection, named: bool) -> CResult<Vec<SkillShare>> {
    let mut st = conn.prepare(
        "SELECT s.name, ps.level, p.name FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 AND p.circle_id = ?1 AND p.missing_since IS NULL AND ps.level >= 2
         ORDER BY s.name, ps.level DESC, p.name",
    )?;
    let rows = st.query_map([HOUSEHOLD], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?;
    let mut by: BTreeMap<String, SkillShare> = BTreeMap::new();
    for row in rows {
        let (skill, level, person) = row?;
        let e = by.entry(skill.clone()).or_insert(SkillShare { skill, level, count: 0, people: vec![] });
        e.count += 1;
        e.level = e.level.max(level);
        if named {
            e.people.push(person);
        }
    }
    Ok(by.into_values().collect())
}

/// Each person's careers, the roles they have taken up, and what they can teach (intake B5),
/// unless they opted out. Children under 14 are left out.
pub fn employability(conn: &Connection, today: &str) -> CResult<Vec<Worker>> {
    let out = optouts(conn)?;
    let mut v = vec![];
    for (id, name) in members(conn)? {
        if out.contains(&id) {
            continue;
        }
        let b = crate::careers::what_they_bring(conn, &id, today)?;
        if b.stage != "full" {
            continue;
        }
        let w = Worker {
            person: name,
            tag: person_tag(&id),
            careers: b.careers.iter().map(|c| c.title.clone()).collect(),
            roles: b.roles.iter().filter(|r| r.taken).map(|r| r.name.clone()).collect(),
            teaches: b.specialties.iter().filter(|s| s.level >= 3).map(|s| s.skill.clone()).collect(),
        };
        if !(w.careers.is_empty() && w.roles.is_empty() && w.teaches.is_empty()) {
            v.push(w);
        }
    }
    Ok(v)
}

/// The home town, without the street or the postal code: "Omaha, Nebraska".
pub fn town(conn: &Connection) -> CResult<Option<String>> {
    let Some(home) = crate::location::here::home(conn)? else { return Ok(None) };
    let label = home.label;
    let inner = match (label.find('('), label.rfind(')')) {
        (Some(a), Some(b)) if b > a => label[a + 1..b].to_string(),
        _ => label,
    };
    let parts: Vec<&str> = inner.split(", ").collect();
    Ok(Some(if parts.len() >= 3 { parts[..parts.len() - 1].join(", ") } else { inner }))
}

pub fn contacts(conn: &Connection, peer: &str) -> CResult<Vec<ContactShare>> {
    let mut st = conn.prepare(
        "SELECT p.name, p.phone, p.trade FROM community_share_contact c JOIN person p ON p.id = c.person_id WHERE c.peer_id = ?1 AND p.deleted = 0 ORDER BY p.name",
    )?;
    let v = st
        .query_map([peer], |r| Ok(ContactShare { name: r.get(0)?, phone: r.get(1)?, note: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Build the share for one paired household, from what is turned on for it.
pub fn build(conn: &Connection, peer: &str, today: &str, made: &str) -> CResult<Share> {
    let me = super::identity::require_me(conn)?;
    let level: String = conn.query_row("SELECT level FROM community_peer WHERE id = ?1", [peer], |r| r.get(0)).map_err(|_| bad("That household is not paired."))?;
    let on = super::peers::shares(conn, peer)?;
    let has = |c: &str| on.iter().any(|x| x == c);
    let coop = level == "cooperation";
    let (requests, answers) = super::requests::for_peer(conn, peer, today)?;
    Ok(Share {
        v: 1,
        household: me.name,
        group: me.group_name,
        made: made.into(),
        level: level.clone(),
        coverage: if has("coverage") { Some(coverage(conn, today)?) } else { None },
        offers: if has("offers") { Some(offers(conn, today)?) } else { None },
        needs: if has("needs") { Some(needs(conn, today)?) } else { None },
        skills: if has("skills") { Some(skills(conn, coop)?) } else { None },
        employability: if has("employability") { Some(employability(conn, today)?) } else { None },
        town: if has("town") && coop { town(conn)? } else { None },
        contacts: if has("contacts") { Some(contacts(conn, peer)?) } else { None },
        ledger: if has("ledger") { Some(super::ledger::for_peer(conn, peer)?) } else { None },
        acks: if has("ledger") { Some(super::ledger::acks_for_peer(conn, peer)?) } else { None },
        people: if has("coverage") { Some(members(conn)?.len() as u32) } else { None },
        // Requests go to the households chosen when posting, whatever else is shared.
        requests: (!requests.is_empty()).then_some(requests),
        answers: (!answers.is_empty()).then_some(answers),
    })
}
