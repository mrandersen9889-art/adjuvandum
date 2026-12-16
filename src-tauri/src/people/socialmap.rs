//! The Social Map (2026-11-23, step 3): everyone the household knows, drawn
//! as rings around the household, one ring per tier. Bronfenbrenner's nested
//! systems are the spirit of it, not the letter: the rings are the app's six
//! tiers, and faint zones behind them carry his names.
//!
//! ```text
//! person (+ circle, trust, contact_kind, met_through) ─► nodes
//! person_tier (from 0032 triggers) ───────────────────► each node's tier over time (time slider)
//! help_log (given + received) ────────────────────────► tie strength (line weight)
//! person.trust ───────────────────────────────────────► crisis trust (line dashes)
//! person_relation (contact ↔ household member) ──────► the household's tie drawn to each member who holds it
//! person_knows + contact_group_member ────────────────► "knows" links (indirect, behind a toggle)
//! social_map_pos ─────────────────────────────────────► where someone was dragged ("Tidy up" clears)
//! person_death ───────────────────────────────────────► those who have died stay, until their death date
//! community_peer (Phase 9 stage 2) ───────────────────► paired households as their own nodes, in their own color:
//!                                                         fellowship on Close friends, village on Neighbors,
//!                                                         a group's household on Parish, town and civic;
//!                                                         tied to the people in Relationships who belong to them
//! ```
//!
//! The time slider runs in the screen from the history sent here, so moving it
//! asks nothing more of the backend.

use super::{circle_name, CIRCLES};
use crate::db::now_iso;
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ring {
    pub circle_id: String,
    pub name: String,
    /// 0 = the household at the center, 5 = Parish, town and civic.
    pub rank: usize,
}

