//! Library › Skills and roles (author, 2026-11-30): a short page for each survival role, like a job
//! description, with the ladder from a beginner's step up to teaching others.
//!
//! ```text
//!  roles.json        what the role is, who can take it, its goals and routine tasks
//!  role-paths.json   four steps, one per skill level (Novice, Practiced, Proficient, Can teach):
//!                    a title, what is expected, and the skills it calls for
//!  person_skill      who holds each skill, at what level ─► who has reached each step, and next
//!  guide (Library)   books and guides on the role's skill families ─► what to read
//! ```

use super::{book, Role};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct PathFile {
    levels: Vec<String>,
    paths: HashMap<String, Vec<(String, String, Vec<String>)>>,
}

fn paths() -> &'static PathFile {
    static P: OnceLock<PathFile> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str(include_str!("../../../data/reference/role-paths.json")).expect("role-paths.json"))
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepSkill {
    pub name: String,
    /// Household members who hold it at this step's level or better.
    pub holders: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// 1 to 4: Novice, Practiced, Proficient, Can teach.
    pub level: u8,
    pub level_name: String,
    pub title: String,
    pub expected: String,
    pub skills: Vec<StepSkill>,
    /// Household members who hold every skill of this step at its level.
    pub reached_by: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Taker {
    pub name: String,
    /// The highest step reached, if any, and the title of the next one.
    pub step: Option<String>,
    pub next: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub id: String,
    pub title: String,
    pub kind: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RolePage {
    pub key: String,
    pub name: String,
    pub what: String,
    pub families: Vec<String>,
    pub min_age: u8,
    pub physical: String,
    /// The settings it is needed in, by name (Inconvenience … Starting over).
    pub settings: Vec<String>,
    pub goals: Vec<String>,
    pub tasks: Vec<String>,
    pub steps: Vec<Step>,
    pub taken_by: Vec<Taker>,
    pub reading: Vec<Reading>,
}

/// person name → skill name (lower case) → level, for the household (missing people left out).
fn levels(conn: &Connection) -> Result<HashMap<String, HashMap<String, i64>>, InvError> {
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT p.name, s.name, ps.level FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 AND p.circle_id = ?1 AND p.missing_since IS NULL",
    )?;
    let rows = st.query_map([HOUSEHOLD], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
    for row in rows {
        let (p, s, l) = row?;
        out.entry(p).or_default().insert(s.to_lowercase(), l);
    }
    Ok(out)
}

fn reading(conn: &Connection) -> Result<Vec<(String, String, String, Vec<String>)>, InvError> {
    let rows: Vec<(String, String, String, String)> = conn
        .prepare("SELECT id, title, kind, families FROM guide WHERE deleted = 0 AND families IS NOT NULL AND families != '[]' ORDER BY kind DESC, title")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows.into_iter().map(|(id, t, k, f)| (id, t, k, serde_json::from_str(&f).unwrap_or_default())).collect())
}

fn page(role: &Role, held: &HashMap<String, HashMap<String, i64>>, takers: &[String], books: &[(String, String, String, Vec<String>)]) -> RolePage {
    let p = paths();
    let names = |f: &dyn Fn(&HashMap<String, i64>) -> bool| -> Vec<String> {
        let mut v: Vec<String> = held.iter().filter(|(_, s)| f(s)).map(|(n, _)| n.clone()).collect();
        v.sort();
        v
    };
    let steps: Vec<Step> = p
        .paths
        .get(&role.key)
        .map(|steps| {
            steps
                .iter()
                .enumerate()
                .map(|(i, (title, expected, skills))| {
                    let level = (i + 1) as i64;
                    let has = |s: &HashMap<String, i64>, k: &str| s.get(&k.to_lowercase()).is_some_and(|l| *l >= level);
                    Step {
                        level: level as u8,
                        level_name: p.levels.get(i).cloned().unwrap_or_default(),
                        title: title.clone(),
                        expected: expected.clone(),
                        skills: skills.iter().map(|k| StepSkill { name: k.clone(), holders: names(&|s| has(s, k)) }).collect(),
                        reached_by: names(&|s| skills.iter().all(|k| has(s, k))),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let taken_by = takers
        .iter()
        .map(|t| {
            let top = steps.iter().rposition(|s| s.reached_by.contains(t));
            Taker {
                name: t.clone(),
                step: top.map(|i| steps[i].title.clone()),
                next: steps.get(top.map_or(0, |i| i + 1)).map(|s| s.title.clone()),
            }
        })
        .collect();
    RolePage {
        key: role.key.clone(),
        name: role.name.clone(),
        what: role.what.clone(),
        families: role.families.clone(),
        min_age: role.min_age,
        physical: role.physical.clone(),
        settings: book().rungs.iter().filter(|r| role.rungs.contains(&r.n)).map(|r| r.name.clone()).collect(),
        goals: role.goals.clone(),
        tasks: role.tasks.iter().map(|t| t.name.clone()).collect(),
        steps,
        taken_by,
        reading: books.iter().filter(|b| b.3.iter().any(|f| role.families.contains(f))).take(4).map(|b| Reading { id: b.0.clone(), title: b.1.clone(), kind: b.2.clone() }).collect(),
    }
}

pub fn pages(conn: &Connection) -> Result<Vec<RolePage>, InvError> {
    let held = levels(conn)?;
    let books = reading(conn)?;
    let mut takers: HashMap<String, Vec<String>> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT r.role_key, p.name FROM person_role r JOIN person p ON p.id = r.person_id WHERE r.deleted = 0 AND p.deleted = 0 AND p.circle_id = ?1 ORDER BY p.name",
    )?;
    for row in st.query_map([HOUSEHOLD], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, n) = row?;
        takers.entry(k).or_default().push(n);
    }
    Ok(book().roles.iter().map(|r| page(r, &held, takers.get(&r.key).map(Vec::as_slice).unwrap_or(&[]), &books)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every role has four steps, and every skill a step names is in the skills library.
    #[test]
    fn every_role_has_a_four_step_ladder_of_real_skills() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../data/reference/skills.json")).unwrap();
        let known: std::collections::HashSet<String> = file["families"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|f| f["entries"].as_array().unwrap().iter().map(|e| e[0].as_str().unwrap().to_string()))
            .collect();
        for r in &book().roles {
            let steps = paths().paths.get(&r.key).unwrap_or_else(|| panic!("no ladder for {}", r.key));
            assert_eq!(steps.len(), 4, "{}", r.key);
            for (title, expected, skills) in steps {
                assert!(!title.is_empty() && !expected.is_empty() && !skills.is_empty(), "{}", r.key);
                for s in skills {
                    assert!(known.contains(s), "{}: \"{s}\" is not in skills.json", r.key);
                }
            }
        }
        assert_eq!(paths().levels, ["Novice", "Practiced", "Proficient", "Can teach"]);
    }

    /// A person's step on the ladder follows the skills they actually hold.
    #[test]
    fn a_page_shows_who_has_reached_each_step_and_what_is_next() {
        let held: HashMap<String, HashMap<String, i64>> = HashMap::from([
            ("Mary".to_string(), HashMap::from([("water storage and rotation".to_string(), 2), ("water purification".to_string(), 2)])),
            ("John".to_string(), HashMap::from([("water purification".to_string(), 1)])),
        ]);
        let role = super::super::role("water").unwrap();
        let p = page(role, &held, &["Mary".to_string(), "John".to_string()], &[]);
        assert_eq!(p.steps[0].title, "Water helper");
        assert_eq!(p.steps[0].reached_by, ["Mary"]);
        assert_eq!(p.steps[0].skills[1].holders, ["John", "Mary"], "water purification at Novice or better");
        let mary = p.taken_by.iter().find(|t| t.name == "Mary").unwrap();
        assert_eq!((mary.step.as_deref(), mary.next.as_deref()), (Some("Water helper"), Some("Water keeper")));
        let john = p.taken_by.iter().find(|t| t.name == "John").unwrap();
        assert_eq!((john.step.as_deref(), john.next.as_deref()), (None, Some("Water helper")));
        assert!(p.settings.len() >= 3 && p.min_age == 6);
    }
}
