//! Kids' mode (spec: "Kids' view"; Phase 10, author's decisions of 2026-12-02).
//!
//! Opened from the sidebar's Kids' corner button (author, 2026-12-02: one screen for all
//! the children, taking over the whole window). Every household member under 14 (the age
//! where the author's "transitional adult" begins) has a column of their own chores and
//! skills, in large tiles with drawn pictures. A child can mark one of their chores done
//! and say they practiced a skill; nothing else can be changed. Leaving needs the PIN.
//!
//! While kids' mode is on, the backend refuses every other command (commands::with_db),
//! so reloading the window or a stray shortcut cannot reach the full app. Weapons,
//! chemicals and medicine never appear: chores show their name only (never what they
//! use up), and skills in Security and Protection, or about firearms, are left out.

use crate::household::relations::HOUSEHOLD;
use crate::inventory::{parse_date, InvError};
use crate::knowledge::practice::{self, PracticeInput};
use crate::rhythm::tasks::{self, RunInput};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// Kids' mode is for household members younger than this.
pub const UNDER: i32 = 14;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chore {
    pub id: String,
    pub name: String,
    /// meal, maintenance, project, drill or routine: picks the picture.
    pub kind: String,
    pub due: bool,
    pub overdue: bool,
    pub done_today: bool,
    pub next_due: Option<String>,
    pub every_days: Option<i64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KidSkill {
    pub skill: String,
    pub family: Option<String>,
    /// 1 Novice .. 4 Can teach.
    pub level: i64,
    pub level_name: String,
    pub last_practiced: Option<String>,
    pub practiced_today: bool,
    /// What it is, and a first step to try (data/reference/skill-notes.json).
    pub about: Option<String>,
    pub start: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KidsPage {
    pub person_id: String,
    pub name: String,
    pub age: i32,
    pub chores: Vec<Chore>,
    pub skills: Vec<KidSkill>,
}

/// A skill a child's page never shows: weapons and protection.
pub fn hidden_skill(name: &str, family: Option<&str>) -> bool {
    let n = name.to_lowercase();
    family == Some("Security and Protection")
        || ["firearm", "gun", "rifle", "pistol", "shotgun", "ammunition", "reloading", "shooting", "explosive"].iter().any(|w| n.contains(w))
}

/// The child's name and age, or why kids' mode is not for them.
pub fn check_child(conn: &Connection, person_id: &str, today: &str) -> Result<(String, i32), InvError> {
    let t = parse_date(today)?;
    let row: Option<(String, Option<String>, String)> = conn
        .query_row(
            "SELECT name, birth_date, circle_id FROM person WHERE id = ?1 AND deleted = 0
               AND id NOT IN (SELECT person_id FROM person_death)",
            [person_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (name, birth, circle) = row.ok_or_else(|| bad("That person is not in the household."))?;
    if circle != HOUSEHOLD {
        return Err(bad("Kids' mode is for children in this household."));
    }
    let birth = birth.ok_or_else(|| bad(&format!("Add {name}'s birth date on the Household page first: kids' mode is for children under {UNDER}.")))?;
    let age = crate::profile::age_years(parse_date(&birth)?, t);
    if age >= UNDER {
        return Err(bad(&format!("Kids' mode is for children under {UNDER}. {name} is {age}.")));
    }
    Ok((name, age))
}

/// The household's children under 14 (with a birth date, living), oldest first.
pub fn children(conn: &Connection, today: &str) -> Result<Vec<String>, InvError> {
    let ids: Vec<String> = conn
        .prepare(
            "SELECT id FROM person WHERE deleted = 0 AND circle_id = ?1 AND birth_date IS NOT NULL
               AND id NOT IN (SELECT person_id FROM person_death) ORDER BY birth_date, name",
        )?
        .query_map([HOUSEHOLD], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids.into_iter().filter(|id| check_child(conn, id, today).is_ok()).collect())
}

/// Every child's page, oldest first: the kids' screen shows them side by side.
pub fn pages(conn: &Connection, today: &str) -> Result<Vec<KidsPage>, InvError> {
    children(conn, today)?.iter().map(|id| page(conn, id, today)).collect()
}

pub fn page(conn: &Connection, person_id: &str, today: &str) -> Result<KidsPage, InvError> {
    let (name, age) = check_child(conn, person_id, today)?;
    let mut chores: Vec<Chore> = tasks::tasks(conn, today)?
        .into_iter()
        .filter(|t| t.person_ids.iter().any(|p| p == person_id))
        .map(|t| {
            let done_today = t.last_run.as_deref() == Some(today);
            Chore { id: t.id, name: t.name, kind: t.kind, due: t.due && !done_today, overdue: t.overdue && !done_today, done_today, next_due: t.next_due, every_days: t.every_days }
        })
        .collect();
    // Late first, then due today, then the rest; done ones last.
    chores.sort_by_key(|c| (c.done_today, !c.overdue, !c.due, c.name.to_lowercase()));

    let rows: Vec<(String, i64, Option<String>)> = conn
        .prepare(
            "SELECT s.name, ps.level, ps.last_practiced FROM person_skill ps JOIN skill s ON s.id = ps.skill_id
             WHERE ps.person_id = ?1 AND ps.deleted = 0 ORDER BY s.name",
        )?
        .query_map([person_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let skills = rows
        .into_iter()
        .filter_map(|(skill, level, last)| {
            let lib = crate::library::find(&skill);
            let family = lib.as_ref().map(|e| e.family.clone());
            if hidden_skill(&skill, family.as_deref()) {
                return None;
            }
            Some(KidSkill {
                practiced_today: last.as_deref() == Some(today),
                level_name: crate::planning::level_name(level).to_string(),
                about: lib.as_ref().and_then(|e| e.about.clone()),
                start: lib.as_ref().and_then(|e| e.start.clone()),
                skill,
                family,
                level,
                last_practiced: last,
            })
        })
        .collect();
    Ok(KidsPage { person_id: person_id.into(), name, age, chores, skills })
}

/// The child marks one of their own chores done. It runs the task as planned; a
/// grown-up corrects amounts later on the Tasks page if needed.
pub fn chore_done(conn: &Connection, person_id: &str, task_id: &str, today: &str) -> Result<(), InvError> {
    let (name, _) = check_child(conn, person_id, today)?;
    let people: Option<String> = conn.query_row("SELECT person_ids FROM task_template WHERE id = ?1 AND deleted = 0", [task_id], |r| r.get(0)).optional()?;
    let mine = people.and_then(|p| serde_json::from_str::<Vec<String>>(&p).ok()).is_some_and(|p| p.iter().any(|x| x == person_id));
    if !mine {
        return Err(bad("That chore is not on this page."));
    }
    let done: i64 = conn.query_row("SELECT count(*) FROM task_run WHERE task_id = ?1 AND run_on = ?2 AND deleted = 0", params![task_id, today], |r| r.get(0))?;
    if done > 0 {
        return Err(bad("Already done today. Well done!"));
    }
    let run = RunInput { run_on: today.into(), notes: Some(format!("Done by {name} (kids' mode)")), ..Default::default() };
    tasks::run_task(conn, task_id, &run).map_err(|e| match e {
        InvError::Invalid(m) if m.starts_with("Only ") => bad("Ask a grown-up: something this chore uses has run out."),
        other => other,
    })?;
    Ok(())
}

/// The child says they practiced one of their skills today.
pub fn practiced(conn: &Connection, person_id: &str, skill: &str, today: &str) -> Result<(), InvError> {
    check_child(conn, person_id, today)?;
    let held: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM person_skill ps JOIN skill s ON s.id = ps.skill_id WHERE ps.person_id = ?1 AND s.name = ?2 AND ps.deleted = 0",
            params![person_id, skill],
            |r| r.get(0),
        )
        .optional()?;
    let lib = crate::library::find(skill);
    if held.is_none() || hidden_skill(skill, lib.as_ref().map(|e| e.family.as_str())) {
        return Err(bad("That skill is not on this page."));
    }
    practice::log_practice(
        conn,
        &PracticeInput { person_id: person_id.into(), skill: skill.into(), practiced_on: today.into(), notes: Some("Said in kids' mode".into()), ..Default::default() },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
