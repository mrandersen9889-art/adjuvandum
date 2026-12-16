//! This household's identity (spec: "Household ID").
//!
//! ```text
//!  seed (32 random bytes, kept in the encrypted database)
//!    └─ HKDF ─┬─► Ed25519 signing key ─► signs every card and package
//!             └─► X25519 key ──────────► opens packages sealed to this household
//!  household ID  = first 60 bits of SHA-256(public keys), as XXXX-XXXX-XXXX
//!  fingerprint   = six words from the EFF short word list, read aloud when pairing
//! ```
//!
//! The seed leaves the device only in the household key file, sealed with the
//! recovery key, so a rebuilt computer can be the same household again.

use super::{bad, b64, unb64, CResult};
use crate::db::{self, now_iso};
use data_encoding::BASE32_NOPAD;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey as BoxPublic, StaticSecret};
use zeroize::Zeroizing;

const WORDS_TXT: &str = include_str!("../../../data/reference/fingerprint-words.txt");

/// The words as shown and spoken. The one hyphenated word ("yo-yo") is shown as "yoyo",
/// so every word is a single unbroken word however it is typed.
fn words() -> &'static Vec<String> {
    static W: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    W.get_or_init(|| WORDS_TXT.lines().map(str::trim).filter(|w| !w.is_empty()).map(|w| w.replace('-', "")).collect())
}

/// The two key pairs, derived from the seed.
pub struct Keys {
    pub sign: SigningKey,
    pub boxk: StaticSecret,
}

impl Keys {
    pub fn from_seed(seed: &[u8; 32]) -> Keys {
        let hk = Hkdf::<Sha256>::new(Some(b"adjuvandum/v1/household"), seed);
        let mut a = Zeroizing::new([0u8; 32]);
        let mut b = Zeroizing::new([0u8; 32]);
        hk.expand(b"sign", a.as_mut()).expect("32 bytes");
        hk.expand(b"box", b.as_mut()).expect("32 bytes");
        Keys { sign: SigningKey::from_bytes(&a), boxk: StaticSecret::from(*b) }
    }
    pub fn sign_pk(&self) -> [u8; 32] {
        self.sign.verifying_key().to_bytes()
    }
    pub fn box_pk(&self) -> [u8; 32] {
        BoxPublic::from(&self.boxk).to_bytes()
    }
}

fn digest(tag: &[u8], sign_pk: &[u8; 32], box_pk: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(tag);
    h.update(sign_pk);
    h.update(box_pk);
    h.finalize().into()
}

/// "K7QM-2XRA-9TBC": short enough to read, long enough never to collide by chance.
pub fn household_id(sign_pk: &[u8; 32], box_pk: &[u8; 32]) -> String {
    let d = digest(b"adjuvandum/v1/id", sign_pk, box_pk);
    let s = BASE32_NOPAD.encode(&d[..8]);
    format!("{}-{}-{}", &s[0..4], &s[4..8], &s[8..12])
}

/// The six words read aloud when pairing (about 62 bits).
pub fn fingerprint(sign_pk: &[u8; 32], box_pk: &[u8; 32]) -> Vec<String> {
    let d = digest(b"adjuvandum/v1/fingerprint", sign_pk, box_pk);
    let mut n = u64::from_be_bytes(d[..8].try_into().unwrap());
    let w = words();
    let len = w.len() as u64;
    (0..6)
        .map(|_| {
            let i = (n % len) as usize;
            n /= len;
            w[i].clone()
        })
        .collect()
}

/// The words as typed: any case, spaces, commas or dashes between them.
pub fn normalize_words(typed: &str) -> Vec<String> {
    typed.split(|c: char| c.is_whitespace() || c == ',' || c == '.' || c == ';').filter(|w| !w.is_empty()).map(|w| w.to_lowercase().replace('-', "")).collect()
}

// ------------------------------------------------------------------ storage

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SelfView {
    pub household_id: String,
    pub name: String,
    pub group_name: Option<String>,
    pub fingerprint: Vec<String>,
    pub key_saved_at: Option<String>,
    pub created_at: String,
}

pub struct SelfRow {
    pub household_id: String,
    pub name: String,
    pub group_name: Option<String>,
    pub keys: Keys,
}

fn read_seed(conn: &Connection) -> CResult<Option<(String, String, Option<String>, Zeroizing<[u8; 32]>, Option<String>, String)>> {
    Ok(conn
        .query_row("SELECT household_id, name, group_name, seed, key_saved_at, created_at FROM community_self WHERE id = 1", [], |r| {
            let seed: Vec<u8> = r.get(3)?;
            let mut s = Zeroizing::new([0u8; 32]);
            if seed.len() == 32 {
                s.copy_from_slice(&seed);
            }
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, s, r.get(4)?, r.get(5)?))
        })
        .optional()?)
}

