//! Photos: the built-in photo library and the household's own.
//!
//! * **Built-in**: WebP files in data/photos/, made at build time by
//!   tools/photo-fetch from openly licensed iNaturalist photos. The manifest
//!   (compiled in) records each file's species, license and photographer for
//!   on-screen credit. The files ship with the installer as resources; the app
//!   reads them from disk only when a page shows them.
//! * **Household**: dated, located photos the household adds, kept inside the
//!   encrypted database like everything else they enter.
//!
//! Photos are handed to the screen as data: URLs, so the window never needs to
//! load a file or reach a network. Photos support learning but are never
//! proof of identity; every page that shows them says so.

use crate::db::{self, new_id, now_iso, DbError};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

pub const MAX_PHOTO_BYTES: usize = 15 * 1024 * 1024;
pub const NEVER_PROOF: &str = "Photos are never proof of identity.";

#[derive(Deserialize, Clone, Debug)]
struct Bundled {
    file: String,
    item: String,
    species: Option<String>,
    common: Option<String>,
    license: String,
    attribution: Option<String>,
    source: Option<String>,
    via: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    photos: Vec<Bundled>,
}

fn manifest() -> &'static [Bundled] {
    static M: OnceLock<Vec<Bundled>> = OnceLock::new();
    M.get_or_init(|| {
        serde_json::from_str::<Manifest>(include_str!("../../../data/photos/manifest.json")).map(|m| m.photos).unwrap_or_default()
    })
}

