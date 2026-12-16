//! Stale ties count as unsure (user decision 2026-11-24): "assume the worst".
//!
//! The household's rating ("would they show up?": yes, likely, unsure, no) is
//! kept as entered. What the app COUNTS is the effective rating:
//!
//! ```text
//! rating yes/likely ─┬─ confirmed or helped within 365 days ──► counts as entered
//!                    └─ neither (or known only through someone,
//!                       never confirmed, never helped) ─────────► counts as "unsure"
//! rating unsure/no/none ───────────────────────────────────────► counts as entered
//! ```
//!
//! Confirmed: the household saved the rating on a contact it entered directly
//! (that means they talked), or pressed "Reconfirmed" (needed for someone known
//! only through another contact, `met_through`). Help given or received in the
//! year is a real test and counts too. Every figure that asks "would they show
//! up?" uses `effective`: the network reports, the bridges and top-3 test, the
//! calling order, the Social Map, Hunker-Down help and the opening window.

use crate::db::{self, now_iso};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection};
use std::collections::HashMap;
use time::Duration;

/// A confirmation or a help exchange keeps a tie fresh this long.
pub const STALE_DAYS: i64 = 365;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustState {
    /// As the household entered it.
    pub stored: Option<String>,
    /// What every figure counts.
    pub effective: Option<String>,
    /// The stored yes/likely is not counted until reconfirmed.
    pub stale: bool,
    pub confirmed_on: Option<String>,
    pub last_help: Option<String>,
    /// Why it counts as unsure, in a sentence.
    pub note: Option<String>,
}

pub fn effective(stored: Option<&str>, indirect: bool, confirmed_on: Option<&str>, last_help: Option<&str>, today: &str) -> TrustState {
    let cutoff = parse_date(today).map(|t| (t - Duration::days(STALE_DAYS)).to_string()).unwrap_or_default();
    let fresh = |d: Option<&str>| d.is_some_and(|d| d > cutoff.as_str());
    let trusted = matches!(stored, Some("yes" | "likely"));
    let stale = trusted && !fresh(confirmed_on) && !fresh(last_help);
    let note = stale.then(|| {
        if indirect && confirmed_on.is_none() && last_help.is_none() {
            "Known only through someone else: counts as unsure until you confirm it with them.".to_string()
        } else {
            let last = [confirmed_on, last_help].into_iter().flatten().max();
            match last {
                Some(d) => format!("Not confirmed or tested since {d}: counts as unsure until you reconfirm with them."),
                None => "Never confirmed or tested: counts as unsure until you reconfirm with them.".to_string(),
            }
        }
    });
    TrustState {
        stored: stored.map(String::from),
        effective: if stale { Some("unsure".into()) } else { stored.map(String::from) },
        stale,
        confirmed_on: confirmed_on.map(String::from),
        last_help: last_help.map(String::from),
        note,
    }
}

/// Every living person's trust state, by id (household members have no rating).
pub fn states(conn: &Connection, today: &str) -> Result<HashMap<String, TrustState>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.trust, p.met_through IS NOT NULL, p.trust_confirmed_on,
                (SELECT max(h.on_date) FROM help_log h WHERE h.person_id = p.id AND h.deleted = 0)
         FROM person p WHERE p.deleted = 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, bool>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (id, trust, indirect, confirmed, help) = row?;
        out.insert(id, effective(trust.as_deref(), indirect, confirmed.as_deref(), help.as_deref(), today));
    }
    Ok(out)
}

/// One person's state.
pub fn state(conn: &Connection, id: &str, today: &str) -> Result<TrustState, InvError> {
    Ok(states(conn, today)?.remove(id).unwrap_or_else(|| effective(None, false, None, None, today)))
}

/// The effective rating of one person, for code that has the states map.
pub fn counted<'a>(states: &'a HashMap<String, TrustState>, id: &str) -> Option<&'a str> {
    states.get(id).and_then(|s| s.effective.as_deref())
}

/// "We talked with them and the rating still holds": resets the year.
pub fn reconfirm(conn: &Connection, id: &str, today: &str) -> Result<(), InvError> {
    parse_date(today)?;
    let n = conn.execute(
        "UPDATE person SET trust_confirmed_on = ?2, modified_at = ?3 WHERE id = ?1 AND deleted = 0 AND circle_id != ?4",
        params![id, today, now_iso(), crate::household::relations::HOUSEHOLD],
    )?;
    if n == 0 {
        return Err(InvError::Invalid("That contact is no longer listed.".into()));
    }
    db::log_change(conn, "person", Some(id), "saved", "Trust reconfirmed with them")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "2026-11-24";

    #[test]
    fn a_year_without_confirmation_or_help_counts_as_unsure() {
        let fresh = effective(Some("yes"), false, Some("2026-06-01"), None, T);
        assert_eq!((fresh.effective.as_deref(), fresh.stale), (Some("yes"), false));
        let helped = effective(Some("likely"), false, Some("2024-01-01"), Some("2026-10-01"), T);
        assert_eq!(helped.effective.as_deref(), Some("likely"));
        let old = effective(Some("yes"), false, Some("2025-11-01"), Some("2025-06-01"), T);
        assert_eq!((old.effective.as_deref(), old.stale), (Some("unsure"), true));
        assert!(old.note.unwrap().contains("since 2025-11-01"));
        // Known only through someone: unsure until confirmed or tested.
        let indirect = effective(Some("yes"), true, None, None, T);
        assert_eq!(indirect.effective.as_deref(), Some("unsure"));
        assert!(indirect.note.unwrap().starts_with("Known only through"));
        // Unsure, no and unrated are never raised or lowered.
        assert_eq!(effective(Some("no"), false, None, None, T).effective.as_deref(), Some("no"));
        assert_eq!(effective(None, false, None, None, T).effective, None);
    }
}
