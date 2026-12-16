//! The safety gates, enforced in the backend (CLAUDE.md: never weakened).
//!
//! Until Phase 4 these lived only in the Create New Entry screen, so anything
//! that called the backend directly could skip them. Now every path that puts
//! a plant or fungus into the household's records goes through here:
//!
//! * `check_stock`  Create New Entry, Quick save and Add stock, for a product
//!                  that came from a catalog entry.
//! * `check_find`   logging a plant or mushroom found in the wild.
//!
//! The gates:
//!
//! 1. **Look-alike warning.** If the catalog entry has one, the person must
//!    confirm they have read it.
//! 2. **Mushroom identification checklist.** All four checks (spore print with
//!    its color, base dug up for a cup, cross-section, habitat). For finds the
//!    database schema enforces this too (migration 0009).
//! 3. **Carrot family (Apiaceae).** Never foraged: in stock only as bought or
//!    garden-grown; as a find, only as a sighting, never harvested. The family
//!    comes from data/reference/plants.json, with the catalog's own wording
//!    ("carrot family", "carrot-family", "Apiaceae") as a second net.
//! 4. **Dangerous plants and deadly fungi** (the red rows) are for
//!    identification only: never stocked, never harvested.
//!
//! The app never confirms a plant or mushroom as safe, and photos are never
//! proof of identity.

use crate::db::DbError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

// ------------------------------------------------------------- plants.json

#[derive(Deserialize, Clone, Debug)]
pub struct PlantInfo {
    pub kind: String,
    #[serde(default)]
    pub sci: Vec<String>,
    pub family: Option<String>,
}

#[derive(Deserialize)]
struct PlantsFile {
    items: HashMap<String, PlantInfo>,
    #[serde(default)]
    lookalike_ignore: Vec<(String, String, String)>,
}

fn plants_file() -> &'static PlantsFile {
    static F: OnceLock<PlantsFile> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(include_str!("../../../data/reference/plants.json")).expect("data/reference/plants.json"))
}

/// Scientific names and family for a catalog item, by its exact name.
pub fn plant(name: &str) -> Option<&'static PlantInfo> {
    plants_file().items.get(name)
}

/// Look-alike pairs the import must not link (a name mentioned for another reason).
pub fn lookalike_ignored(item: &str, other: &str) -> bool {
    plants_file().lookalike_ignore.iter().any(|(a, b, _)| a == item && b == other)
}

// ------------------------------------------------------------------- gates

/// What a catalog entry demands before it can be stocked or logged.
#[derive(Debug, Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gates {
    pub name: String,
    /// The look-alike warning, if there is a real one ("None significant" is not).
    pub look_alike: Option<String>,
    pub fungus: bool,
    pub carrot_family: bool,
    /// Red rows: dangerous plants and deadly fungi.
    pub dangerous: bool,
    /// The spore print color the catalog expects, for fungi.
    pub spore_print: Option<String>,
}

impl Gates {
    pub fn any(&self) -> bool {
        self.look_alike.is_some() || self.fungus || self.carrot_family || self.dangerous
    }
}

pub fn gates(conn: &Connection, catalog_item_id: &str) -> Result<Option<Gates>, DbError> {
    let row: Option<(String, String, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT name, extra, what, tags FROM catalog_item WHERE id = ?1",
            [catalog_item_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((name, extra, what, tags)) = row else { return Ok(None) };
    let extra: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&extra).unwrap_or_default();
    let col = |k: &str| extra.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
    let info = plant(&name);

    let look_alike = col("Look-alike warning").filter(|w| !w.to_lowercase().starts_with("none")).map(String::from);
    let fungus = col("Spore print (fungi)").is_some() || info.is_some_and(|p| p.kind == "fungus");
    // The catalog's wording names the item's own family only in its name, Group,
    // What or Tags; other columns may name a look-alike's family ("same family
    // as poison hemlock"), so the free-text net reads only those.
    let own_text =
        [col("Group"), what.as_deref(), tags.as_deref(), Some(name.as_str())].into_iter().flatten().collect::<Vec<_>>().join(" ").to_lowercase();
    let carrot_family = info.and_then(|p| p.family.as_deref()) == Some("Apiaceae")
        || ["carrot family", "carrot-family", "apiaceae"].iter().any(|k| own_text.contains(k));
    let group = col("Group").unwrap_or("").to_lowercase();
    let rating = col("Combined clinical rating").unwrap_or("").to_uppercase();
    let dangerous = group.contains("never") || rating.starts_with("DANGEROUS") || rating.starts_with("DEADLY");
    Ok(Some(Gates {
        name,
        look_alike,
        fungus,
        carrot_family,
        dangerous,
        spore_print: if fungus { col("Spore print (fungi)").map(String::from) } else { None },
    }))
}

/// The gates for whatever the screen has: a catalog entry, a product (its
/// catalog entry, or its name), or just a typed name.
pub fn gates_for(conn: &Connection, catalog_item_id: Option<&str>, product_id: Option<&str>, name: Option<&str>) -> Result<Option<Gates>, DbError> {
    let mut cat = catalog_item_id.map(String::from);
    let mut nm = name.map(String::from);
    if cat.is_none() {
        if let Some(p) = product_id {
            if let Some((c, n)) = conn
                .query_row("SELECT catalog_item_id, name FROM product WHERE id = ?1", [p], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)))
                .optional()?
            {
                cat = c;
                nm = Some(n);
            }
        }
    }
    let id = match cat {
        Some(c) => Some(c),
        None => match nm {
            Some(n) => herbal_by_name(conn, &n)?,
            None => None,
        },
    };
    match id {
        Some(i) => Ok(gates(conn, &i)?.filter(|g| g.any())),
        None => Ok(None),
    }
}