/// This household's identity, if it has made one.
pub fn me(conn: &Connection) -> CResult<Option<SelfRow>> {
    Ok(read_seed(conn)?.map(|(household_id, name, group_name, seed, _, _)| SelfRow { household_id, name, group_name, keys: Keys::from_seed(&seed) }))
}

pub fn require_me(conn: &Connection) -> CResult<SelfRow> {
    me(conn)?.ok_or_else(|| bad("Set up this household for the village first (Village › Households › This household)."))
}

pub fn view(conn: &Connection) -> CResult<Option<SelfView>> {
    Ok(read_seed(conn)?.map(|(household_id, name, group_name, seed, key_saved_at, created_at)| {
        let k = Keys::from_seed(&seed);
        SelfView { household_id, name, group_name, fingerprint: fingerprint(&k.sign_pk(), &k.box_pk()), key_saved_at, created_at }
    }))
}

fn clean_name(name: &str) -> CResult<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(bad("Give the household a name others will know it by, for example \"Smith, Elm St.\""));
    }
    if n.chars().count() > 60 {
        return Err(bad("Keep the household name under 60 characters."));
    }
    Ok(n.to_string())
}

fn clean_group(group: Option<&str>) -> Option<String> {
    group.map(str::trim).filter(|g| !g.is_empty()).map(String::from)
}

/// Make this household's identity: a fresh seed, once.
pub fn create(conn: &Connection, name: &str, group: Option<&str>) -> CResult<SelfView> {
    if me(conn)?.is_some() {
        return Err(bad("This household is already set up for the village."));
    }
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::getrandom(seed.as_mut()).map_err(|e| bad(&e.to_string()))?;
    store(conn, &seed, &clean_name(name)?, clean_group(group).as_deref())?;
    db::log_change(conn, "community", None, "created", "Community identity made")?;
    Ok(view(conn)?.expect("just made"))
}

fn store(conn: &Connection, seed: &[u8; 32], name: &str, group: Option<&str>) -> CResult<()> {
    let k = Keys::from_seed(seed);
    let id = household_id(&k.sign_pk(), &k.box_pk());
    let now = now_iso();
    conn.execute(
        "INSERT INTO community_self (id, household_id, name, seed, group_name, created_at, modified_at) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT(id) DO UPDATE SET household_id = excluded.household_id, seed = excluded.seed, modified_at = excluded.modified_at",
        params![id, name, seed.as_slice(), group, now],
    )?;
    Ok(())
}

/// Rename the household, or say which group (parish, CERT team, co-op) it speaks for.
pub fn update(conn: &Connection, name: &str, group: Option<&str>) -> CResult<SelfView> {
    require_me(conn)?;
    conn.execute(
        "UPDATE community_self SET name = ?1, group_name = ?2, modified_at = ?3 WHERE id = 1",
        params![clean_name(name)?, clean_group(group), now_iso()],
    )?;
    db::log_change(conn, "community", None, "updated", "Community name or group changed")?;
    Ok(view(conn)?.expect("exists"))
}

/// The next package number (each package is numbered, so an old copy is refused).
pub fn next_seq(conn: &Connection) -> CResult<i64> {
    let n: i64 = conn.query_row("SELECT next_seq FROM community_self WHERE id = 1", [], |r| r.get(0))?;
    conn.execute("UPDATE community_self SET next_seq = next_seq + 1 WHERE id = 1", [])?;
    Ok(n)
}

// -------------------------------------------------------------- the card

/// The household card: name and public keys, signed. Handed over by file or QR
/// when pairing; the six words read aloud prove it is the right one.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Card {
    pub adjcard: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group: Option<String>,
    pub sign_pk: String,
    pub box_pk: String,
    pub sig: String,
}

