//! Add-on packs (author, 2026-12-07): "Is Option #1 and #2, like a Hybrid workable?" Yes:
//! data packs added in the app, and code contributions through GitHub. This is the first half.
//!
//! ```text
//!   a pack file (JSON, data only, never code) ─► check ─► preview (name, author, rows, SHA-256, problems)
//!       ─► add: kept in the encrypted database (table addon_pack), so it travels with backups
//!   stoves::table() ─► built-in rows + each stove-row pack's rows, ids prefixed "pack-id/"
//! ```
//!
//! The first kind is "stove-rows" (author: "Extra stove rows as the first add-on pack"). A pack row
//! follows the same rules as the built-in table: every statement names a listed source, every row says
//! what its source says about indoor use, and its fuel type is one the product form offers. The app
//! checks a pack's form, not the truth of its figures; the person adding it is told so.
//! The format is described for pack makers in docs/add-ons.md; an example is docs/add-ons/example-stove-pack.json.

use super::stoves::{units_for, Row, Source};
use super::InvError;
use crate::db;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// The pack format this version of the app reads.
pub const FORMAT: u32 = 1;
/// The kinds of pack this version reads.
pub const KINDS: &[&str] = &["stove-rows"];
/// Larger than any honest stove pack; keeps a wrong file from filling the database.
pub const MAX_BYTES: u64 = 1_000_000;
const MAX_ROWS: usize = 500;
const MAX_TEXT: usize = 1500;

#[derive(Debug, Deserialize)]
pub struct PackFile {
    pub adjuvandum_pack: u32,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub sources: BTreeMap<String, Source>,
    #[serde(default)]
    pub rows: Vec<Row>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub about: String,
    pub sha256: String,
    pub row_names: Vec<String>,
    /// The household's stoves that use one of its rows (they lose their figures if it is removed).
    pub used_by: Vec<String>,
    pub added_at: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// None when the file could not be read as a pack at all.
    pub pack: Option<PackInfo>,
    /// Everything wrong with it; it can be added only when this is empty.
    pub problems: Vec<String>,
    /// The version of the same pack already added, which adding would replace.
    pub replaces: Option<String>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn slug_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=60).contains(&b.len()) && b[0].is_ascii_alphanumeric() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-' || *c == b'_')
}