/// How many photos the built-in library lists (whether or not installed).
pub fn bundled_count() -> usize {
    manifest().len()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhotoRef {
    /// "bundled:<file>" or "household:<id>"; pass to `photo_data`.
    pub id: String,
    pub caption: String,
    /// "Photo: <photographer>, CC BY 4.0, via iNaturalist", or the household's own details.
    pub credit: String,
    pub source_url: Option<String>,
    pub household: bool,
    pub part: Option<String>,
    pub taken_on: Option<String>,
    pub place: Option<String>,
}

fn license_name(code: &str) -> String {
    match code {
        "cc0" => "CC0 (public domain)".into(),
        "cc-by" => "CC BY".into(),
        "cc-by-sa" => "CC BY-SA".into(),
        other => other.to_uppercase(),
    }
}

/// Photos of a catalog item: built-in ones that are installed, then the household's.
pub fn for_item(conn: &Connection, catalog_item_id: &str, photo_dir: Option<&Path>) -> Result<Vec<PhotoRef>, DbError> {
    let name: Option<String> = conn.query_row("SELECT name FROM catalog_item WHERE id = ?1", [catalog_item_id], |r| r.get(0)).optional()?;
    let mut out = vec![];
    if let (Some(name), Some(dir)) = (name, photo_dir) {
        for b in manifest().iter().filter(|b| b.item == name && dir.join(&b.file).is_file()) {
            let who = b.attribution.clone().unwrap_or_else(|| "unknown photographer".into());
            out.push(PhotoRef {
                id: format!("bundled:{}", b.file),
                caption: match (&b.species, &b.common) {
                    (Some(s), Some(c)) => format!("{c} ({s})"),
                    (Some(s), None) => s.clone(),
                    _ => name.clone(),
                },
                credit: format!("{who} · {} · via {}", license_name(&b.license), b.via.as_deref().unwrap_or("iNaturalist")),
                source_url: b.source.clone(),
                household: false,
                part: None,
                taken_on: None,
                place: None,
            });
        }
    }
    let mut stmt = conn.prepare(
        "SELECT id, caption, part, taken_on, place, taken_by FROM photo WHERE catalog_item_id = ?1 AND deleted = 0 ORDER BY taken_on DESC, created_at",
    )?;
    let rows = stmt.query_map([catalog_item_id], household_ref)?;
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn household_ref(r: &rusqlite::Row) -> rusqlite::Result<PhotoRef> {
    let (id, caption, part, taken_on, place, by): (String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>) =
        (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?);
    let credit = ["Household photo".to_string()]
        .into_iter()
        .chain(by.clone())
        .chain(taken_on.clone())
        .chain(place.clone())
        .collect::<Vec<_>>()
        .join(" · ");
    Ok(PhotoRef {
        id: format!("household:{id}"),
        caption: caption.unwrap_or_else(|| "Household photo".into()),
        credit,
        source_url: None,
        household: true,
        part,
        taken_on,
        place,
    })
}

/// A photo as a data: URL.
pub fn photo_data(conn: &Connection, id: &str, photo_dir: Option<&Path>) -> Result<String, InvError> {
    let bad = |m: &str| InvError::Invalid(m.into());
    if let Some(file) = id.strip_prefix("bundled:") {
        // Only names from the manifest: never a path the screen made up.
        let b = manifest().iter().find(|b| b.file == file).ok_or_else(|| bad("Unknown photo."))?;
        let dir = photo_dir.ok_or_else(|| bad("The photo library is not installed."))?;
        let bytes = std::fs::read(dir.join(&b.file)).map_err(|_| bad("This photo is not installed. Run npm run fetch:photos and rebuild."))?;
        return Ok(format!("data:image/webp;base64,{}", data_encoding::BASE64.encode(&bytes)));
    }
    if let Some(pid) = id.strip_prefix("household:") {
        let (mime, bytes): (String, Vec<u8>) = conn
            .query_row("SELECT mime, bytes FROM photo WHERE id = ?1 AND deleted = 0", [pid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or_else(|| bad("That photo no longer exists."))?;
        return Ok(format!("data:{mime};base64,{}", data_encoding::BASE64.encode(&bytes)));
    }
    Err(bad("Unknown photo."))
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PhotoInput {
    pub catalog_item_id: Option<String>,
    pub find_id: Option<String>,
    pub caption: Option<String>,
    pub part: Option<String>,
    pub taken_on: Option<String>,
    pub place: Option<String>,
    pub taken_by: Option<String>,
    pub mime: String,
    pub base64: String,
}

pub fn add_photo(conn: &Connection, p: &PhotoInput) -> Result<String, InvError> {
    let bad = |m: &str| InvError::Invalid(m.into());
    if !["image/jpeg", "image/png", "image/webp"].contains(&p.mime.as_str()) {
        return Err(bad("Add a JPEG, PNG or WebP photo."));
    }
    let bytes = data_encoding::BASE64.decode(p.base64.as_bytes()).map_err(|_| bad("The photo could not be read."))?;
    if bytes.len() > MAX_PHOTO_BYTES {
        return Err(bad("That photo is over 15 MB. Save a smaller copy first."));
    }
    if let Some(d) = &p.taken_on {
        crate::inventory::parse_date(d)?;
    }
    if p.catalog_item_id.is_none() && p.find_id.is_none() {
        return Err(bad("Say what the photo is of."));
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO photo (id, catalog_item_id, find_id, caption, part, taken_on, place, taken_by, mime, bytes, created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
        params![id, p.catalog_item_id, p.find_id, p.caption, p.part, p.taken_on, p.place, p.taken_by, p.mime, bytes, now_iso()],
    )?;
    db::log_change(conn, "photo", Some(&id), "created", "Household photo added")?;
    Ok(id)
}

pub fn delete_photo(conn: &Connection, id: &str) -> Result<(), InvError> {
    let pid = id.strip_prefix("household:").unwrap_or(id);
    // The bytes are cleared (secure_delete overwrites them); the row stays, marked deleted.
    let n = conn.execute("UPDATE photo SET deleted = 1, bytes = x'', modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![pid, now_iso()])?;
    if n == 0 {
        return Err(InvError::Invalid("Only the household's own photos can be removed.".into()));
    }
    db::log_change(conn, "photo", Some(pid), "deleted", "Household photo removed")?;
    Ok(())
}
