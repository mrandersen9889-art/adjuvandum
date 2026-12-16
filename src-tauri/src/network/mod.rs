//! The Network assessment (Phase 8, step 2; docs/integration-ecology-network.md).
//!
//! It reads what the app already keeps as a network and says what to do next.
//! Every finding leads to an action, and a gap can become a goal ("Plan this").
//!
//! ```text
//! person_skill, pathway, dependency,      ─► 1. single points of failure
//! plan_role, emergency_route, succession
//! contacts: skills, resources, trust,     ─► 2. bridges, and "if the top 3 are unavailable"
//! org kind, availability, links
//! help_log (given, received, when)        ─► 3. tie quality: judged beside tested
//! circles, org kinds, roles               ─► 4. bonding, bridging and linking; the E-I index
//! household_setting 'succession'          ─► 5. who takes charge
//! readiness_snapshot (step 3)             ─► 6. recovery trajectory
//! repair, drill_log                       ─► 7. repair and response times
//! ```
//!
//! Figures are deliberately simple counts a household can check by hand. The
//! research measures (Fiedler value, percolation and so on) need far more data
//! than a household has and wouldn't change what it does next.

#[cfg(test)]
mod tests;

use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use crate::people::ORG_KINDS;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Circles whose ties are "bonding": close, alike, quick to come.
const BONDING: &[&str] = &["c0000000-0000-4000-8000-000000000002", "c0000000-0000-4000-8000-000000000007"];
/// Relationship roles that link to people who hold authority or resources.
const LINKING_ROLES: &[&str] = &["employer", "provider"];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// skill, pathway, dependency, role, hero, route, succession, contact
    pub kind: String,
    pub text: String,
    /// What to do about it, phrased as a goal title.
    pub action: String,
    /// The goal kind it would become.
    pub goal_kind: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bridge {
    pub id: String,
    pub name: String,
    pub circle: String,
    pub score: i64,
    /// Why they matter: "Skills: Welding, First aid", "Has: Truck", "Linking: Emergency services".
    pub why: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WithoutTop {
    /// Who was taken away for the test.
    pub removed: Vec<String>,
    /// Contacts left who would show up (trust yes or likely).
    pub reliable_left: usize,
    pub reliable_before: usize,
    /// Skills nobody else (household or contact) holds at Practiced or better.
    pub skills_lost: Vec<String>,
    /// Needs whose only outside tool or resource was theirs.
    pub resources_lost: Vec<String>,
    pub linking_left: usize,
    pub summary: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tie {
    pub id: String,
    pub name: String,
    pub circle: String,
    pub trust: Option<String>,
    pub trust_label: String,
    pub given: usize,
    pub received: usize,
    pub last_exchange: Option<String>,
    /// "Trusted but never tested", "Tested and trusted", "Rated unsure, yet they have helped"...
    pub note: String,
    /// The tie needs attention (listed first).
    pub flag: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub bonding: Vec<String>,
    pub bridging: Vec<String>,
    pub linking: Vec<String>,
    /// (outside - inside) / (outside + inside): -1 all close ties, +1 all outside ties. None with no ties.
    pub ei_index: Option<f64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Succession {
    pub order: Vec<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RepairStat {
    pub product: String,
    pub repairs: usize,
    pub open: usize,
    /// Mean days from "needs repair" to fixed (MTTR), over fixed repairs.
    pub mean_days_to_fix: Option<f64>,
    /// Mean days between failures (MTBF), with two or more.
    pub mean_days_between: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrillStat {
    pub drill: String,
    pub times: usize,
    pub last_minutes: Option<f64>,
    pub best_minutes: Option<f64>,
    pub first_minutes: Option<f64>,
    /// "Faster", "Slower", "Steady", or "Once only".
    pub trend: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub key: String,
    pub label: String,
    pub what: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Arc {
    pub title: String,
    pub started_on: String,
    pub ended_on: Option<String>,
    /// [stage label, UTC time it began], in order.
    pub stages: Vec<(String, String)>,
    /// Ties that held, broke and are new (counts) from its review.
    pub ties_held: usize,
    pub ties_broke: usize,
    pub ties_new: usize,
    pub what_changes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    /// The six stages, and the one the household is in now.
    pub stages: Vec<Stage>,
    pub current_stage: String,
    /// Emergencies recorded with their arc, newest first.
    pub arcs: Vec<Arc>,
    pub single_points: Vec<Finding>,
    pub bridges: Vec<Bridge>,
    pub without_top: Option<WithoutTop>,
    pub ties: Vec<Tie>,
    pub balance: Balance,
    pub succession: Succession,
    pub repairs: Vec<RepairStat>,
    pub drills: Vec<DrillStat>,
    /// Contacts outside the household, for context.
    pub contacts: usize,
    /// The latest emergency's recovery trajectory, from its daily snapshots.
    pub trajectory: Option<Trajectory>,
}

/// How deep readiness dropped during the latest emergency, and how far it has come back.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trajectory {
    pub title: String,
    pub trend: crate::reports::Trend,
    /// Food days before it began (the last monthly snapshot before), the lowest since, and the latest.
    pub before: Option<f64>,
    pub lowest: Option<(String, f64)>,
    pub latest: Option<f64>,
    pub summary: String,
}

fn trajectory(conn: &Connection) -> Result<Option<Trajectory>, InvError> {
    let row: Option<(String, String, Option<String>)> = rusqlite::OptionalExtension::optional(conn.query_row(
        "SELECT title, started_on, ended_on FROM stress_event WHERE deleted = 0 AND title LIKE 'Emergency:%' ORDER BY started_on DESC, created_at DESC LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ))?;
    let Some((title, from, to)) = row else { return Ok(None) };
    let days: Vec<(String, crate::reports::Snapshot)> = crate::reports::snapshots(conn, "daily", 400)?
        .into_iter()
        .filter(|(d, _)| d.as_str() >= from.as_str() && to.as_deref().is_none_or(|t| d.as_str() <= t))
        .collect();
    if days.is_empty() {
        return Ok(None);
    }
    let before = crate::reports::snapshots(conn, "monthly", 400)?.into_iter().filter(|(d, _)| d.as_str() < from.as_str()).last().and_then(|(_, s)| s.food_days);
    let series = |label: &str, f: &dyn Fn(&crate::reports::Snapshot) -> Option<f64>| crate::reports::Series {
        label: label.into(),
        points: days.iter().filter_map(|(d, s)| f(s).map(|v| (d.clone(), v))).collect(),
    };
    let food = series("Food (normal rations)", &|s| s.food_days);
    let water = series("Water", &|s| s.water_days);
    let lowest = food.points.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).cloned();
    let latest = food.points.last().map(|p| p.1);
    let summary = match (before, &lowest, latest) {
        (Some(b), Some((on, lo)), Some(now)) => {
            let back = if b > *lo { ((now - lo) / (b - lo) * 100.0).clamp(0.0, 100.0).round() } else { 100.0 };
            format!("Food days fell from {b:.1} to {lo:.1} (on {on}); now {now:.1}, {back:.0}% of the way back.")
        }
        (None, Some((on, lo)), Some(now)) => format!("Lowest food days: {lo:.1} on {on}; now {now:.1}. No snapshot from before it began to compare with."),
        _ => "Not enough figures yet.".into(),
    };
    Ok(Some(Trajectory {
        title: title.trim_start_matches("Emergency: ").to_string(),
        trend: crate::reports::Trend {
            title: "Days covered, day by day".into(),
            unit: "days".into(),
            series: [food, water].into_iter().filter(|s| !s.points.is_empty()).collect(),
            since_last: vec![],
        },
        before,
        lowest,
        latest,
        summary,
    }))
}

struct Person {
    id: String,
    name: String,
    circle: String,
    org: bool,
    org_kind: Option<String>,
    trust: Option<String>,
}

fn days(a: &str, b: &str) -> Option<f64> {
    let a = crate::inventory::parse_date(a.get(..10)?).ok()?;
    let b = crate::inventory::parse_date(b.get(..10)?).ok()?;
    Some((b - a).whole_days() as f64)
}

fn is_linking(p: &Person, roles: &BTreeMap<String, Vec<String>>) -> bool {
    (p.org && p.org_kind.as_deref().is_some_and(|k| ORG_KINDS.iter().any(|o| o.0 == k && o.2)))
        || roles.get(&p.id).is_some_and(|r| r.iter().any(|x| LINKING_ROLES.contains(&x.as_str())))
}

pub fn assess(conn: &Connection, today: &str) -> Result<Network, InvError> {
    let people: Vec<Person> = conn
        .prepare("SELECT id, name, circle_id, contact_kind, org_kind, trust FROM person WHERE deleted = 0 ORDER BY name")?
        .query_map([], |r| {
            Ok(Person { id: r.get(0)?, name: r.get(1)?, circle: r.get(2)?, org: r.get::<_, String>(3)? == "organization", org_kind: r.get(4)?, trust: r.get(5)? })
        })?
        .collect::<Result<_, _>>()?;
    // "Would they show up?" counts stale ties as unsure (people/trust.rs).
    let trust = crate::people::trust::states(conn, today)?;
    let people: Vec<Person> = people.into_iter().map(|mut p| { p.trust = crate::people::trust::counted(&trust, &p.id).map(String::from); p }).collect();
    let outside: Vec<&Person> = people.iter().filter(|p| p.circle != HOUSEHOLD).collect();
    let name_of = |id: &str| people.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();

    // Skills of everyone: (person id, skill, level).
    let skills: Vec<(String, String, i64)> = conn
        .prepare(
            "SELECT ps.person_id, s.name, ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id JOIN person p ON p.id = ps.person_id
             WHERE ps.deleted = 0 AND s.deleted = 0 AND p.deleted = 0",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let resources: Vec<(String, String, Option<String>)> = conn
        .prepare("SELECT r.person_id, r.name, r.serves FROM person_resource r JOIN person p ON p.id = r.person_id WHERE r.deleted = 0 AND p.deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut roles: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (pid, role) in conn
        .prepare("SELECT person_id, role FROM person_relation WHERE deleted = 0")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?
    {
        roles.entry(pid).or_default().push(role);
    }
    let default_avail: BTreeMap<String, String> = conn
        .prepare("SELECT person_id, rating FROM person_availability WHERE deleted = 0 AND scenario = 'default'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let links = crate::people::network::all_links(conn)?;
    let degree = |id: &str| links.iter().filter(|(a, b)| a == id || b == id).count();

    // ---------------------------------------------------- 1. single points of failure
    let mut single_points = vec![];
    // Settings › Thresholds (batch A).
    let covered = crate::reports::thresholds::get(conn, "skill_level")? as i64;
    let hero_share = crate::reports::thresholds::get(conn, "hero_share")? / 100.0;
    let level_name = ["Novice", "Practiced", "Proficient", "Can teach"][(covered.clamp(1, 4) - 1) as usize];
    let household_ids: BTreeSet<&str> = people.iter().filter(|p| p.circle == HOUSEHOLD).map(|p| p.id.as_str()).collect();
    let mut by_skill: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (pid, skill, level) in &skills {
        if household_ids.contains(pid.as_str()) && *level >= covered {
            by_skill.entry(skill.clone()).or_default().push(name_of(pid));
        }
    }
    for (skill, who) in &by_skill {
        if who.len() == 1 {
            single_points.push(Finding {
                kind: "skill".into(),
                text: format!("Only {} has {} at {level_name} or higher.", who[0], skill.to_lowercase()),
                action: format!("Cross-train a second person in {}", skill.to_lowercase()),
                goal_kind: "skill".into(),
            });
        }
    }
    let r = crate::readiness::compute(conn, today)?;
    for n in crate::planning::pathways(conn, &r)? {
        if n.independent <= 1 {
            single_points.push(Finding {
                kind: "pathway".into(),
                text: if n.independent == 0 { format!("{}: no independent pathway yet.", n.name) } else { format!("{} hangs on one pathway.", n.name) },
                action: format!("Add a second way to meet the need for {}", n.name.to_lowercase()),
                goal_kind: "pathway".into(),
            });
        }
    }
    for d in crate::planning::dependencies(conn)?.into_iter().filter(|d| d.removed_on.is_none() && d.backup.as_deref().is_none_or(|b| b.trim().is_empty())) {
        single_points.push(Finding {
            kind: "dependency".into(),
            text: format!("{} has no backup.", d.name),
            action: format!("Find a backup for {}", d.name.to_lowercase()),
            goal_kind: "dependency".into(),
        });
    }
    let plan_roles = crate::emergency::roles(conn)?;
    let mut by_duty: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut by_person: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for ro in &plan_roles {
        by_duty.entry(ro.duty_label.clone()).or_default().insert(ro.person.clone());
        by_person.entry(ro.person.clone()).or_default().insert(ro.duty_label.clone());
    }
    for (duty, who) in &by_duty {
        if who.len() == 1 {
            let w = who.iter().next().unwrap();
            single_points.push(Finding {
                kind: "role".into(),
                text: format!("{duty}: only {w}. If {w} is away, nobody is named."),
                action: format!("Name a backup for \"{}\"", duty.to_lowercase()),
                goal_kind: "other".into(),
            });
        }
    }
    if by_duty.len() >= 3 {
        for (who, duties) in &by_person {
            if duties.len() as f64 > by_duty.len() as f64 * hero_share {
                single_points.push(Finding {
                    kind: "hero".into(),
                    text: format!("{who} holds {} of the {} duties: the plan leans on one person.", duties.len(), by_duty.len()),
                    action: format!("Share {who}'s duties with others in the household"),
                    goal_kind: "other".into(),
                });
            }
        }
    }
    let routes = crate::emergency::network::routes(conn)?;
    if routes.is_empty() {
        single_points.push(Finding {
            kind: "route".into(),
            text: "No routes are recorded to the meeting points, destination or hospital.".into(),
            action: "Map two routes to each meeting point and the destination".into(),
            goal_kind: "other".into(),
        });
    } else {
        let mut per: BTreeMap<String, usize> = BTreeMap::new();
        for rt in &routes {
            *per.entry(rt.goes_to_label.clone()).or_default() += 1;
        }
        for (to, n) in per.into_iter().filter(|(_, n)| *n == 1) {
            let _ = n;
            single_points.push(Finding {
                kind: "route".into(),
                text: format!("Only one route to: {}.", to.to_lowercase()),
                action: format!("Map a second route to the {}", to.to_lowercase()),
                goal_kind: "other".into(),
            });
        }
    }
    let reliable: Vec<&&Person> = outside.iter().filter(|p| matches!(p.trust.as_deref(), Some("yes" | "likely"))).collect();
    if reliable.len() == 1 {
        single_points.push(Finding {
            kind: "contact".into(),
            text: format!("Only {} outside the household would surely show up.", reliable[0].name),
            action: "Build a second tie you could count on in a crisis".into(),
            goal_kind: "other".into(),
        });
    }

    // ---------------------------------------------------- 2. bridges
    let household_skills: BTreeSet<String> =
        skills.iter().filter(|(pid, _, l)| household_ids.contains(pid.as_str()) && *l >= 2).map(|(_, s, _)| s.to_lowercase()).collect();
    let mut bridges: Vec<Bridge> = vec![];
    for p in &outside {
        let mut score = 0i64;
        let mut why = vec![];
        let theirs: Vec<&String> = skills.iter().filter(|(pid, _, l)| pid == &p.id && *l >= 2).map(|(_, s, _)| s).collect();
        if !theirs.is_empty() {
            // A skill the household lacks is worth more.
            let new = theirs.iter().filter(|s| !household_skills.contains(&s.to_lowercase())).count() as i64;
            score += theirs.len() as i64 + new * 2;
            why.push(format!("Skills: {}", theirs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
        }
        let has: Vec<&String> = resources.iter().filter(|(pid, _, _)| pid == &p.id).map(|(_, n, _)| n).collect();
        if !has.is_empty() {
            score += 2 * has.len() as i64;
            why.push(format!("Has: {}", has.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
        }
        if is_linking(p, &roles) {
            score += 3;
            why.push(format!("Linking: {}", p.org_kind.as_deref().map(crate::people::org_label).unwrap_or("a tie to authority or resources")));
        }
        score += match p.trust.as_deref() {
            Some("yes") => 3,
            Some("likely") => 2,
            Some("unsure") => 0,
            Some("no") => -5,
            _ => 1,
        };
        score += match default_avail.get(&p.id).map(String::as_str) {
            Some("yes") => 3,
            Some("likely") => 2,
            Some("unsure") => 1,
            _ => 0,
        };
        let d = degree(&p.id);
        if d > 0 {
            score += d.min(5) as i64;
            why.push(format!("Knows {d} other{} you know", if d == 1 { "" } else { "s" }));
        }
        if !why.is_empty() {
            bridges.push(Bridge { id: p.id.clone(), name: p.name.clone(), circle: crate::people::circle_name(&p.circle).into(), score, why });
        }
    }
    bridges.sort_by(|a, b| b.score.cmp(&a.score).then(a.name.cmp(&b.name)));
    bridges.truncate(5);
    let without_top = (bridges.len() >= 2).then(|| {
        let top: Vec<&Bridge> = bridges.iter().take(3).collect();
        let gone: BTreeSet<&str> = top.iter().map(|b| b.id.as_str()).collect();
        let reliable_left = reliable.iter().filter(|p| !gone.contains(p.id.as_str())).count();
        let held_by = |skill: &str, skip: &BTreeSet<&str>| skills.iter().any(|(pid, s, l)| s == skill && *l >= 2 && !skip.contains(pid.as_str()));
        let mut skills_lost: Vec<String> = skills
            .iter()
            .filter(|(pid, _, l)| gone.contains(pid.as_str()) && *l >= 2)
            .map(|(_, s, _)| s.clone())
            .filter(|s| !held_by(s, &gone))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        skills_lost.sort();
        let serves_of = |s: &Option<String>| s.as_deref().unwrap_or("").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        let mut resources_lost: BTreeSet<String> = BTreeSet::new();
        for (pid, _, serves) in resources.iter().filter(|(pid, _, _)| gone.contains(pid.as_str())) {
            let _ = pid;
            for need in serves_of(serves) {
                let others = resources.iter().any(|(o, _, s)| !gone.contains(o.as_str()) && serves_of(s).contains(&need));
                if !others {
                    resources_lost.insert(need);
                }
            }
        }
        let linking_left = outside.iter().filter(|p| !gone.contains(p.id.as_str()) && is_linking(p, &roles)).count();
        let names: Vec<String> = top.iter().map(|b| b.name.clone()).collect();
        let mut parts = vec![format!("{} of {} contacts who would show up remain", reliable_left, reliable.len())];
        if !skills_lost.is_empty() {
            parts.push(format!("no one else has {}", skills_lost.join(", ").to_lowercase()));
        }
        if !resources_lost.is_empty() {
            parts.push(format!("no outside tools left for {}", resources_lost.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
        if linking_left == 0 {
            parts.push("no tie to emergency services, government, utilities, medical or relief groups remains".into());
        }
        WithoutTop {
            summary: format!("Without {}: {}.", names.join(", "), parts.join("; ")),
            removed: names,
            reliable_left,
            reliable_before: reliable.len(),
            skills_lost,
            resources_lost: resources_lost.into_iter().collect(),
            linking_left,
        }
    });

    // ---------------------------------------------------- 3. tie quality
    let help: Vec<(String, String, String)> = conn
        .prepare("SELECT person_id, direction, on_date FROM help_log WHERE deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut ties: Vec<Tie> = outside
        .iter()
        .map(|p| {
            let mine: Vec<&(String, String, String)> = help.iter().filter(|h| h.0 == p.id).collect();
            let given = mine.iter().filter(|h| h.1 == "given").count();
            let received = mine.iter().filter(|h| h.1 == "received").count();
            let last_exchange = mine.iter().map(|h| h.2.clone()).max();
            let tested = given + received > 0;
            let stale = last_exchange.as_deref().and_then(|l| days(l, today)).is_some_and(|d| d > 365.0);
            let ts = trust.get(&p.id);
            let (note, flag) = match (p.trust.as_deref(), tested) {
                _ if ts.is_some_and(|t| t.stale) => (ts.and_then(|t| t.note.clone()).unwrap_or_default(), true),
                (Some("yes" | "likely"), false) => ("Trusted, but never tested: no help exchanged yet.".to_string(), true),
                (Some("yes" | "likely"), true) if stale => ("Trusted and tested, but not in over a year.".to_string(), true),
                (Some("yes" | "likely"), true) => ("Tested and trusted.".to_string(), false),
                (Some("unsure"), true) => ("Rated unsure, yet help has been exchanged: worth a second look.".to_string(), true),
                (Some("unsure"), false) => ("Unsure, and untested.".to_string(), false),
                (Some("no"), _) => ("Not counted on in a crisis.".to_string(), false),
                (_, true) => ("Not rated, though help has been exchanged.".to_string(), true),
                (_, false) => ("Not rated yet.".to_string(), true),
            };
            let note = match (given, received) {
                (g, r) if g > 0 && r == 0 => format!("{note} We have only given."),
                (g, r) if r > 0 && g == 0 => format!("{note} We have only received."),
                _ => note,
            };
            Tie {
                id: p.id.clone(),
                name: p.name.clone(),
                circle: crate::people::circle_name(&p.circle).into(),
                trust_label: match ts.filter(|t| t.stale) {
                    Some(t) => format!("Counts as unsure (rated {}; not reconfirmed)", t.stored.as_deref().unwrap_or("")),
                    None => crate::people::trust_label(p.trust.as_deref().unwrap_or("")).into(),
                },
                trust: p.trust.clone(),
                given,
                received,
                last_exchange,
                note,
                flag,
            }
        })
        .collect();
    ties.sort_by(|a, b| b.flag.cmp(&a.flag).then(a.name.cmp(&b.name)));

    // ---------------------------------------------------- 4. bonding, bridging, linking
    let mut balance = Balance { bonding: vec![], bridging: vec![], linking: vec![], ei_index: None, warnings: vec![] };
    for p in &outside {
        if is_linking(p, &roles) {
            balance.linking.push(p.name.clone());
        } else if BONDING.contains(&p.circle.as_str()) {
            balance.bonding.push(p.name.clone());
        } else {
            balance.bridging.push(p.name.clone());
        }
    }
    let inside = balance.bonding.len() as f64;
    let out = (balance.bridging.len() + balance.linking.len()) as f64;
    if inside + out > 0.0 {
        let ei = (out - inside) / (out + inside);
        balance.ei_index = Some((ei * 100.0).round() / 100.0);
        if ei <= -0.5 {
            balance.warnings.push("Most ties are close family and friends: a sealed cluster. In a disaster they are hit by the same event, so build ties to neighbors and the parish.".into());
        }
        if ei >= 0.5 && inside < 2.0 {
            balance.warnings.push("Few close ties outside the household. Close ties carry a family through the first days.".into());
        }
    } else {
        balance.warnings.push("No ties outside the household are recorded yet.".into());
    }
    if outside.len() > 0 && balance.bridging.is_empty() {
        balance.warnings.push("No bridging ties: neighbors, friends or parish members outside the family.".into());
    }
    if outside.len() > 0 && balance.linking.is_empty() {
        balance.warnings.push("No linking ties: add the county's emergency management, the utility, a clinic or a relief group as organizations.".into());
    }

    // ---------------------------------------------------- 5. succession
    let order: Vec<String> = crate::emergency::network::succession(conn)?.into_iter().map(|s| s.name).collect();
    let warning = match order.len() {
        0 => Some("Nobody is named to take charge if the head of household can't.".into()),
        1 => Some(format!("Only {} is named. Add who takes over if {} can't.", order[0], order[0])),
        _ => None,
    };
    if warning.is_some() {
        single_points.push(Finding {
            kind: "succession".into(),
            text: warning.clone().unwrap(),
            action: "Name who takes charge, in order, and walk them through the plans".into(),
            goal_kind: "other".into(),
        });
    }

    // ---------------------------------------------------- 7. repair and response times
    let rep: Vec<(String, String, Option<String>)> = conn
        .prepare(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, r.since_on, r.fixed_on FROM repair r JOIN product p ON p.id = r.product_id
             WHERE r.deleted = 0 ORDER BY p.name, r.since_on",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut by_product: BTreeMap<String, Vec<(String, Option<String>)>> = BTreeMap::new();
    for (name, since, fixed) in rep {
        by_product.entry(name).or_default().push((since, fixed));
    }
    let mean = |v: Vec<f64>| (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64 * 10.0).round() / 10.0);
    let repairs = by_product
        .into_iter()
        .map(|(product, list)| {
            let fix: Vec<f64> = list.iter().filter_map(|(s, f)| f.as_deref().and_then(|f| days(s, f))).collect();
            let between: Vec<f64> = list.windows(2).filter_map(|w| days(&w[0].0, &w[1].0)).collect();
            RepairStat { repairs: list.len(), open: list.iter().filter(|(_, f)| f.is_none()).count(), mean_days_to_fix: mean(fix), mean_days_between: mean(between), product }
        })
        .collect();
    let dl: Vec<(String, Option<f64>)> = conn
        .prepare(
            "SELECT d.name, l.minutes FROM drill_log l JOIN drill d ON d.id = l.drill_id WHERE l.deleted = 0 AND d.deleted = 0 ORDER BY d.name, l.done_at",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut by_drill: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
    for (d, m) in dl {
        by_drill.entry(d).or_default().push(m);
    }
    let drills = by_drill
        .into_iter()
        .map(|(drill, list)| {
            let timed: Vec<f64> = list.iter().flatten().copied().collect();
            let (first, last) = (timed.first().copied(), timed.last().copied());
            let trend = match (first, last) {
                _ if timed.len() < 2 => "Once only".to_string(),
                (Some(f), Some(l)) if l < f * 0.9 => "Faster".into(),
                (Some(f), Some(l)) if l > f * 1.1 => "Slower".into(),
                _ => "Steady".into(),
            };
            DrillStat { times: list.len(), last_minutes: last, best_minutes: timed.iter().copied().reduce(f64::min), first_minutes: first, trend, drill }
        })
        .collect();

    let st = crate::emergency::state(conn)?;
    let list = |s: &str| serde_json::from_str::<Vec<String>>(s).map(|v| v.len()).unwrap_or(0);
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, Option<String>, String, String, String, String, Option<String>)> = conn
        .prepare(
            "SELECT title, started_on, ended_on, stages, ties_held, ties_broke, ties_new, what_changes FROM stress_event
             WHERE deleted = 0 AND title LIKE 'Emergency:%' ORDER BY started_on DESC, created_at DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<Result<_, _>>()?;
    let arcs = rows
        .into_iter()
        .map(|(title, started_on, ended_on, stages, h, b, n, what_changes)| {
            // The one in progress keeps its stages in the emergency state until it ends.
            let raw: Vec<(String, String)> =
                if ended_on.is_none() && st.active { st.stages.clone() } else { serde_json::from_str(&stages).unwrap_or_default() };
            Arc {
                title: title.trim_start_matches("Emergency: ").to_string(),
                stages: raw.into_iter().map(|(k, at)| (crate::emergency::stage_label(&k).to_string(), at)).collect(),
                ties_held: list(&h),
                ties_broke: list(&b),
                ties_new: list(&n),
                started_on,
                ended_on,
                what_changes,
            }
        })
        .collect();
    Ok(Network {
        stages: crate::emergency::STAGES.iter().map(|(k, l, w)| Stage { key: k.to_string(), label: l.to_string(), what: w.to_string() }).collect(),
        current_stage: crate::emergency::current_stage(&st).to_string(),
        arcs,
        single_points,
        bridges,
        without_top,
        ties,
        balance,
        succession: Succession { order, warning },
        repairs,
        drills,
        contacts: outside.len(),
        trajectory: trajectory(conn)?,
    })
}