/// A faint zone behind the rings, named for Bronfenbrenner's systems.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    pub key: String,
    pub name: String,
    pub caption: String,
    /// The rings it spans, inclusive (6 = the band beyond the last ring).
    pub from_rank: usize,
    pub to_rank: usize,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TierSpan {
    pub circle_id: String,
    pub from_on: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub name: String,
    /// "member" (household), "person", "organization", or "household" (a paired household, id "hh:<its ID>").
    pub kind: String,
    pub circle_id: String,
    pub circle: String,
    pub rank: usize,
    /// "yes", "likely", "unsure", "no", or None (not rated).
    pub trust: Option<String>,
    pub trust_label: String,
    /// Help given and received: 0 untested, 1 tested (1-2 times), 2 strong (3+).
    pub strength: u8,
    pub exchanges: usize,
    /// Known only through someone ("also knows"): shown behind the toggle.
    pub indirect: bool,
    pub met_through: Option<String>,
    /// Where it was dragged, if it was.
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// Each tier it has been in, oldest first. The first entry's date is when it was added.
    pub history: Vec<TierSpan>,
    /// The day they died: on the map before it, gone from it on and after (user request 2026-11-23,
    /// "showing who knew them and plan for continuity").
    pub died_on: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub a: String,
    pub b: String,
    /// "relation" (a contact and the household member they are related to, named by role),
    /// "knows" (two people who know each other), "group" (in the same group, named),
    /// "through" (met through: the "also knows" entry), or "paired" (a paired household and its people).
    pub kind: String,
    pub label: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SocialMap {
    pub rings: Vec<Ring>,
    pub zones: Vec<Zone>,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// The earliest date in any history: where the time slider starts.
    pub since: Option<String>,
}

/// The zones, in Bronfenbrenner's spirit (user decision 2026-11-23).
pub fn zones() -> Vec<Zone> {
    let z = |key: &str, name: &str, caption: &str, from_rank: usize, to_rank: usize| Zone { key: key.into(), name: name.into(), caption: caption.into(), from_rank, to_rank };
    vec![
        z("micro", "Microsystem", "the home and the people of daily life", 0, 2),
        z("meso", "Mesosystem", "where the settings meet: friends and neighbors", 3, 4),
        z("exo", "Exosystem", "settings that shape the home from outside", 5, 5),
        z("macro", "Macrosystem", "culture, law and economy", 6, 6),
    ]
}

pub fn rings() -> Vec<Ring> {
    std::iter::once((HOUSEHOLD, "Household"))
        .chain(CIRCLES.iter().copied())
        .enumerate()
        .map(|(rank, (id, name))| Ring { circle_id: id.into(), name: name.into(), rank })
        .collect()
}

fn rank_of(circle: &str) -> usize {
    if circle == HOUSEHOLD {
        0
    } else {
        CIRCLES.iter().position(|(c, _)| *c == circle).map(|i| i + 1).unwrap_or(CIRCLES.len())
    }
}

pub fn map(conn: &Connection, today: &str) -> Result<SocialMap, InvError> {
    let trust_now = super::trust::states(conn, today)?;
    let mut history: BTreeMap<String, Vec<TierSpan>> = BTreeMap::new();
    for row in conn
        .prepare("SELECT person_id, circle_id, from_on FROM person_tier ORDER BY person_id, from_on, created_at")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
    {
        let (p, c, on) = row?;
        let h = history.entry(p).or_default();
        // Two changes on one day: the later one stands.
        if h.last().is_some_and(|x| x.from_on == on) {
            h.pop();
        }
        if h.last().is_none_or(|x| x.circle_id != c) {
            h.push(TierSpan { circle_id: c, from_on: on });
        }
    }
    let mut exchanges: BTreeMap<String, usize> = BTreeMap::new();
    for row in conn.prepare("SELECT person_id, count(*) FROM help_log WHERE deleted = 0 GROUP BY person_id")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (p, n) = row?;
        exchanges.insert(p, n as usize);
    }
    let mut pos: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for row in conn.prepare("SELECT person_id, x, y FROM social_map_pos")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))? {
        let (p, x, y) = row?;
        pos.insert(p, (x, y));
    }
    let mut nodes = vec![];
    for row in conn
        .prepare(
            "SELECT p.id, p.name, COALESCE(d.circle_id, p.circle_id), p.contact_kind, p.trust, p.met_through, substr(p.created_at, 1, 10), d.died_on
             FROM person p LEFT JOIN person_death d ON d.person_id = p.id
             WHERE p.deleted = 0 OR d.person_id IS NOT NULL ORDER BY p.name COLLATE NOCASE",
        )?
        .query_map([], |r| {
            Ok((
                (r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?),
                (r.get::<_, Option<String>>(4)?, r.get::<_, Option<String>>(5)?, r.get::<_, String>(6)?, r.get::<_, Option<String>>(7)?),
            ))
        })?
    {
        let ((id, name, circle, kind), (trust, met_through, added, died_on)) = row?;
        // Stale ties count as unsure on the map too (trust.rs).
        let stale = trust_now.get(&id).is_some_and(|t| t.stale);
        let trust = if stale { Some("unsure".to_string()) } else { trust };
        let n = exchanges.get(&id).copied().unwrap_or(0);
        let mut h = history.remove(&id).unwrap_or_default();
        if h.is_empty() {
            h.push(TierSpan { circle_id: circle.clone(), from_on: added });
        }
        let member = circle == HOUSEHOLD;
        nodes.push(Node {
            kind: if member { "member".into() } else { kind },
            circle: circle_name(&circle).into(),
            rank: rank_of(&circle),
            trust_label: if stale { "Counts as unsure: not reconfirmed".into() } else { trust.as_deref().map(super::trust_label).unwrap_or("Not rated").into() },
            trust: if member { None } else { trust },
            strength: match n {
                0 => 0,
                1 | 2 => 1,
                _ => 2,
            },
            exchanges: n,
            indirect: !member && met_through.is_some(),
            met_through,
            x: pos.get(&id).map(|p| p.0),
            y: pos.get(&id).map(|p| p.1),
            history: h,
            died_on,
            circle_id: circle,
            name,
            id,
        });
    }
    let alive: BTreeSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    let mut links = vec![];
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut add = |links: &mut Vec<Link>, a: &str, b: &str, kind: &str, label: Option<String>| {
        if a == b || !alive.contains(a) || !alive.contains(b) {
            return;
        }
        let key = if a < b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) };
        if seen.insert(key.clone()) {
            links.push(Link { a: key.0, b: key.1, kind: kind.into(), label });
        }
    };
    // A contact's relationships to household members: their tie runs to each member who holds it.
    let member: BTreeSet<&str> = nodes.iter().filter(|n| n.kind == "member").map(|n| n.id.as_str()).collect();
    for row in conn
        .prepare("SELECT person_id, other_id, role FROM person_relation WHERE deleted = 0")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
    {
        let (a, b, role) = row?;
        if member.contains(a.as_str()) != member.contains(b.as_str()) {
            add(&mut links, &a, &b, "relation", Some(super::role_label(&role).to_string()));
        }
    }
    for n in &nodes {
        if let Some(m) = &n.met_through {
            add(&mut links, &n.id, m, "through", None);
        }
    }
    for row in conn.prepare("SELECT a_id, b_id FROM person_knows WHERE deleted = 0")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (a, b) = row?;
        add(&mut links, &a, &b, "knows", None);
    }
    // A group counts as everyone in it knowing one another.
    let mut groups: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for row in conn
        .prepare(
            "SELECT g.id, g.name, m.person_id FROM contact_group g JOIN contact_group_member m ON m.group_id = g.id
             WHERE g.deleted = 0 AND m.deleted = 0 ORDER BY g.id, m.person_id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
    {
        let (g, name, p) = row?;
        groups.entry(g).or_insert_with(|| (name, vec![])).1.push(p);
    }
    for (name, members) in groups.values() {
        for (i, a) in members.iter().enumerate() {
            for b in &members[i + 1..] {
                add(&mut links, a, b, "group", Some(name.clone()));
            }
        }
    }
    households(conn, today, &mut nodes, &mut links)?;
    let since = nodes.iter().filter_map(|n| n.history.first().map(|h| h.from_on.clone())).min();
    Ok(SocialMap { rings: rings(), zones: zones(), nodes, links, since })
}

