//! The courier stick: exchange by file, with no network (intake C8).
//!
//! ```text
//!  USB stick or SD card
//!   └─ Adjuvandum courier\
//!        To Jones (ABCD-…) from Smith (K7QM-…).adjx   ← sealed for Jones only
//!        To Brown (…) from Smith (…).adjx              ← sealed for Brown only
//! ```
//!
//! **Send** writes one sealed package for each paired household that has anything
//! turned on. **Receive** opens the packages addressed to this household, refuses
//! anything altered, old, or from a household not paired, removes what it delivered,
//! and leaves the rest for the next stop.

use super::{bad, peers, seal, share, CResult};
use crate::db::now_iso;
use rusqlite::Connection;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "Adjuvandum courier";

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SendResult {
    pub written: Vec<String>,
    /// Paired households with nothing turned on.
    pub nothing_shared: Vec<String>,
    pub folder: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveResult {
    pub accepted: Vec<String>,
    pub refused: Vec<Refusal>,
    /// Packages between other households, left on the stick.
    pub for_others: usize,
    /// Our own packages still waiting on the stick, by the household they are for.
    pub waiting: Vec<String>,
    /// Old copies already received, cleared off the stick.
    pub cleared: usize,
}

fn safe(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | ',') { c } else { '_' }).collect::<String>().trim().to_string()
}

/// Seal this household's share for one paired household.
pub fn package_for(conn: &Connection, peer: &str, today: &str) -> CResult<seal::Package> {
    let me = super::identity::require_me(conn)?;
    let to_box: Vec<u8> = conn
        .query_row("SELECT box_pk FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [peer], |r| r.get(0))
        .map_err(|_| bad("That household is not paired, or was revoked."))?;
    let to_box: [u8; 32] = to_box.try_into().map_err(|_| bad("That pairing is damaged; pair again."))?;
    let made = now_iso();
    let s = share::build(conn, peer, today, &made)?;
    let seq = super::identity::next_seq(conn)?;
    let p = seal::seal(&me.keys, &me.household_id, peer, &to_box, seq, &made, serde_json::to_string(&s).expect("json").as_bytes())?;
    conn.execute("UPDATE community_peer SET last_sent_at = ?2 WHERE id = ?1", rusqlite::params![peer, made])?;
    Ok(p)
}

/// Write a package for every paired household that has something turned on.
pub fn send(conn: &Connection, folder: &Path, today: &str) -> CResult<SendResult> {
    send_to(conn, &[folder.to_path_buf()], today)
}

/// Write one package per household, the same copy to each place.
pub fn send_to(conn: &Connection, places: &[PathBuf], today: &str) -> CResult<SendResult> {
    let me = super::identity::require_me(conn)?;
    for place in places {
        fs::create_dir_all(place.join(FOLDER)).map_err(|e| bad(&format!("Could not write to {}: {e}", place.display())))?;
    }
    let mut out = SendResult { folder: places.first().map(|f| f.join(FOLDER).display().to_string()).unwrap_or_default(), ..Default::default() };
    for p in peers::list(conn, today)?.into_iter().filter(|p| p.revoked_on.is_none()) {
        // Nothing turned on still sends when a request or an answer is waiting for them.
        let (reqs, answers) = super::requests::for_peer(conn, &p.id, today)?;
        if p.shares.is_empty() && reqs.is_empty() && answers.is_empty() {
            out.nothing_shared.push(p.name);
            continue;
        }
        let pkg = package_for(conn, &p.id, today)?;
        let name = format!("To {} ({}) from {} ({}).adjx", safe(&p.name), p.id, safe(&me.name), me.household_id);
        for place in places {
            // Only the newest package from us to each household stays in each place.
            for old in packages_in(place) {
                if let Some(o) = fs::read_to_string(&old).ok().and_then(|t| seal::Package::parse(&t).ok()) {
                    if o.from == me.household_id && o.to == p.id {
                        let _ = fs::remove_file(&old);
                    }
                }
            }
            fs::write(place.join(FOLDER).join(&name), pkg.to_text()).map_err(|e| bad(&format!("Could not write {name}: {e}")))?;
        }
        out.written.push(p.name);
    }
    Ok(out)
}

/// Open one package (from the stick, a file, or later a QR code). Ok(name of sender).
pub fn accept(conn: &Connection, text: &str, today: &str) -> Result<String, String> {
    let me = super::identity::require_me(conn).map_err(|e| e.to_string())?;
    let p = seal::Package::parse(text).map_err(|e| e.to_string())?;
    if p.to != me.household_id {
        return Err("for another household".into());
    }
    let row: Option<(Vec<u8>, i64, Option<String>, String)> = conn
        .query_row("SELECT sign_pk, last_seq, revoked_on, name FROM community_peer WHERE id = ?1", [&p.from], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .ok();
    let Some((sign, last_seq, revoked, name)) = row else {
        return Err(format!("It claims to come from household {}, which this household has not paired with. Pair in person first.", p.from));
    };
    if revoked.is_some() {
        return Err(format!("It comes from {name}, whose pairing was revoked."));
    }
    let sign: [u8; 32] = sign.try_into().map_err(|_| "That pairing is damaged; pair again.".to_string())?;
    let plain = seal::open(&me.keys, &me.household_id, &sign, &p).map_err(|r| match r {
        seal::Refused::NotForUs => "for another household".to_string(),
        seal::Refused::Damaged => format!("The package claiming to be from {name} is damaged."),
        seal::Refused::Altered => format!("The package claiming to be from {name} was altered or is not really from them. It was refused."),
    })?;
    if p.seq <= last_seq {
        return Err(format!("An older package from {name} that was already received."));
    }
    let s: share::Share = serde_json::from_slice(&plain).map_err(|_| format!("The package from {name} could not be read."))?;
    peers::store_received(conn, &p.from, p.seq, &p.made, s, today).map_err(|e| e.to_string())?;
    Ok(name)
}

fn packages_in(folder: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for dir in [folder.join(FOLDER), folder.to_path_buf()] {
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("adjx")) && !v.contains(&p) {
                    v.push(p);
                }
            }
        }
    }
    v.sort();
    v
}