// -------------------------------------------------------------- the checks

/// The mushroom identification checklist.
#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MushroomChecks {
    pub spore_print: bool,
    pub spore_print_color: Option<String>,
    pub base_cup: bool,
    pub cross_section: bool,
    pub habitat: bool,
}

impl MushroomChecks {
    pub fn complete(&self) -> bool {
        self.spore_print
            && self.base_cup
            && self.cross_section
            && self.habitat
            && self.spore_print_color.as_deref().is_some_and(|c| !c.trim().is_empty())
    }
}

pub const MUSHROOM_STEPS: [&str; 4] = [
    "Spore print taken, its color recorded, and it matches",
    "Base dug up and checked for a cup (volva)",
    "Cut in cross-section and checked",
    "Habitat and what it grows on match",
];

/// What the person confirmed on screen. Sent with the entry; checked here.
#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SafetyAck {
    pub look_alike_seen: bool,
    pub mushroom: MushroomChecks,
    /// Bought or garden-grown, not foraged. (For a find: from the household's own garden.)
    pub not_foraged: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("{}", .0.join(" "))]
pub struct GateRefused(pub Vec<String>);

const LOOK: &str = "Read the look-alike warning and confirm you have seen it.";
const CHECKLIST: &str = "Complete every step of the mushroom identification checklist, including the spore print color.";

/// The herbal-tab catalog entry a product name means, if the name is exactly
/// one ("Morel" entered as a new product still meets the morel's gates).
pub fn herbal_by_name(conn: &Connection, name: &str) -> Result<Option<String>, DbError> {
    let n = name.trim();
    if n.is_empty() {
        return Ok(None);
    }
    let mut stmt = conn.prepare(
        "SELECT id, name FROM catalog_item WHERE deleted = 0 AND sheet = '2b Herbal Remedies'",
    )?;
    let key = crate::catalog::normalize(n);
    let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows.into_iter().find(|(_, cn)| crate::catalog::normalize(cn) == key).map(|(id, _)| id))
}

/// Stocking a product: from a catalog entry, or named exactly like a plant or fungus in the herbal catalog.
pub fn check_stock(
    conn: &Connection,
    catalog_item_id: Option<&str>,
    name: &str,
    ack: Option<&SafetyAck>,
) -> Result<(), crate::inventory::InvError> {
    let id = match catalog_item_id {
        Some(id) => Some(id.to_string()),
        None => herbal_by_name(conn, name)?,
    };
    let Some(id) = id else { return Ok(()) };
    let Some(g) = gates(conn, &id)? else { return Ok(()) };
    let none = SafetyAck::default();
    let ack = ack.unwrap_or(&none);
    let mut out = Vec::new();
    if g.dangerous {
        out.push(format!("{} is kept for identification only and can't be stocked.", g.name));
    }
    if g.look_alike.is_some() && !ack.look_alike_seen {
        out.push(LOOK.into());
    }
    if g.fungus && !ack.mushroom.complete() {
        out.push(CHECKLIST.into());
    }
    if g.carrot_family && !ack.not_foraged {
        out.push("Carrot-family plants can be logged only as bought or garden-grown, never foraged.".into());
    }
    if out.is_empty() {
        Ok(())
    } else {
        Err(crate::inventory::InvError::Invalid(out.join(" ")))
    }
}

/// Does a recorded spore print color agree with the catalog's?
/// Both are compared as words: "white" agrees with "White to cream".
pub fn spore_color_matches(expected: &str, recorded: &str) -> bool {
    let words = |s: &str| -> Vec<String> {
        s.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 2 && *w != "and" && *w != "the").map(String::from).collect()
    };
    let e = words(expected);
    words(recorded).iter().any(|w| e.contains(w))
}

/// Logging a find. Returns the problems, if any; an empty list means it may be saved.
pub fn check_find(g: Option<&Gates>, kind: &str, harvested: bool, ack: &SafetyAck) -> Vec<String> {
    let mut out = Vec::new();
    let fungus = kind == "fungus" || g.is_some_and(|g| g.fungus);
    if fungus && !ack.mushroom.complete() {
        out.push(CHECKLIST.into());
    }
    match g {
        None => {
            if harvested {
                out.push("An unidentified find can be recorded only as a sighting, never harvested.".into());
            }
        }
        Some(g) => {
            if g.look_alike.is_some() && !ack.look_alike_seen {
                out.push(LOOK.into());
            }
            if harvested && g.carrot_family && !ack.not_foraged {
                out.push("Carrot-family plants are never foraged. Harvest only from your own garden, or record this as a sighting.".into());
            }
            if harvested && g.dangerous {
                out.push(format!("{} is dangerous. Record it as a sighting only.", g.name));
            }
            if harvested && fungus {
                if let (Some(exp), Some(rec)) = (&g.spore_print, &ack.mushroom.spore_print_color) {
                    if !spore_color_matches(exp, rec) {
                        out.push(format!(
                            "The spore print you recorded ({rec}) does not match {} ({exp}). Record it as a sighting only, and do not eat it.",
                            g.name
                        ));
                    }
                }
            }
        }
    }
    out
}
