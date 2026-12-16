//! Judgments and thresholds (batch A). Every line the app draws ("too few
//! backups", "too many chiefs", "one person holds too much") is listed here
//! with where it comes from. The ones marked editable can be changed in
//! Settings › Thresholds; the rest are fixed judgments or decided rules that
//! the household can ask to have changed.
//!
//! ```text
//! household_setting 'threshold_<key>' ──► value (else the default)
//! ```

use crate::db::{self, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Threshold {
    pub key: String,
    pub name: String,
    pub value: f64,
    pub default: f64,
    pub unit: String,
    /// Where it is used.
    pub used_in: String,
    /// Why this value: the source or the reasoning.
    pub why: String,
    /// Changeable in Settings › Thresholds.
    pub editable: bool,
    pub min: f64,
    pub max: f64,
}

/// (key, name, default, unit, used in, why, editable, min, max)
type Spec = (&'static str, &'static str, f64, &'static str, &'static str, &'static str, bool, f64, f64);

pub const SPECS: &[Spec] = &[
    (
        "vital_backups",
        "Backups for a vital duty or need",
        2.0,
        "backups",
        "Redundancies; Too Many Chiefs",
        "Optimal redundancy: at least one backup, more for what is more vital. Vital duties are getting the children, medicine and first aid, and communications; vital needs are water, heat and medicine.",
        true,
        1.0,
        5.0,
    ),
    ("other_backups", "Backups for any other duty or need", 1.0, "backups", "Redundancies", "At least one backup for everything: if the one person or the one way fails, something is left.", true, 0.0, 5.0),
    (
        "people_per_lead",
        "People for each person in charge",
        3.0,
        "people",
        "Too Many Chiefs",
        "About one person in charge for every three people, rounded up. Beyond that, orders cross and nobody knows whose word goes. A judgment, not a study.",
        true,
        1.0,
        10.0,
    ),
    (
        "hero_share",
        "Share of duties one person may hold",
        50.0,
        "%",
        "Network: single points of failure",
        "When one person holds more than half the duties (with three or more duties), the plan leans on them: if they are hurt or away, most of it stops.",
        true,
        20.0,
        100.0,
    ),
    (
        "skill_level",
        "Skill level that counts as able to do it",
        3.0,
        "level (1-4)",
        "Network: single points of failure; In Memory",
        "Proficient (3) or Can teach (4): someone at Novice or Practiced can help, but shouldn't be relied on alone.",
        true,
        2.0,
        4.0,
    ),
    ("reduced_rations", "Reduced rations", 66.7, "% of energy need", "Readiness; Hunker-Down Test", "Decided in the spec: two-thirds of each person's daily energy need. Water is never rationed.", false, 0.0, 0.0),
    ("ei_sealed", "Closed-off network (E-I index)", -0.5, "index", "Network: bonding, bridging and linking", "At -0.5 or lower, almost every tie is inside the household's own circle: little reach outside it when the circle itself is hit (Krackhardt and Stern's E-I index).", false, 0.0, 0.0),
    ("ei_scattered", "Scattered network (E-I index)", 0.5, "index", "Network: bonding, bridging and linking", "At 0.5 or higher with fewer than 2 close ties, the household knows many people but has few it can lean on.", false, 0.0, 0.0),
    ("shifting_burden", "Shifting the burden", 10.0, "purchases in 90 days", "Monthly check-in traps", "Ten or more purchases in 90 days with no skill practiced and no way of producing added: buying is standing in for being able.", false, 0.0, 0.0),
    ("success_share", "Success to the successful", 60.0, "% of $100+ spending", "Monthly check-in traps", "When 60% or more of large spending goes to what is already strong while a tier-1 need is short.", false, 0.0, 0.0),
    ("papers_days", "Documents and cash check", 182.0, "days", "Bug out; reviews", "Twice a year, with the clock changes.", false, 0.0, 0.0),
    ("town_size", "A sizable town", 10000.0, "people", "Towns in reach", "Large enough to have stores, fuel and services; smaller places are shown if nothing larger is in reach (Census 2024 estimates).", false, 0.0, 0.0),
    ("circuity", "Road detour factor", 1.25, "x straight line", "Towns in reach", "Roads run about 1.20 to 1.25 times the straight-line distance in the United States (Ballou and others, 2002); the higher end is used to be safe.", false, 0.0, 0.0),
];

fn key(k: &str) -> String {
    format!("threshold_{k}")
}

/// The value in use: the household's, else the default.
pub fn get(conn: &Connection, k: &str) -> Result<f64, InvError> {
    let spec = SPECS.iter().find(|s| s.0 == k).ok_or_else(|| InvError::Invalid("Unknown threshold.".into()))?;
    if !spec.6 {
        return Ok(spec.2);
    }
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key(k)], |r| r.get(0)).optional()?;
    Ok(v.and_then(|s| s.parse().ok()).unwrap_or(spec.2))
}

pub fn list(conn: &Connection) -> Result<Vec<Threshold>, InvError> {
    SPECS
        .iter()
        .map(|s| {
            Ok(Threshold {
                key: s.0.into(),
                name: s.1.into(),
                value: get(conn, s.0)?,
                default: s.2,
                unit: s.3.into(),
                used_in: s.4.into(),
                why: s.5.into(),
                editable: s.6,
                min: s.7,
                max: s.8,
            })
        })
        .collect()
}

/// Change an editable threshold; None goes back to the default.
pub fn set(conn: &Connection, k: &str, value: Option<f64>) -> Result<(), InvError> {
    let spec = SPECS.iter().find(|s| s.0 == k).ok_or_else(|| InvError::Invalid("Unknown threshold.".into()))?;
    if !spec.6 {
        return Err(InvError::Invalid("That one is fixed: ask for it to be changed.".into()));
    }
    match value {
        None => {
            conn.execute("DELETE FROM household_setting WHERE key = ?1", [key(k)])?;
        }
        Some(v) => {
            if !(spec.7..=spec.8).contains(&v) {
                return Err(InvError::Invalid(format!("{}: choose from {} to {}.", spec.1, spec.7, spec.8)));
            }
            conn.execute(
                "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
                params![key(k), v.to_string(), now_iso()],
            )?;
        }
    }
    db::log_change(conn, "household_setting", None, "saved", &format!("Threshold: {}", spec.1))?;
    Ok(())
}