/// Receive every package on the stick addressed to this household.
pub fn receive(conn: &Connection, folder: &Path, today: &str) -> CResult<ReceiveResult> {
    let me = super::identity::require_me(conn)?;
    let mut out = ReceiveResult::default();
    for path in packages_in(folder) {
        let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(text) = fs::read_to_string(&path) else {
            out.refused.push(Refusal { file, reason: "Could not be read.".into() });
            continue;
        };
        // Our own package, waiting for the household it is addressed to.
        if let Ok(p) = seal::Package::parse(&text) {
            if p.from == me.household_id {
                let to: String = conn.query_row("SELECT name FROM community_peer WHERE id = ?1", [&p.to], |r| r.get(0)).unwrap_or(p.to.clone());
                if !out.waiting.contains(&to) {
                    out.waiting.push(to);
                }
                continue;
            }
        }
        match accept(conn, &text, today) {
            Ok(name) => {
                // Delivered: take it off the stick.
                let _ = fs::remove_file(&path);
                out.accepted.push(name);
            }
            Err(r) if r == "for another household" => out.for_others += 1,
            // Already delivered: an old copy for us. Clear it, quietly.
            Err(r) if r.contains("already received") => {
                let _ = fs::remove_file(&path);
                out.cleared += 1;
            }
            Err(reason) => out.refused.push(Refusal { file, reason }),
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ simple mode

/// USB sticks and SD cards plugged in now ("E:\\"), found without asking.
#[cfg(windows)]
pub fn removable_drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const DRIVE_REMOVABLE: u32 = 2;
    // SAFETY: both are plain Windows calls; the root string is NUL-terminated UTF-16.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|root| {
            let w: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
            unsafe { GetDriveTypeW(w.as_ptr()) == DRIVE_REMOVABLE }
        })
        .map(PathBuf::from)
        .collect()
}

#[cfg(not(windows))]
pub fn removable_drives() -> Vec<PathBuf> {
    vec![]
}

/// What one Swap news did, across the sharing folder and any stick.
#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SwapResult {
    /// The stick used, if one was plugged in.
    pub stick: Option<String>,
    pub received: Vec<String>,
    pub left: Vec<String>,
    pub nothing_shared: Vec<String>,
    pub waiting: Vec<String>,
    pub refused: Vec<Refusal>,
    pub cleared: usize,
}

