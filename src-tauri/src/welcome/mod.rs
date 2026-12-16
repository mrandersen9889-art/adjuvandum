//! "Before you begin" (user, 2026-11-24): the Terms of Use, every statement ticked
//! before using the app, asked right after first-time setup and again after
//! each major update. The stockpile rule is one of them.
//!
//! A major update is a change of the major version, or of the minor version
//! while the app is below 1.0 (semantic versioning: 0.x minors may break).

#[cfg(test)]
mod tests;

use crate::db::{self, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Terms of Use (author, 2026-11-24): every statement is ticked in the
/// opening agreement, after first setup and after each major update, and the
/// same list is shown in full in About › Terms of Use. (key, heading, text.)
/// Wording is the author's to change; a lawyer should review it before the
/// app is given to anyone else. A new or changed key is asked again.
pub const UNDERSTANDINGS: &[(&str, &str, &str)] = &[
    // What the app is.
    (
        "not_advice",
        "What Adjuvandum is",
        "Adjuvandum is a planning aid. It is not medical, legal, financial or other professional advice. In an emergency I call 911 (or the local emergency number) first.",
    ),
    (
        "as_is",
        "What Adjuvandum is",
        "Adjuvandum is provided as is, without warranty of any kind. To the fullest extent the law allows, its author and contributors are not liable for any loss, injury or damage that comes from using it or relying on it.",
    ),
    (
        "stockpile",
        "What Adjuvandum is",
        "I track my stockpile here, not everyday supplies. In an emergency, everyday supplies are used first and the stockpile after.",
    ),
    // Author, 2026-12-07: the app depends on the computer and its power.
    (
        "power",
        "What Adjuvandum is",
        "Adjuvandum runs only on this computer. When its battery and power fail, the app and everything in it are out of reach until power returns, so I keep a robust way to charge it (for example a solar panel, power station or generator), the printed binder (Library › Binder) for when it cannot be used, and my recovery key to open a backup on another computer.",
    ),
    // Safety.
    (
        "own_risk",
        "Safety",
        "Hazardous work described in the app (firearms, hunting and trapping, chemicals, fire, felling trees, building, canning, gas and electrical work) is done at my own risk. Gas, electrical and structural work is for qualified people, and I preserve food only by tested methods.",
    ),
    (
        "foraging",
        "Safety",
        "No wild plant or mushroom is eaten on this app's word. Photos are never proof of identity; a find needs an expert's confirmation in person.",
    ),
    (
        "dosing",
        "Safety",
        "Medicine doses shown here come from published sources. A doctor or pharmacist comes first whenever one can be reached; any other use is at my own risk.",
    ),
    (
        "children",
        "Safety",
        "As the adult in charge, I am responsible for the children in my care, and for keeping weapons, chemicals and medicines out of their reach.",
    ),
    // Law.
    (
        "laws",
        "Law",
        "Laws differ where I live and travel (hunting, trapping, foraging, firearms, water, building permits, medicine). I am responsible for following them. The law books in the Library are history and reference, not legal advice.",
    ),
    // Knowledge and data.
    (
        "library",
        "Knowledge and data",
        "The Library is a tool to help me learn, not a substitute for my own judgment. Many of its books are old, and some describe methods now known to be unsafe: I decide how far I rely on any advice in it, and check what matters with someone qualified.",
    ),
    (
        "data_dated",
        "Knowledge and data",
        "Reference data (places, ZIP and postal codes, foods, stores, prices, dosing tables) can be incomplete or out of date. Distances and towns in reach are estimates: the app is not a navigation device.",
    ),
    (
        "vendors",
        "Knowledge and data",
        "Store and brand names are examples, not endorsements. The author has no tie to any of them.",
    ),
    // My data.
    (
        "pin_key",
        "My data",
        "My household's records are kept encrypted on this computer, and backups are encrypted the same way. They leave it only as I choose: printouts and exports I make (which are not encrypted), and what I share with households I pair with. My PIN and printed recovery key are the only way in: if both are lost, no one can recover it. Keeping backups is my responsibility.",
    ),
    // Author, 2026-12-02 (Phase 10 updater).
    (
        "updates_manual",
        "My data",
        "Adjuvandum never checks for updates on its own. The app itself reaches the internet only when I press one of three buttons while connected: Settings › Check for newer data, which asks USDA for newer food values; Inventory › Radio › Download radio data for this address, which fetches public NOAA, FCC and OurAirports station lists and keeps those near home; and Inventory › Radio › Save radio files to a stick, which fetches the same lists for a household without internet. Buy me a coffee, in About, opens my web browser. Nothing about my household is sent. A download is used only if it is complete and in the layout the app expects; otherwise the app keeps the last complete data.",
    ),
    // Author, 2026-12-03 (end-of-build tidy-up: the Village, the Table and Bluetooth).
    (
        "village_sharing",
        "My data",
        "When I pair with another household, the app shares only what I turn on for that household. It never shares items, quantities or where they are kept. Trades, loans and help agreed at the Table are between our households: the app records them but does not guarantee them.",
    ),
    (
        "local_link",
        "My data",
        "Meet nearby, the Table and Bluetooth talk only to the other household's computer, over our own Wi-Fi or Bluetooth, and only while that window is open. The app never turns Wi-Fi or Bluetooth on or off, or changes any network setting.",
    ),
];

/// Shown above the statements in About › Terms of Use.
pub const TERMS_INTRO: &str = "These are the terms on which Adjuvandum is used. Each household member who uses the app agrees to them by ticking each statement after setup, again after each major update, and whenever a statement is added or changed.";
/// Shown below them.
pub const TERMS_CLOSING: &str = "If any statement cannot be enforced where you live, the rest still stand. A new or changed statement is asked before the app is used again; the terms as they now read are always here, in About › Terms of Use.";

/// "0.1" below 1.0, else "2" for 2.x.y.
pub fn major_of(version: &str) -> String {
    let mut p = version.split('.');
    let major = p.next().unwrap_or("0");
    if major == "0" {
        format!("0.{}", p.next().unwrap_or("0"))
    } else {
        major.to_string()
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Understanding {
    pub key: String,
    /// Its heading in the Terms of Use.
    pub group: String,
    pub text: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AckState {
    /// Show "Before you begin" now.
    pub needed: bool,
    /// "first" (never acknowledged), "update" (a major update since) or "changed" (a statement's wording changed).
    pub reason: Option<String>,
    pub version: String,
    pub acknowledged_version: Option<String>,
    pub acknowledged_on: Option<String>,
    pub understandings: Vec<Understanding>,
    pub terms_intro: String,
    pub terms_closing: String,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: String,
    on: String,
    keys: Vec<String>,
    /// Fingerprint of the statements' wording when they were ticked: if any wording changes,
    /// the household is asked again (review finding 5). Missing in older acknowledgments.
    #[serde(default)]
    terms: Option<String>,
}

/// SHA-256 of every statement's key and wording, in order (hex, first 16 bytes).
pub fn terms_fingerprint() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for (k, _, t) in UNDERSTANDINGS {
        h.update(k.as_bytes());
        h.update([0]);
        h.update(t.as_bytes());
        h.update([0]);
    }
    h.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

const KEY: &str = "acknowledged";

fn saved(conn: &Connection) -> Result<Option<Saved>, InvError> {
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [KEY], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| serde_json::from_str(&v).ok()))
}

pub fn state(conn: &Connection, version: &str) -> Result<AckState, InvError> {
    let s = saved(conn)?;
    let reason = match &s {
        None => Some("first"),
        Some(s) if major_of(&s.version) != major_of(version) => Some("update"),
        // A new understanding added since (the list grew) is asked too.
        Some(s) if UNDERSTANDINGS.iter().any(|(k, _, _)| !s.keys.iter().any(|x| x == k)) => Some("update"),
        // The wording of a statement changed since it was ticked.
        Some(s) if s.terms.as_deref() != Some(terms_fingerprint().as_str()) => Some("changed"),
        _ => None,
    };
    Ok(AckState {
        needed: reason.is_some(),
        reason: reason.map(String::from),
        version: version.into(),
        acknowledged_version: s.as_ref().map(|s| s.version.clone()),
        acknowledged_on: s.as_ref().map(|s| s.on.chars().take(10).collect()),
        understandings: UNDERSTANDINGS.iter().map(|(k, g, t)| Understanding { key: (*k).into(), group: (*g).into(), text: (*t).into() }).collect(),
        terms_intro: TERMS_INTRO.into(),
        terms_closing: TERMS_CLOSING.into(),
    })
}

/// Every understanding must be ticked.
pub fn acknowledge(conn: &Connection, version: &str, keys: &[String]) -> Result<(), InvError> {
    let missing: Vec<&str> = UNDERSTANDINGS.iter().filter(|(k, _, _)| !keys.iter().any(|x| x == k)).map(|(_, _, t)| *t).collect();
    if !missing.is_empty() {
        return Err(InvError::Invalid(format!("Tick each statement to go on ({} left).", missing.len())));
    }
    let v = serde_json::to_string(&Saved { version: version.into(), on: now_iso(), keys: keys.to_vec(), terms: Some(terms_fingerprint()) }).expect("json");
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![KEY, v, now_iso()],
    )?;
    db::log_change(conn, "settings", None, "updated", &format!("Understandings acknowledged for version {version}"))?;
    Ok(())
}

/// Show Before you begin again (Settings): the understandings are asked at once.
pub fn review(conn: &Connection) -> Result<(), InvError> {
    conn.execute("DELETE FROM household_setting WHERE key = ?1", [KEY])?;
    db::log_change(conn, "settings", None, "updated", "Before you begin opened again from Settings")?;
    Ok(())
}
