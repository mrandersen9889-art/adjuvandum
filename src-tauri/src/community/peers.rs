//! Paired households: pairing in person, the two levels, trust, and what is shared.
//!
//! * **Pairing** needs the other household's card (file now, QR later) AND its six
//!   words, read aloud in person and typed here. A card whose words don't match is refused.
//! * **Community** is every paired household. **Cooperation** is close friends who plan
//!   together, a "most valuable player" standing (intake A1). Moving up needs trust
//!   reconfirmed within the year; the rest (help both ways, practice together) is advice.
//! * **Still close?** Each cooperation is asked twice a year (182 days).
//! * **Trust** is reconfirmed in person once a year, as with contacts (intake D13).
//! * **Shares** go stale at 30 days and are removed at 90 (intake D12): a reason to visit.

use super::{bad, decide, share, CResult};
use crate::db::{self, now_iso};
use crate::inventory::parse_date;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const TRUST_DAYS: i64 = 365;
pub const CLOSE_DAYS: i64 = 182;
pub const STALE_DAYS: i64 = 30;
pub const REMOVE_DAYS: i64 = 90;

fn days_between(from: &str, to: &str) -> i64 {
    match (parse_date(from), parse_date(to)) {
        (Ok(a), Ok(b)) => (b - a).whole_days(),
        _ => 0,
    }
}

fn day(s: &str) -> &str {
    &s[..s.len().min(10)]
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub received_on: String,
    pub made_at: String,
    /// Older than 30 days: exchange again soon.
    pub stale: bool,
    pub days_old: i64,
    pub share: share::Share,
}

/// The advice for moving a household up to Cooperation (intake A1): only trust is required.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopAdvice {
    pub trust_current: bool,
    pub given: usize,
    pub received: usize,
    pub practiced: usize,
    pub ready: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeerView {
    pub id: String,
    pub name: String,
    pub group_name: Option<String>,
    pub fingerprint: Vec<String>,
    pub level: String,
    pub paired_on: String,
    pub trust_confirmed_on: String,
    /// "confirmed", or "unsure" after a year without reconfirming in person.
    pub trust: String,
    pub close_checked_on: Option<String>,
    /// A cooperation not checked for half a year.
    pub close_due: bool,
    pub revoked_on: Option<String>,
    pub last_sent_at: Option<String>,
    pub last_received_at: Option<String>,
    pub shares: Vec<String>,
    pub contacts: Vec<String>,
    pub people: Vec<String>,
    pub received: Option<Received>,
    pub advice: CoopAdvice,
}