/// Swap news: take what is waiting for us in each place, then leave ours in each place.
/// It does not matter who goes first: whoever swaps later also picks up the earlier news.
pub fn swap(conn: &Connection, sharing: &Path, stick: Option<&Path>, today: &str) -> CResult<SwapResult> {
    let mut places = vec![sharing.to_path_buf()];
    if let Some(s) = stick {
        places.push(s.to_path_buf());
    }
    let mut out = SwapResult { stick: stick.map(|s| s.display().to_string()), ..Default::default() };
    for place in &places {
        let r = receive(conn, place, today)?;
        for n in r.accepted {
            if !out.received.contains(&n) {
                out.received.push(n);
            }
        }
        out.refused.extend(r.refused);
        out.cleared += r.cleared;
    }
    let sent = send_to(conn, &places, today)?;
    out.left = sent.written;
    out.nothing_shared = sent.nothing_shared;
    Ok(out)
}

/// A household card from another household, kept in the encrypted database (review finding 6).
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoundCard {
    pub id: String,
    pub name: String,
    /// Where the card is found again: `card:<their id>`, its place in the database (not a file).
    pub path: String,
    pub paired: bool,
}

/// The `path` of a card kept in the database.
pub const KEPT: &str = "card:";

/// Put this household's card where the other household will find it. It stays a plain file
/// until pairing (author, 2026-12-04): it holds only our name, group and public keys, signed.
pub fn put_card(conn: &Connection, place: &Path) -> CResult<()> {
    let card = super::identity::card(conn)?;
    let dir = place.join(FOLDER).join("cards");
    fs::create_dir_all(&dir).map_err(|e| bad(&format!("Could not write to {}: {e}", place.display())))?;
    fs::write(dir.join(format!("{} ({}).adjcard", safe(&card.name), card.id)), serde_json::to_string_pretty(&card).expect("json"))
        .map_err(|e| bad(&format!("Could not write the card: {e}")))?;
    Ok(())
}

fn is_paired(conn: &Connection, id: &str) -> bool {
    conn.query_row("SELECT COUNT(*) FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [id], |r| r.get::<_, i64>(0)).map(|n| n > 0).unwrap_or(false)
}

/// Keep another household's card (from Meet nearby, the camera, a stick or the folder): checked
/// first, then stored in the encrypted database. Our own card is refused.
pub fn keep_card(conn: &Connection, text: &str) -> CResult<FoundCard> {
    let checked = super::identity::check_card(text)?;
    let me = super::identity::require_me(conn)?;
    if checked.card.id == me.household_id {
        return Err(bad("That is this household's own card."));
    }
    let c = checked.card;
    conn.execute(
        "INSERT INTO community_card (id, name, card, received_on) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, card = excluded.card, received_on = excluded.received_on",
        rusqlite::params![c.id, c.name, serde_json::to_string(&c).expect("json"), now_iso()],
    )?;
    Ok(FoundCard { paired: is_paired(conn, &c.id), path: format!("{KEPT}{}", c.id), id: c.id, name: c.name })
}

/// The text of a kept card, for pairing.
pub fn card_text(conn: &Connection, path: &str) -> CResult<String> {
    let id = path.strip_prefix(KEPT).ok_or_else(|| bad("That card was not kept: meet again."))?;
    conn.query_row("SELECT card FROM community_card WHERE id = ?1", [id], |r| r.get(0)).map_err(|_| bad("That card was not kept: meet again."))
}

/// Every card kept, newest first.
pub fn kept_cards(conn: &Connection) -> CResult<Vec<FoundCard>> {
    let mut st = conn.prepare("SELECT id, name FROM community_card ORDER BY received_on DESC, name")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().map(|(id, name)| FoundCard { paired: is_paired(conn, &id), path: format!("{KEPT}{id}"), id, name }).collect())
}

/// Other households' cards waiting in a place (never our own): each is kept in the database.
/// `remove_files`: in this computer's own sharing folder the plain file is then deleted; on a
/// stick it is left, as the other household put it there.
pub fn cards_in(conn: &Connection, place: &Path, remove_files: bool) -> CResult<Vec<FoundCard>> {
    let mut v: Vec<FoundCard> = vec![];
    if let Ok(rd) = fs::read_dir(place.join(FOLDER).join("cards")) {
        for e in rd.flatten() {
            let path = e.path();
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("adjcard")) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let Ok(found) = keep_card(conn, &text) else { continue }; // our own, damaged or altered: left alone
            if remove_files {
                let _ = fs::remove_file(&path);
            }
            if !v.iter().any(|f| f.id == found.id) {
                v.push(found);
            }
        }
    }
    Ok(v)
}