/// The fuel types the product form offers (data/reference/category-templates.json, field fuel_type).
fn fuel_types() -> Vec<String> {
    fn find(v: &serde_json::Value) -> Option<Vec<String>> {
        match v {
            serde_json::Value::Object(m) => {
                if m.get("key").and_then(|k| k.as_str()) == Some("fuel_type") {
                    return m.get("options")?.as_array().map(|a| a.iter().filter_map(|o| o.as_str().map(String::from)).collect());
                }
                m.values().find_map(find)
            }
            serde_json::Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    let t: serde_json::Value = serde_json::from_str(include_str!("../../../data/reference/category-templates.json")).unwrap_or_default();
    find(&t).unwrap_or_default()
}

/// Read and check a pack file. Returns the pack (when it could be read) and every problem found.
pub fn check(bytes: &[u8]) -> (Option<PackFile>, Vec<String>) {
    if bytes.len() as u64 > MAX_BYTES {
        return (None, vec![format!("The file is larger than {} KB, too large for a pack.", MAX_BYTES / 1000)]);
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return (None, vec!["This is not a text file, so it is not an Adjuvandum pack.".into()]);
    };
    let p: PackFile = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(p) => p,
        Err(e) => return (None, vec![format!("This is not an Adjuvandum pack, or it is damaged: {e}.")]),
    };
    let mut out = vec![];
    if p.adjuvandum_pack > FORMAT {
        out.push(format!("This pack is made for a newer Adjuvandum (pack format {}); this one reads format {FORMAT}.", p.adjuvandum_pack));
    } else if p.adjuvandum_pack < 1 {
        out.push("The pack format number is missing or wrong.".into());
    }
    if !KINDS.contains(&p.kind.as_str()) {
        out.push(format!("This app reads packs of stove rows only, not \"{}\".", p.kind));
    }
    if !slug_ok(&p.id) {
        out.push("The pack id must be 1 to 60 small letters, digits, - or _.".into());
    }
    for (v, what) in [(&p.name, "name"), (&p.version, "version"), (&p.author, "author")] {
        if v.trim().is_empty() {
            out.push(format!("The pack has no {what}."));
        } else if v.len() > 200 {
            out.push(format!("The pack's {what} is too long."));
        }
    }
    if p.about.len() > MAX_TEXT {
        out.push("The pack's description is too long.".into());
    }
    if p.rows.is_empty() {
        out.push("The pack has no rows.".into());
    }
    if p.rows.len() > MAX_ROWS {
        out.push(format!("The pack has more than {MAX_ROWS} rows."));
    }
    for (k, s) in &p.sources {
        if !slug_ok(k) {
            out.push(format!("Source \"{k}\": its key must be small letters, digits, - or _."));
        }
        if s.title.trim().is_empty() || s.publisher.trim().is_empty() || s.read.trim().is_empty() {
            out.push(format!("Source \"{k}\": give its title, publisher and the date it was read."));
        }
    }
    let types = fuel_types();
    let mut ids = BTreeSet::new();
    let mut used = BTreeSet::new();
    for (i, r) in p.rows.iter().enumerate() {
        let at = format!("Row {} ({})", i + 1, if r.name.trim().is_empty() { r.id.as_str() } else { r.name.as_str() });
        if !slug_ok(&r.id) {
            out.push(format!("{at}: its id must be 1 to 60 small letters, digits, - or _."));
        } else if !ids.insert(r.id.as_str()) {
            out.push(format!("{at}: another row has the id \"{}\".", r.id));
        }
        if !["standard", "lesser", "homestead"].contains(&r.group.as_str()) {
            out.push(format!("{at}: group must be standard, lesser or homestead."));
        }
        if r.name.trim().is_empty() || r.stoves.trim().is_empty() {
            out.push(format!("{at}: give its name and the stoves it is for."));
        }
        // Every statement: some words, not too many, and a listed source.
        let mut said: Vec<(&str, &str)> = r.energy.iter().chain(&r.efficiency).chain(&r.boil).chain(&r.hazards).map(|s| (s.text.as_str(), s.source.as_str())).collect();
        said.extend([&r.burner, &r.bulk, &r.cold, &r.storage].into_iter().flatten().map(|s| (s.text.as_str(), s.source.as_str())));
        said.push((&r.indoor.text, &r.indoor.source));
        said.extend(r.fill.iter().map(|s| (s.text.as_str(), s.source.as_str())));
        said.extend(r.per_liter.iter().map(|s| (s.text.as_str(), s.source.as_str())));
        said.extend(r.heat.iter().map(|s| (s.text.as_str(), s.source.as_str())));
        for (text, src) in said {
            if text.trim().is_empty() {
                out.push(format!("{at}: a statement has no words."));
            }
            if text.len() > MAX_TEXT {
                out.push(format!("{at}: a statement is too long."));
            }
            if p.sources.contains_key(src) {
                used.insert(src.to_string());
            } else {
                out.push(format!("{at}: source \"{src}\" is not listed under sources. Every figure needs a named source."));
            }
        }
        match &r.fuel_type {
            Some(ft) if !types.contains(ft) => out.push(format!("{at}: fuel type \"{ft}\" is not one the product form offers ({}).", types.join(", "))),
            Some(_) if !matches!(r.unit_family.as_deref(), Some("weight" | "volume")) => out.push(format!("{at}: say whether its fuel is measured by weight or volume.")),
            None if r.unit_family.is_some() => out.push(format!("{at}: a row that burns no fuel has no fuel measure.")),
            _ => {}
        }
        let units = units_for(r.unit_family.as_deref());
        if let Some(f) = &r.fill {
            if !units.contains(&f.unit.as_str()) || !(f.amount > 0.0 && f.amount.is_finite() && f.minutes > 0.0 && f.minutes.is_finite()) {
                out.push(format!("{at}: the burn time on one fill needs an amount and minutes above zero, in {}.", units.join(", ")));
            }
        }
        if let Some(f) = &r.per_liter {
            if !units.contains(&f.unit.as_str()) || !(f.amount > 0.0 && f.amount.is_finite()) {
                out.push(format!("{at}: fuel per liter needs an amount above zero, in {}.", units.join(", ")));
            }
        }
        // Energy as a number (author, 2026-12-07): Btu in one lb or one gal, from one of the row's energy statements.
        for h in &r.heat {
            if !["lb", "gal"].contains(&h.per.as_str()) || !(h.btu > 0.0 && h.btu.is_finite()) {
                out.push(format!("{at}: heat needs Btu above zero in one lb or one gal."));
            }
            if !r.energy.iter().any(|e| e.source == h.source) {
                out.push(format!("{at}: a heat figure must come from the same source as one of its energy statements."));
            }
        }
    }
    for k in p.sources.keys() {
        if !used.contains(k) {
            out.push(format!("Source \"{k}\" is listed but no figure uses it."));
        }
    }
    (Some(p), out)
}

fn used_by(conn: &Connection, pack_id: &str) -> Result<Vec<String>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT s.name FROM household_stove s LEFT JOIN product p ON p.id = s.product_id
         WHERE s.deleted = 0 AND (s.product_id IS NULL OR p.deleted = 0) AND substr(s.row_id, 1, length(?1) + 1) = ?1 || '/' ORDER BY s.name",
    )?;
    let v = stmt.query_map([pack_id], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

fn info(conn: &Connection, p: &PackFile, sha: &str, added_at: Option<String>) -> Result<PackInfo, InvError> {
    Ok(PackInfo {
        id: p.id.clone(),
        kind: p.kind.clone(),
        name: p.name.trim().into(),
        version: p.version.trim().into(),
        author: p.author.trim().into(),
        about: p.about.trim().into(),
        sha256: sha.into(),
        row_names: p.rows.iter().map(|r| r.name.clone()).collect(),
        used_by: used_by(conn, &p.id)?,
        added_at,
    })
}

fn installed_version(conn: &Connection, id: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT version FROM addon_pack WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0)).optional()?)
}

