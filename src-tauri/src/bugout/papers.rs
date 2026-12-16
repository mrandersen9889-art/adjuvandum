//! Documents and cash (user, 2026-11-21): the app can't see inside a document pouch,
//! so the household checks it by hand. This keeps the date of the last check and says
//! when the next is due, so the prompt stays in view during prep. Twice a year, with
//! the clock-change reviews (data/reference/seasonal.json).

use crate::db::{self, now_iso};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// Days between checks: twice a year, like the drills and the clock-change reviews.
pub const EVERY_DAYS: i64 = 182;

/// What to check, after Ready.gov Build A Kit ("important family documents such as copies
/// of insurance policies, identification and bank account records ... in a waterproof,
/// portable container"; "cash"). Lines marked draft have no agency source.
pub const CHECKLIST: &[&str] = &[
    "IDs for each person (copies of driver's licenses, passports)",
    "Insurance policies and bank account records",
    "Cash in small bills",
    "Birth, marriage and baptismal certificates; deeds and titles (draft)",
    "Medical records, the prescription list and the allergy list (draft)",
    "All of it in a waterproof, portable pouch, with an encrypted copy on a USB drive (draft)",
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Papers {
    pub checked_on: Option<String>,
    pub due_on: Option<String>,
    /// Never checked, or the next check date has come.
    pub due: bool,
    pub checklist: Vec<String>,
}

const KEY: &str = "papers_checked_on";

pub fn status(conn: &Connection, today: &str) -> Result<Papers, InvError> {
    let checked_on: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [KEY], |r| r.get(0)).optional()?;
    let due_on = checked_on.as_deref().and_then(|d| parse_date(d).ok()).map(|d| (d + time::Duration::days(EVERY_DAYS)).to_string());
    let due = due_on.as_deref().is_none_or(|d| d <= today);
    Ok(Papers { checked_on, due_on, due, checklist: CHECKLIST.iter().map(|s| s.to_string()).collect() })
}

pub fn mark_checked(conn: &Connection, today: &str) -> Result<(), InvError> {
    parse_date(today)?;
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![KEY, today, now_iso()],
    )?;
    db::log_change(conn, "settings", None, "updated", "Documents and cash checked")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    #[test]
    fn documents_and_cash_are_due_until_checked_then_again_in_half_a_year() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let p = status(&c, "2026-11-21").unwrap();
        assert!(p.due && p.checked_on.is_none());
        mark_checked(&c, "2026-11-21").unwrap();
        let p = status(&c, "2026-12-01").unwrap();
        assert!(!p.due);
        assert_eq!(p.due_on.as_deref(), Some("2027-05-22"));
        assert!(status(&c, "2027-05-22").unwrap().due);
    }
}