const CLOSE_FRIENDS: &str = "c0000000-0000-4000-8000-000000000007";
const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
const PARISH: &str = "c0000000-0000-4000-8000-000000000004";

fn household_positions(conn: &Connection) -> Result<BTreeMap<String, (f64, f64)>, InvError> {
    use rusqlite::OptionalExtension;
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'social_map_households'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// Paired households (Phase 9, intake E18): their own nodes, in a distinct color, tied to their people.
fn households(conn: &Connection, today: &str, nodes: &mut Vec<Node>, links: &mut Vec<Link>) -> Result<(), InvError> {
    if crate::community::identity::me(conn)?.is_none() {
        return Ok(());
    }
    let pos = household_positions(conn)?;
    let ledger = crate::community::ledger::list(conn, None, today)?;
    let people: BTreeSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    for p in crate::community::peers::list(conn, today)?.into_iter().filter(|p| p.revoked_on.is_none()) {
        let circle = if p.level == "cooperation" {
            CLOSE_FRIENDS
        } else if p.group_name.is_some() {
            PARISH
        } else {
            NEIGHBORS
        };
        let id = format!("hh:{}", p.id);
        let n = ledger.iter().filter(|e| e.peer_id == p.id).count();
        let label = if p.level == "cooperation" { "Fellowship" } else { "Village" };
        nodes.push(Node {
            id: id.clone(),
            name: match &p.group_name {
                Some(g) => format!("{} ({g})", p.name),
                None => p.name.clone(),
            },
            kind: "household".into(),
            circle_id: circle.into(),
            circle: circle_name(circle).into(),
            rank: rank_of(circle),
            trust: Some(if p.trust == "confirmed" { "yes".into() } else { "unsure".into() }),
            trust_label: if p.trust == "confirmed" { format!("{label}: trust confirmed in person") } else { format!("{label}: counts as unsure until reconfirmed") },
            strength: match n {
                0 => 0,
                1 | 2 => 1,
                _ => 2,
            },
            exchanges: n,
            indirect: false,
            met_through: None,
            x: pos.get(&id).map(|q| q.0),
            y: pos.get(&id).map(|q| q.1),
            history: vec![TierSpan { circle_id: circle.into(), from_on: p.paired_on.clone() }],
            died_on: None,
        });
        for person in p.people.iter().filter(|x| people.contains(*x)) {
            links.push(Link { a: id.clone(), b: person.clone(), kind: "paired".into(), label: Some(p.name.clone()) });
        }
    }
    Ok(())
}

/// Remember where someone was dragged (map units, the household at 0, 0).
pub fn set_position(conn: &Connection, person: &str, x: f64, y: f64) -> Result<(), InvError> {
    if !x.is_finite() || !y.is_finite() {
        return Err(InvError::Invalid("That position isn't on the map.".into()));
    }
    // A paired household is not a person: its place is kept apart.
    if person.starts_with("hh:") {
        let mut all = household_positions(conn)?;
        all.insert(person.to_string(), (x, y));
        conn.execute(
            "INSERT INTO household_setting (key, value, modified_at) VALUES ('social_map_households', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
            params![serde_json::to_string(&all).unwrap(), now_iso()],
        )?;
        return Ok(());
    }
    let found: i64 = conn.query_row(
        "SELECT count(*) FROM person WHERE id = ?1 AND (deleted = 0 OR id IN (SELECT person_id FROM person_death))",
        [person],
        |r| r.get(0),
    )?;
    if found == 0 {
        return Err(InvError::Invalid("That person is no longer listed.".into()));
    }
    conn.execute(
        "INSERT INTO social_map_pos (person_id, x, y, modified_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(person_id) DO UPDATE SET x = excluded.x, y = excluded.y, modified_at = excluded.modified_at",
        params![person, x, y, now_iso()],
    )?;
    Ok(())
}

/// "Tidy up": everyone back to the automatic layout.
pub fn tidy(conn: &Connection) -> Result<(), InvError> {
    conn.execute("DELETE FROM social_map_pos", [])?;
    conn.execute("DELETE FROM household_setting WHERE key = 'social_map_households'", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    #[test]
    fn the_map_holds_tiers_trust_strength_links_history_and_positions() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let me = crate::household::save(&c, None, &crate::household::PersonInput { name: "Peter".into(), ..Default::default() }, "2026-11-23").unwrap();
        let save = |name: &str, circle: &str, trust: Option<&str>, kind: Option<&str>| {
            crate::people::save(
                &c,
                None,
                &crate::people::ContactInput { name: name.into(), circle_id: circle.into(), trust: trust.map(String::from), contact_kind: kind.map(String::from), ..Default::default() },
            )
            .unwrap()
        };
        let parish = "c0000000-0000-4000-8000-000000000004";
        let close = "c0000000-0000-4000-8000-000000000007";
        let ann = save("Ann", parish, Some("yes"), None);
        let church = save("St. Mary's", parish, Some("likely"), Some("organization"));
        for _ in 0..3 {
            crate::people::log_help(&c, &crate::people::HelpInput { person_id: ann.clone(), direction: "given".into(), on_date: "2026-11-01".into(), what: "Meals".into(), ..Default::default() }).unwrap();
        }
        let bob = crate::people::network::quick_contact(&c, &crate::people::network::QuickContact { name: "Bob".into(), met_through: Some(ann.clone()), ..Default::default() }).unwrap();
        crate::people::network::set_knows(&c, &ann, &church, true).unwrap();

        // Ann becomes a close friend: the trigger records the move.
        let mut input = crate::people::ContactInput { name: "Ann".into(), circle_id: close.into(), trust: Some("yes".into()), ..Default::default() };
        input.contact_kind = None;
        crate::people::save(&c, Some(&ann), &input).unwrap();

        let m = map(&c, &crate::db::now_iso()[..10]).unwrap();
        assert_eq!(m.rings.len(), 6);
        assert_eq!(m.rings[0].name, "Household");
        assert_eq!(m.zones.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(), ["Microsystem", "Mesosystem", "Exosystem", "Macrosystem"]);
        let n = |id: &str| m.nodes.iter().find(|x| x.id == id).unwrap().clone();
        assert_eq!((n(&me).kind.as_str(), n(&me).rank), ("member", 0));
        let a = n(&ann);
        assert_eq!((a.rank, a.circle.as_str(), a.trust.as_deref(), a.strength, a.exchanges), (2, "Close friends", Some("yes"), 2, 3));
        // Both tiers are in the history; added and moved the same day, so the later stands.
        assert_eq!(a.history.last().unwrap().circle_id, close);
        assert_eq!(n(&church).kind, "organization");
        assert!(n(&bob).indirect && !a.indirect);
        let mut kinds: Vec<(&str, bool)> = m.links.iter().map(|l| (l.kind.as_str(), [l.a.as_str(), l.b.as_str()].contains(&ann.as_str()))).collect();
        kinds.sort();
        assert_eq!(kinds, [("knows", true), ("through", true)]);
        assert_eq!(m.since.as_deref(), Some(a.history[0].from_on.as_str()));

        // A relationship to a household member is drawn to that member.
        crate::people::set_relation(&c, &church, Some(&me), Some("fellow_parishioner")).unwrap();
        let m = map(&c, &crate::db::now_iso()[..10]).unwrap();
        let rel = m.links.iter().find(|l| l.kind == "relation").expect("a relation link");
        assert!([rel.a.as_str(), rel.b.as_str()].contains(&me.as_str()) && [rel.a.as_str(), rel.b.as_str()].contains(&church.as_str()));
        assert!(rel.label.is_some());
        set_position(&c, &ann, 12.5, -40.0).unwrap();
        assert_eq!((n(&ann).x, map(&c, &crate::db::now_iso()[..10]).unwrap().nodes.iter().find(|x| x.id == ann).unwrap().y), (None, Some(-40.0)));
        assert!(set_position(&c, "nobody", 1.0, 1.0).is_err());
        tidy(&c).unwrap();
        assert!(map(&c, &crate::db::now_iso()[..10]).unwrap().nodes.iter().all(|x| x.x.is_none()));
    }

    #[test]
    fn those_who_have_died_stay_on_the_map_with_their_ties_until_their_death_date() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::household::save(&c, None, &crate::household::PersonInput { name: "Peter".into(), ..Default::default() }, "2026-11-23").unwrap();
        let tier = |n: &str| crate::people::save(&c, None, &crate::people::ContactInput { name: n.into(), circle_id: "c0000000-0000-4000-8000-000000000002".into(), ..Default::default() }).unwrap();
        let (gran, joe) = (tier("Grandma"), tier("Joe"));
        crate::people::network::set_knows(&c, &gran, &joe, true).unwrap();
        crate::household::stages::record_death(&c, &gran, "2026-11-20", None, "2026-11-23").unwrap();
        let m = map(&c, &crate::db::now_iso()[..10]).unwrap();
        let g = m.nodes.iter().find(|n| n.id == gran).expect("still on the map");
        assert_eq!((g.died_on.as_deref(), g.circle.as_str()), (Some("2026-11-20"), "Extended family"));
        assert!(m.links.iter().any(|l| [l.a.as_str(), l.b.as_str()].contains(&gran.as_str())), "who knew them");
        // Removed by mistake (not a death): off the map.
        crate::people::remove(&c, &joe).unwrap();
        assert!(map(&c, &crate::db::now_iso()[..10]).unwrap().nodes.iter().all(|n| n.id != joe));
    }

    #[test]
    fn existing_people_start_in_their_tier_from_the_day_they_were_added() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let id = crate::people::save(&c, None, &crate::people::ContactInput { name: "Cal".into(), circle_id: "c0000000-0000-4000-8000-000000000003".into(), ..Default::default() }).unwrap();
        // A move on a later day is a second span.
        c.execute("UPDATE person_tier SET from_on = '2026-01-05' WHERE person_id = ?1", [&id]).unwrap();
        c.execute("UPDATE person SET circle_id = 'c0000000-0000-4000-8000-000000000006' WHERE id = ?1", [&id]).unwrap();
        let h = map(&c, &crate::db::now_iso()[..10]).unwrap().nodes.into_iter().find(|x| x.id == id).unwrap().history;
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].circle_id.as_str(), h[0].from_on.as_str()), ("c0000000-0000-4000-8000-000000000003", "2026-01-05"));
        assert_eq!(h[1].circle_id, "c0000000-0000-4000-8000-000000000006");
    }
}