/// What a pack file holds, and whether it can be added.
pub fn preview(conn: &Connection, bytes: &[u8]) -> Result<Preview, InvError> {
    let (p, problems) = check(bytes);
    let Some(p) = p else { return Ok(Preview { pack: None, problems, replaces: None }) };
    Ok(Preview { replaces: installed_version(conn, &p.id)?, pack: Some(info(conn, &p, &sha256_hex(bytes), None)?), problems })
}

/// Add a pack (or replace the one with the same id). `sha256` is the one previewed: if the file
/// changed in between, nothing is added.
pub fn add(conn: &Connection, bytes: &[u8], sha256: &str) -> Result<PackInfo, InvError> {
    let sha = sha256_hex(bytes);
    if sha != sha256 {
        return Err(InvError::Invalid("The file changed after it was checked. Choose it again.".into()));
    }
    let (p, problems) = check(bytes);
    let p = match (p, problems.is_empty()) {
        (Some(p), true) => p,
        (_, _) => return Err(InvError::Invalid(format!("This pack can't be added: {}", problems.join(" ")))),
    };
    let now = db::now_iso();
    let body = std::str::from_utf8(bytes).unwrap_or_default().trim_start_matches('\u{feff}');
    conn.execute(
        "INSERT INTO addon_pack (id, kind, name, version, author, about, sha256, body, added_at, modified_at, deleted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, 0)
         ON CONFLICT(id) DO UPDATE SET kind = ?2, name = ?3, version = ?4, author = ?5, about = ?6, sha256 = ?7, body = ?8, added_at = ?9, modified_at = ?9, deleted = 0",
        params![p.id, p.kind, p.name.trim(), p.version.trim(), p.author.trim(), p.about.trim(), sha, body, now],
    )?;
    db::log_change(conn, "addon_pack", Some(&p.id), "added", &format!("Add-on pack added: {} {} ({} rows)", p.name.trim(), p.version.trim(), p.rows.len()))?;
    info(conn, &p, &sha, Some(now))
}

pub fn remove(conn: &Connection, id: &str) -> Result<(), InvError> {
    let n = conn.execute("UPDATE addon_pack SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![id, db::now_iso()])?;
    if n == 0 {
        return Err(InvError::Invalid("That pack is no longer here.".into()));
    }
    db::log_change(conn, "addon_pack", Some(id), "removed", "Add-on pack removed")?;
    Ok(())
}

/// The packs added, as read back from the database (a pack that no longer reads is skipped).
fn packs(conn: &Connection) -> Result<Vec<(PackFile, String, String)>, InvError> {
    let mut stmt = conn.prepare("SELECT body, sha256, added_at FROM addon_pack WHERE deleted = 0 ORDER BY name COLLATE NOCASE")?;
    let v = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v.into_iter().filter_map(|(body, sha, at)| serde_json::from_str::<PackFile>(&body).ok().map(|p| (p, sha, at))).collect())
}

pub fn list(conn: &Connection) -> Result<Vec<PackInfo>, InvError> {
    packs(conn)?.iter().map(|(p, sha, at)| info(conn, p, sha, Some(at.clone()))).collect()
}

