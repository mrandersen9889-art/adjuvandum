//! Practice logs and sign-offs (spec: Reference library, "Teaching").
//!
//! Each skill links to its guides, and a guide can carry a hands-on practice
//! checklist. A practice session records which checklist steps were done. A
//! household member who holds the skill at "Can teach" (level 4) can then sign
//! the session off, and the sign-off moves the learner up one level (Novice →
//! Practiced → Proficient → Can teach). A sign-off needs every checklist step
//! done, and nobody can sign off their own practice.

use crate::db::{self, new_id, now_iso, DbError};
use crate::inventory::{parse_date, InvError};
use crate::planning;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

pub const CAN_TEACH: i64 = 4;

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PracticeInput {
    pub person_id: String,
    pub skill: String,
    pub guide_id: Option<String>,
    pub practiced_on: String,
    pub minutes: Option<i64>,
    pub steps_done: Vec<String>,
    pub notes: Option<String>,
}

fn level_of(conn: &Connection, person_id: &str, skill_id: &str) -> Result<Option<(String, i64)>, DbError> {
    Ok(conn
        .query_row(
            "SELECT id, level FROM person_skill WHERE person_id = ?1 AND skill_id = ?2 AND deleted = 0",
            params![person_id, skill_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Record a practice session. Someone practicing a skill they haven't listed
/// is added at Novice, and the skill's "last practiced" date moves forward.
pub fn log_practice(conn: &Connection, p: &PracticeInput) -> Result<String, InvError> {
    parse_date(&p.practiced_on)?;
    if !crate::links::exists(conn, "person", &p.person_id)? {
        return Err(bad("Choose who practiced."));
    }
    if p.minutes.is_some_and(|m| m < 0) {
        return Err(bad("Minutes can't be negative."));
    }
    if let Some(g) = &p.guide_id {
        let ok: i64 = conn.query_row("SELECT count(*) FROM guide WHERE id = ?1 AND deleted = 0", [g], |r| r.get(0))?;
        if ok == 0 {
            return Err(bad("That guide no longer exists."));
        }
    }
    let tx = db::Atomic::begin(conn)?;
    let lib = crate::library::find(&p.skill);
    let skill_name = lib.as_ref().map(|e| e.name.clone()).unwrap_or_else(|| p.skill.trim().to_string());
    let skill_id = planning::skill_id(&tx, &skill_name, lib.as_ref().map(|e| e.maslow_tier), lib.as_ref().and_then(|e| e.need.as_deref()))?;
    let now = now_iso();
    match level_of(&tx, &p.person_id, &skill_id)? {
        Some((ps, _)) => {
            tx.execute(
                "UPDATE person_skill SET last_practiced = max(COALESCE(last_practiced, ''), ?2), modified_at = ?3 WHERE id = ?1",
                params![ps, p.practiced_on, now],
            )?;
        }
        None => {
            tx.execute(
                "INSERT INTO person_skill (id, person_id, skill_id, level, last_practiced, created_at, modified_at) VALUES (?1,?2,?3,1,?4,?5,?5)",
                params![new_id(), p.person_id, skill_id, p.practiced_on, now],
            )?;
        }
    }
    let id = new_id();
    let steps: Vec<&str> = p.steps_done.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    tx.execute(
        "INSERT INTO practice_log (id, person_id, skill_id, guide_id, practiced_on, minutes, steps_done, notes, created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
        params![id, p.person_id, skill_id, p.guide_id, p.practiced_on, p.minutes, serde_json::to_string(&steps).unwrap(), p.notes, now],
    )?;
    let who: String = tx.query_row("SELECT name FROM person WHERE id = ?1", [&p.person_id], |r| r.get(0))?;
    db::log_change(&tx, "practice_log", Some(&id), "created", &format!("{who} practiced {skill_name} ({})", p.practiced_on))?;
    tx.commit()?;
    Ok(id)
}

/// A "Can teach" household member signs a practice session off. The learner
/// moves up one level. Returns the learner's new level.
pub fn sign_off(conn: &Connection, log_id: &str, signer_id: &str, today: &str) -> Result<i64, InvError> {
    let (person_id, skill_id, guide_id, steps, signed): (String, String, Option<String>, String, Option<String>) = conn
        .query_row(
            "SELECT person_id, skill_id, guide_id, steps_done, signed_off_by FROM practice_log WHERE id = ?1 AND deleted = 0",
            [log_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| bad("That practice session no longer exists."))?;
    if signed.is_some() {
        return Err(bad("This session is already signed off."));
    }
    if signer_id == person_id {
        return Err(bad("Someone else has to sign off your practice."));
    }
    let skill: String = conn.query_row("SELECT name FROM skill WHERE id = ?1", [&skill_id], |r| r.get(0))?;
    match level_of(conn, signer_id, &skill_id)? {
        Some((_, l)) if l >= CAN_TEACH => {}
        _ => return Err(bad(&format!("Only someone at \"Can teach\" in {skill} can sign this off."))),
    }
    if let Some(g) = guide_id {
        let checklist: String = conn.query_row("SELECT practice_checklist FROM guide WHERE id = ?1", [&g], |r| r.get(0))?;
        let checklist: Vec<String> = serde_json::from_str(&checklist).unwrap_or_default();
        let done: Vec<String> = serde_json::from_str(&steps).unwrap_or_default();
        let left: Vec<&String> = checklist.iter().filter(|c| !done.contains(c)).collect();
        if !left.is_empty() {
            return Err(bad(&format!("Not every practice step is done yet: {}.", left.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("; "))));
        }
    }
    let (ps, before) = level_of(conn, &person_id, &skill_id)?.ok_or_else(|| bad("The learner no longer has this skill listed."))?;
    let after = (before + 1).min(CAN_TEACH);
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE person_skill SET level = ?2, modified_at = ?3 WHERE id = ?1", params![ps, after, now])?;
    tx.execute(
        "UPDATE practice_log SET signed_off_by = ?2, signed_off_at = ?3, level_before = ?4, level_after = ?5, modified_at = ?6 WHERE id = ?1",
        params![log_id, signer_id, today, before, after, now],
    )?;
    let names: (String, String) = tx.query_row(
        "SELECT (SELECT name FROM person WHERE id = ?1), (SELECT name FROM person WHERE id = ?2)",
        params![person_id, signer_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let lv = planning::level_name;
    db::log_change(
        &tx,
        "practice_log",
        Some(log_id),
        "signed_off",
        &format!("{} signed off {} in {skill}: {} → {}", names.1, names.0, lv(before), lv(after)),
    )?;
    tx.commit()?;
    Ok(after)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeRow {
    pub id: String,
    pub person_id: String,
    pub person: String,
    pub skill: String,
    pub guide_id: Option<String>,
    pub guide: Option<String>,
    pub practiced_on: String,
    pub minutes: Option<i64>,
    pub steps_done: Vec<String>,
    /// The guide's whole checklist, to show what's left.
    pub checklist: Vec<String>,
    pub notes: Option<String>,
    pub signed_off_by: Option<String>,
    pub signed_off_at: Option<String>,
    pub level_before: Option<i64>,
    pub level_after: Option<i64>,
    pub recorded_at: String,
}

pub fn logs(conn: &Connection) -> Result<Vec<PracticeRow>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT l.id, l.person_id, p.name, s.name, l.guide_id, g.title, l.practiced_on, l.minutes, l.steps_done, g.practice_checklist,
           l.notes, sp.name, l.signed_off_at, l.level_before, l.level_after, l.created_at
         FROM practice_log l JOIN person p ON p.id = l.person_id JOIN skill s ON s.id = l.skill_id
         LEFT JOIN guide g ON g.id = l.guide_id LEFT JOIN person sp ON sp.id = l.signed_off_by
         WHERE l.deleted = 0 AND p.deleted = 0 ORDER BY l.practiced_on DESC, l.created_at DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PracticeRow {
                id: r.get(0)?,
                person_id: r.get(1)?,
                person: r.get(2)?,
                skill: r.get(3)?,
                guide_id: r.get(4)?,
                guide: r.get(5)?,
                practiced_on: r.get(6)?,
                minutes: r.get(7)?,
                steps_done: serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default(),
                checklist: r.get::<_, Option<String>>(9)?.and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default(),
                notes: r.get(10)?,
                signed_off_by: r.get(11)?,
                signed_off_at: r.get(12)?,
                level_before: r.get(13)?,
                level_after: r.get(14)?,
                recorded_at: r.get(15)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn delete_log(conn: &Connection, id: &str) -> Result<(), InvError> {
    let n = conn.execute(
        "UPDATE practice_log SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0 AND signed_off_by IS NULL",
        params![id, now_iso()],
    )?;
    if n == 0 {
        return Err(bad("A signed-off session is part of the record and can't be removed."));
    }
    db::log_change(conn, "practice_log", Some(id), "deleted", "Practice session removed")?;
    Ok(())
}