pub fn shares(conn: &Connection, peer: &str) -> CResult<Vec<String>> {
    let mut st = conn.prepare("SELECT category FROM community_share WHERE peer_id = ?1 ORDER BY category")?;
    let v = st.query_map([peer], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok(v)
}

fn ids(conn: &Connection, sql: &str, peer: &str) -> CResult<Vec<String>> {
    let mut st = conn.prepare(sql)?;
    let v = st.query_map([peer], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok(v)
}

fn advice(conn: &Connection, peer: &str, trust_on: &str, today: &str) -> CResult<CoopAdvice> {
    let since = parse_date(today).map(|d| (d - time::Duration::days(365)).to_string()).unwrap_or_default();
    let rows = super::ledger::list(conn, Some(peer), today)?;
    let recent = rows.iter().filter(|r| r.on_date.as_str() >= since.as_str());
    let (mut given, mut received, mut practiced) = (0, 0, 0);
    for r in recent {
        if r.kind == "practice" {
            practiced += 1;
        } else if r.direction == "given" {
            given += 1;
        } else {
            received += 1;
        }
    }
    let trust_current = days_between(trust_on, today) <= TRUST_DAYS;
    let mut notes = vec![];
    if !trust_current {
        notes.push("Required: reconfirm trust in person before moving up.".into());
    }
    if given + received < 3 || given == 0 || received == 0 {
        notes.push(format!("Advised: help going both ways, about 3 times in a year (now {given} given, {received} received)."));
    }
    if practiced == 0 {
        notes.push("Advised: practice together at least once: a drill, a skill session, a shared meal from stores.".into());
    }
    notes.push("Practice within your own family first, and then with each family you would stand beside.".into());
    Ok(CoopAdvice { trust_current, given, received, practiced, ready: trust_current && given > 0 && received > 0 && given + received >= 3 && practiced > 0, notes })
}

fn view(conn: &Connection, id: &str, today: &str) -> CResult<PeerView> {
    let row = conn.query_row(
        "SELECT name, group_name, sign_pk, box_pk, level, paired_on, trust_confirmed_on, close_checked_on, revoked_on, last_sent_at, last_received_at
         FROM community_peer WHERE id = ?1",
        [id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Vec<u8>>(2)?,
                r.get::<_, Vec<u8>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<String>>(10)?,
            ))
        },
    )?;
    let (name, group_name, s, b, level, paired_on, trust_on, close_on, revoked_on, sent, got) = row;
    let key = |v: Vec<u8>| -> [u8; 32] { v.try_into().unwrap_or([0u8; 32]) };
    let close_from = close_on.clone().unwrap_or_else(|| paired_on.clone());
    let received = conn
        .query_row("SELECT received_on, made_at, data FROM community_received WHERE peer_id = ?1", [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .optional()?
        .and_then(|(on, made, data)| {
            let days_old = days_between(&on, today);
            serde_json::from_str(&data).ok().map(|share| Received { stale: days_old > STALE_DAYS, days_old, received_on: on, made_at: made, share })
        });
    Ok(PeerView {
        id: id.into(),
        fingerprint: super::identity::fingerprint(&key(s), &key(b)),
        trust: if days_between(&trust_on, today) > TRUST_DAYS { "unsure".into() } else { "confirmed".into() },
        close_due: level == "cooperation" && days_between(&close_from, today) > CLOSE_DAYS,
        shares: shares(conn, id)?,
        contacts: ids(conn, "SELECT person_id FROM community_share_contact WHERE peer_id = ?1", id)?,
        people: ids(conn, "SELECT person_id FROM community_peer_person WHERE peer_id = ?1", id)?,
        advice: advice(conn, id, &trust_on, today)?,
        name,
        group_name,
        level,
        paired_on,
        trust_confirmed_on: trust_on,
        close_checked_on: close_on,
        revoked_on,
        last_sent_at: sent,
        last_received_at: got,
        received,
    })
}

/// Every paired household, cooperations first. Removes shares older than 90 days first.
pub fn list(conn: &Connection, today: &str) -> CResult<Vec<PeerView>> {
    purge(conn, today)?;
    let mut st = conn.prepare("SELECT id FROM community_peer ORDER BY revoked_on IS NOT NULL, level = 'community', name COLLATE NOCASE")?;
    let ids: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    ids.iter().map(|id| view(conn, id, today)).collect()
}

pub fn get(conn: &Connection, id: &str, today: &str) -> CResult<PeerView> {
    view(conn, id, today)
}

/// Remove what was received more than 90 days ago (unless a newer exchange refreshed it).
pub fn purge(conn: &Connection, today: &str) -> CResult<usize> {
    let cutoff = parse_date(today)?.saturating_sub(time::Duration::days(REMOVE_DAYS)).to_string();
    Ok(conn.execute("DELETE FROM community_received WHERE received_on < ?1", [cutoff])?)
}

/// Pair with a household: its card plus its six words, heard in person.
pub fn pair(conn: &Connection, card_text: &str, words: &str, agreed: &[String], today: &str) -> CResult<PeerView> {
    let me = super::identity::require_me(conn)?;
    let c = super::identity::check_card(card_text)?;
    if c.card.id == me.household_id {
        return Err(bad("That is this household's own card."));
    }
    let want = super::identity::fingerprint(&c.sign_pk, &c.box_pk);
    let typed = super::identity::normalize_words(words);
    if typed.len() != 6 {
        return Err(bad("Type all six words the other household reads aloud."));
    }
    if typed != want {
        return Err(bad("Those words do not match this card. Ask them to read their six words again; if they still differ, do not pair: the card may not be theirs."));
    }
    let by = decide::check(conn, today, agreed)?;
    let now = now_iso();
    let existing: Option<Option<String>> = conn.query_row("SELECT revoked_on FROM community_peer WHERE id = ?1", [&c.card.id], |r| r.get(0)).optional()?;
    match existing {
        Some(_) => {
            conn.execute(
                "UPDATE community_peer SET name = ?2, group_name = ?3, sign_pk = ?4, box_pk = ?5, trust_confirmed_on = ?6, revoked_on = NULL, modified_at = ?7 WHERE id = ?1",
                params![c.card.id, c.card.name, c.card.group, c.sign_pk.as_slice(), c.box_pk.as_slice(), today, now],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO community_peer (id, name, sign_pk, box_pk, group_name, paired_on, trust_confirmed_on, created_at, modified_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?6,?7,?7)",
                params![c.card.id, c.card.name, c.sign_pk.as_slice(), c.box_pk.as_slice(), c.card.group, today, now],
            )?;
        }
    }
    db::log_change(conn, "community", Some(&c.card.id), "created", &format!("Paired with {} ({}); agreed by {by}", c.card.name, c.card.id))?;
    view(conn, &c.card.id, today)
}

fn live(conn: &Connection, id: &str) -> CResult<(String, String)> {
    conn.query_row("SELECT name, level FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| bad("That household is not paired, or was revoked."))
}

/// Turn categories on or off for one household, and tick the contacts shared with it.
pub fn set_shares(conn: &Connection, id: &str, categories: &[String], contacts: &[String], agreed: &[String], today: &str) -> CResult<PeerView> {
    let (name, level) = live(conn, id)?;
    for c in categories {
        if !share::valid_category(c) {
            return Err(bad(&format!("Unknown category: {c}")));
        }
    }
    if categories.iter().any(|c| c == "town") && level != "cooperation" {
        return Err(bad("The town is shared only within the fellowship."));
    }
    let by = decide::check(conn, today, agreed)?;
    let tx = db::Atomic::begin(conn)?;
    tx.execute("DELETE FROM community_share WHERE peer_id = ?1", [id])?;
    for c in categories {
        tx.execute("INSERT INTO community_share (peer_id, category) VALUES (?1, ?2)", params![id, c])?;
    }
    tx.execute("DELETE FROM community_share_contact WHERE peer_id = ?1", [id])?;
    if categories.iter().any(|c| c == "contacts") {
        for p in contacts {
            tx.execute("INSERT OR IGNORE INTO community_share_contact (peer_id, person_id) SELECT ?1, id FROM person WHERE id = ?2 AND deleted = 0", params![id, p])?;
        }
    }
    let list = if categories.is_empty() { "nothing".to_string() } else { categories.join(", ") };
    db::log_change(&tx, "community", Some(id), "updated", &format!("Sharing with {name}: {list}; agreed by {by}"))?;
    tx.commit()?;
    view(conn, id, today)
}

/// Move up to Cooperation or back to Community. Up needs trust reconfirmed within the year.
pub fn set_level(conn: &Connection, id: &str, level: &str, agreed: &[String], today: &str) -> CResult<PeerView> {
    let (name, _) = live(conn, id)?;
    if level != "community" && level != "cooperation" {
        return Err(bad("A household is in the village or the fellowship."));
    }
    if level == "cooperation" {
        let trust_on: String = conn.query_row("SELECT trust_confirmed_on FROM community_peer WHERE id = ?1", [id], |r| r.get(0))?;
        if days_between(&trust_on, today) > TRUST_DAYS {
            return Err(bad("Reconfirm trust with them in person first; then they can join your fellowship."));
        }
    }
    let by = decide::check(conn, today, agreed)?;
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE community_peer SET level = ?2, close_checked_on = ?3, modified_at = ?4 WHERE id = ?1", params![id, level, today, now_iso()])?;
    if level == "community" {
        // The town is a cooperation-only share.
        tx.execute("DELETE FROM community_share WHERE peer_id = ?1 AND category = 'town'", [id])?;
    }
    db::log_change(&tx, "community", Some(id), "updated", &format!("{name} is now in our {}; agreed by {by}", if level == "cooperation" { "fellowship" } else { "village" }))?;
    tx.commit()?;
    view(conn, id, today)
}

pub fn reconfirm(conn: &Connection, id: &str, today: &str) -> CResult<PeerView> {
    let (name, _) = live(conn, id)?;
    parse_date(today)?;
    conn.execute("UPDATE community_peer SET trust_confirmed_on = ?2, modified_at = ?3 WHERE id = ?1", params![id, today, now_iso()])?;
    db::log_change(conn, "community", Some(id), "updated", &format!("Trust with {name} reconfirmed in person"))?;
    view(conn, id, today)
}

/// The twice-yearly "still close?" for a cooperation. "No" moves them back to the community.
pub fn close_check(conn: &Connection, id: &str, still_close: bool, agreed: &[String], today: &str) -> CResult<PeerView> {
    if still_close {
        let (name, _) = live(conn, id)?;
        conn.execute("UPDATE community_peer SET close_checked_on = ?2, modified_at = ?3 WHERE id = ?1", params![id, today, now_iso()])?;
        db::log_change(conn, "community", Some(id), "updated", &format!("Still close with {name}"))?;
        view(conn, id, today)
    } else {
        set_level(conn, id, "community", agreed, today)
    }
}

/// Stop sharing with a household at once. Any one of the deciders may do it alone:
/// stopping is a safety step and should never wait.
pub fn revoke(conn: &Connection, id: &str, by: &str, today: &str) -> CResult<PeerView> {
    let (name, _) = live(conn, id)?;
    let d = decide::deciders(conn, today)?;
    let who = d.people.iter().find(|p| p.id == by).ok_or_else(|| bad("Only someone who decides for the household can revoke a pairing."))?;
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE community_peer SET revoked_on = ?2, modified_at = ?3 WHERE id = ?1", params![id, today, now_iso()])?;
    tx.execute("DELETE FROM community_share WHERE peer_id = ?1", [id])?;
    tx.execute("DELETE FROM community_share_contact WHERE peer_id = ?1", [id])?;
    tx.execute("DELETE FROM community_received WHERE peer_id = ?1", [id])?;
    db::log_change(&tx, "community", Some(id), "updated", &format!("Pairing with {name} revoked by {}", who.name))?;
    tx.commit()?;
    view(conn, id, today)
}

/// Link someone in Relationships to a paired household (their gifts then reach the ledger).
pub fn link_person(conn: &Connection, id: &str, person_id: &str, on: bool, today: &str) -> CResult<PeerView> {
    live(conn, id)?;
    if on {
        conn.execute("INSERT OR IGNORE INTO community_peer_person (peer_id, person_id) SELECT ?1, id FROM person WHERE id = ?2 AND deleted = 0", params![id, person_id])?;
    } else {
        conn.execute("DELETE FROM community_peer_person WHERE peer_id = ?1 AND person_id = ?2", params![id, person_id])?;
    }
    view(conn, id, today)
}

/// A share received and opened: keep it, merge the ledger, note the time.
pub fn store_received(conn: &Connection, peer: &str, seq: i64, made: &str, mut s: share::Share, today: &str) -> CResult<()> {
    let ledger = s.ledger.take().unwrap_or_default();
    let acks = s.acks.take().unwrap_or_default();
    let tx = db::Atomic::begin(conn)?;
    super::ledger::merge(&tx, peer, &ledger)?;
    super::ledger::merge_acks(&tx, peer, &acks)?;
    tx.execute(
        "INSERT INTO community_received (peer_id, received_on, made_at, data) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(peer_id) DO UPDATE SET received_on = excluded.received_on, made_at = excluded.made_at, data = excluded.data",
        params![peer, today, made, serde_json::to_string(&s).expect("json")],
    )?;
    tx.execute("UPDATE community_peer SET last_seq = ?2, last_received_at = ?3, name = ?4, group_name = ?5 WHERE id = ?1", params![peer, seq, now_iso(), s.household, s.group])?;
    db::log_change(&tx, "community", Some(peer), "updated", &format!("Received from {} (made {})", s.household, day(made)))?;
    tx.commit()?;
    Ok(())
}