/// Each stove-row pack's id, name, sources and rows, for stoves::table.
pub fn stove_packs(conn: &Connection) -> Result<Vec<PackFile>, InvError> {
    Ok(packs(conn)?.into_iter().map(|(p, _, _)| p).filter(|p| p.kind == "stove-rows").collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    const EXAMPLE: &str = include_str!("../../../docs/add-ons/example-stove-pack.json");

    fn fresh() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        (dir, c)
    }

    #[test]
    fn the_example_pack_passes_its_own_rules() {
        let (p, problems) = check(EXAMPLE.as_bytes());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(p.unwrap().rows.len(), 1);
    }

    #[test]
    fn a_pack_with_unnamed_sources_or_unknown_fuel_is_refused_with_reasons() {
        let mut v: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
        v["rows"][0]["boil"][0]["source"] = "my_memory".into();
        v["rows"][0]["fuel_type"] = "Unobtainium".into();
        v["rows"][0]["per_liter"]["amount"] = (-1.0).into();
        v["rows"][0]["id"] = "Bad Id".into();
        let (_, problems) = check(v.to_string().as_bytes());
        let all = problems.join(" | ");
        for want in ["\"my_memory\" is not listed", "\"Unobtainium\" is not one the product form offers", "fuel per liter needs an amount above zero", "its id must be"] {
            assert!(all.contains(want), "{want}: {all}");
        }
        v["adjuvandum_pack"] = 2.into();
        v["kind"] = "plants".into();
        let all = check(v.to_string().as_bytes()).1.join(" | ");
        assert!(all.contains("newer Adjuvandum") && all.contains("not \"plants\""), "{all}");
        assert!(check(b"not json").1[0].contains("not an Adjuvandum pack"));
        assert!(check(&vec![b' '; MAX_BYTES as usize + 1]).1[0].contains("too large"));
    }

    #[test]
    fn an_added_pack_joins_the_table_and_its_stoves_lose_figures_only_when_removed() {
        let (_d, c) = fresh();
        let sha = sha256_hex(EXAMPLE.as_bytes());
        let pv = preview(&c, EXAMPLE.as_bytes()).unwrap();
        assert!(pv.problems.is_empty() && pv.replaces.is_none());
        assert_eq!(pv.pack.as_ref().unwrap().sha256, sha);
        assert!(add(&c, EXAMPLE.as_bytes(), "not the previewed file").is_err());
        add(&c, EXAMPLE.as_bytes(), &sha).unwrap();

        let t = crate::inventory::stoves::table(&c).unwrap();
        let r = t.row("example-reactor/reactor-17").expect("prefixed row");
        assert_eq!(r.pack.as_deref(), Some("Example: one canister stove"));
        assert_eq!(r.boil[0].source, "example-reactor/msr_guide");
        assert!(t.sources.contains_key("example-reactor/msr_guide") && t.sources.contains_key("msr_guide"));
        assert!(t.rows.len() > crate::inventory::stoves::rows().len());

        use crate::inventory::stoves::{save, stoves, StoveInput};
        save(&c, None, &StoveInput { name: "Reactor".into(), row_id: "example-reactor/reactor-17".into(), fuel_per_meal: Some(0.36), fuel_unit: Some("oz".into()), notes: None, ..Default::default() }).unwrap();
        assert_eq!(stoves(&c).unwrap()[0].fuel_type.as_deref(), Some("Isobutane blend"));
        assert_eq!(list(&c).unwrap()[0].used_by, vec!["Reactor".to_string()]);
        // Adding it again replaces it (same id), and says which version it replaces.
        assert_eq!(preview(&c, EXAMPLE.as_bytes()).unwrap().replaces.as_deref(), Some("1.0"));
        add(&c, EXAMPLE.as_bytes(), &sha).unwrap();
        assert_eq!(list(&c).unwrap().len(), 1);
        // Removed: its rows leave the table; the stove stays, without the row's fuel type.
        remove(&c, "example-reactor").unwrap();
        assert!(crate::inventory::stoves::table(&c).unwrap().row("example-reactor/reactor-17").is_none());
        let s = stoves(&c).unwrap();
        assert_eq!((s.len(), s[0].fuel_type.clone(), s[0].row_name.as_str()), (1, None, "A row no longer in the table"));
        assert!(remove(&c, "example-reactor").is_err());
    }
}