/// The matching number for Meet nearby (spec: "a matching six-digit number for Bluetooth and Wi-Fi"):
/// worked out on each computer from the two cards it actually holds, in either order. If a third
/// computer slipped its own card in between, the two screens hold different cards and show different
/// numbers. "482 913".
pub fn meet_number(a: &Card, b: &Card) -> String {
    let mut both = [format!("{}|{}|{}", a.id, a.sign_pk, a.box_pk), format!("{}|{}|{}", b.id, b.sign_pk, b.box_pk)];
    both.sort();
    let mut h = Sha256::new();
    h.update(b"adjuvandum/v1/meet-number");
    h.update(both[0].as_bytes());
    h.update(b"|");
    h.update(both[1].as_bytes());
    let d: [u8; 32] = h.finalize().into();
    let n = u32::from_be_bytes(d[..4].try_into().unwrap()) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

fn card_text(id: &str, name: &str, group: Option<&str>, sign_pk: &str, box_pk: &str) -> String {
    format!("adjcard1\n{id}\n{name}\n{}\n{sign_pk}\n{box_pk}", group.unwrap_or(""))
}

pub fn card(conn: &Connection) -> CResult<Card> {
    let me = require_me(conn)?;
    let (s, b) = (b64(&me.keys.sign_pk()), b64(&me.keys.box_pk()));
    let sig = me.keys.sign.sign(card_text(&me.household_id, &me.name, me.group_name.as_deref(), &s, &b).as_bytes());
    Ok(Card { adjcard: 1, id: me.household_id, name: me.name, group: me.group_name, sign_pk: s, box_pk: b, sig: b64(&sig.to_bytes()) })
}

/// A card read from a file or QR: the keys, checked against its own signature and ID.
pub struct CheckedCard {
    pub card: Card,
    pub sign_pk: [u8; 32],
    pub box_pk: [u8; 32],
}

pub fn check_card(text: &str) -> CResult<CheckedCard> {
    let card: Card = serde_json::from_str(text.trim()).map_err(|_| bad("That is not an Adjuvandum household card."))?;
    if card.adjcard != 1 {
        return Err(bad("That household card is from a newer version of Adjuvandum. Update this copy first."));
    }
    let key32 = |s: &str| -> CResult<[u8; 32]> { unb64(s)?.try_into().map_err(|_| bad("That household card is damaged.")) };
    let (sign_pk, box_pk) = (key32(&card.sign_pk)?, key32(&card.box_pk)?);
    let vk = VerifyingKey::from_bytes(&sign_pk).map_err(|_| bad("That household card is damaged."))?;
    let sig_bytes: [u8; 64] = unb64(&card.sig)?.try_into().map_err(|_| bad("That household card is damaged."))?;
    vk.verify(card_text(&card.id, &card.name, card.group.as_deref(), &card.sign_pk, &card.box_pk).as_bytes(), &Signature::from_bytes(&sig_bytes))
        .map_err(|_| bad("That household card has been altered: its signature does not match."))?;
    if household_id(&sign_pk, &box_pk) != card.id {
        return Err(bad("That household card has been altered: its ID does not match its keys."));
    }
    Ok(CheckedCard { card, sign_pk, box_pk })
}

// ------------------------------------------------- the household key file

const KEYFILE_AAD: &[u8] = b"adjuvandum/v1/household-key";

#[derive(Debug, Serialize, Deserialize)]
pub struct KeyFileOut {
    pub adjkey: u32,
    pub household_id: String,
    pub name: String,
    pub sealed: crate::crypto::WrappedKey,
}

/// The household key, sealed with the recovery key, for a USB stick kept somewhere safe.
/// The caller checks the recovery key against this installation first.
pub fn key_file(conn: &Connection, recovery_typed: &str) -> CResult<String> {
    let (id, name, _, seed, _, _) = read_seed(conn)?.ok_or_else(|| bad("This household is not set up for the village yet."))?;
    let sealed = crate::crypto::seal_with_recovery(&seed, recovery_typed, KEYFILE_AAD).map_err(|e| bad(&e.to_string()))?;
    conn.execute("UPDATE community_self SET key_saved_at = ?1 WHERE id = 1", [now_iso()])?;
    db::log_change(conn, "community", None, "exported", "Household key saved (sealed with the recovery key)")?;
    Ok(serde_json::to_string_pretty(&KeyFileOut { adjkey: 1, household_id: id, name, sealed }).expect("json"))
}

/// Restore the household key on a rebuilt computer. Refused if this installation
/// already has a different identity with paired households (that would orphan them).
pub fn restore_key(conn: &Connection, text: &str, recovery_typed: &str) -> CResult<SelfView> {
    let f: KeyFileOut = serde_json::from_str(text.trim()).map_err(|_| bad("That is not an Adjuvandum household key file."))?;
    let seed = crate::crypto::open_with_recovery(&f.sealed, recovery_typed, KEYFILE_AAD)
        .map_err(|_| bad("That recovery key does not open this household key file. Use the recovery key that was current when the file was saved."))?;
    let k = Keys::from_seed(&seed);
    if household_id(&k.sign_pk(), &k.box_pk()) != f.household_id {
        return Err(bad("That household key file is damaged."));
    }
    if let Some(cur) = me(conn)? {
        if cur.household_id == f.household_id {
            return Ok(view(conn)?.expect("exists"));
        }
        let peers: i64 = conn.query_row("SELECT COUNT(*) FROM community_peer", [], |r| r.get(0))?;
        if peers > 0 {
            return Err(bad("This copy already has its own household identity with paired households. Restore the key only on a fresh installation."));
        }
    }
    store(conn, &seed, &f.name, None)?;
    conn.execute("UPDATE community_self SET name = ?1 WHERE id = 1", [&f.name])?;
    db::log_change(conn, "community", None, "restored", "Household key restored from the household key file")?;
    Ok(view(conn)?.expect("exists"))
}
