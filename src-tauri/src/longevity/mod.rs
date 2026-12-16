//! Longevity scoring (spec: "Longevity scoring"; batch F, author 2026-11-24).
//!
//! ```text
//! product (category, subcategory, name, attributes) ──► five ratings, 1-5, each with where it came from:
//!   shelf life      food: USDA FoodKeeper (data/reference/foodkeeper.tsv), by name and storage
//!   service life    the subcategory's estimate, moved by material (cast iron, nonstick, wool, cotton...)
//!   repairability   the subcategory's estimate, moved by material
//!   dependency      the item's power source or storage (refrigerated = needs power), else the estimate
//!   maintenance     the subcategory's estimate
//!   ...any of them  the household's own rating, which always wins
//! ──► one 0-100 score: rating 1-5 → 0, 25, 50, 75, 100, weighted (data/reference/longevity.json);
//!     a dimension that doesn't apply (a consumable has no service life) is left out.
//! ```
//!
//! Uses: the Longevity card on each product, Inventory sorted by it, the Longevity
//! report's rankings and weakest items, the upgrade spectrum from high tech to low
//! (a ferro rod beside the lighter), and flags in long Hunker-Down scenarios.

#[cfg(test)]
mod tests;

use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

const JSON: &str = include_str!("../../../data/reference/longevity.json");
const FOODKEEPER: &str = include_str!("../../../data/reference/foodkeeper.tsv");
pub const KEYS: [&str; 5] = ["dependency", "shelf", "service", "repair", "maintenance"];
pub const FOODKEEPER_CREDIT: &str = "USDA Food Safety and Inspection Service, FoodKeeper data (version 128, 2018), public domain: times are for best quality, not safety.";

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dimension {
    pub key: String,
    pub name: String,
    pub what: String,
    /// What 1 to 5 mean, in order.
    pub levels: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
struct Spec {
    #[serde(default)]
    shelf: Option<u8>,
    #[serde(default)]
    service: Option<u8>,
    #[serde(default)]
    repair: Option<u8>,
    #[serde(default)]
    dependency: Option<u8>,
    #[serde(default)]
    maintenance: Option<u8>,
    #[serde(default)]
    consumable: bool,
    #[serde(default)]
    note: Option<String>,
}
impl Spec {
    fn get(&self, k: &str) -> Option<u8> {
        match k {
            "shelf" => self.shelf,
            "service" => self.service,
            "repair" => self.repair,
            "dependency" => self.dependency,
            _ => self.maintenance,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
struct Material {
    #[serde(rename = "match")]
    words: Vec<String>,
    #[serde(default)]
    set: BTreeMap<String, u8>,
    #[serde(default)]
    add: BTreeMap<String, i8>,
    why: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Swap {
    #[serde(rename(deserialize = "match"))]
    #[serde(skip_serializing)]
    words: Vec<String>,
    pub purpose: String,
    /// From high tech to low.
    pub spectrum: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(rename = "_about")]
    about: String,
    weights: BTreeMap<String, f64>,
    dimensions: Vec<Dimension>,
    shelf_days: Vec<i64>,
    service_years: Vec<f64>,
    consumable_note: String,
    defaults: BTreeMap<String, BTreeMap<String, Spec>>,
    power_source: BTreeMap<String, u8>,
    materials: Vec<Material>,
    swaps: Vec<Swap>,
}

fn file() -> &'static File {
    static F: OnceLock<File> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(JSON).expect("data/reference/longevity.json"))
}

/// The standard, as shown in the app.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Standard {
    pub about: String,
    pub weights: BTreeMap<String, f64>,
    pub dimensions: Vec<Dimension>,
    pub consumable_note: String,
    pub sources: Vec<String>,
}

pub fn standard() -> Standard {
    let f = file();
    Standard {
        about: f.about.clone(),
        weights: f.weights.clone(),
        dimensions: f.dimensions.clone(),
        consumable_note: f.consumable_note.clone(),
        sources: vec![
            FOODKEEPER_CREDIT.into(),
            "France's repairability index (indice de réparabilité, since 2021): five criteria weighted equally, the nearest official precedent for combining criteria.".into(),
            "EN 45554:2020, general methods for assessing the ability to repair, reuse and upgrade energy-related products; ISO 15686, service life planning (its factor method gives no standard values).".into(),
        ],
    }
}

/// Whole words or phrases, in any case ("led" not in "sealed").
fn has(text: &str, phrase: &str) -> bool {
    let t = text.to_lowercase();
    let p = phrase.to_lowercase();
    let mut from = 0;
    while let Some(i) = t[from..].find(&p) {
        let s = from + i;
        let e = s + p.len();
        let before = t[..s].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = t[e..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = s + 1;
        while !t.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

// ------------------------------------------------------------ FoodKeeper

struct Food {
    /// FoodKeeper's category ("Produce / Fresh Fruits").
    category: String,
    name: String,
    subtitle: String,
    keywords: Vec<String>,
    pantry: Option<i64>,
    fridge: Option<i64>,
    freezer: Option<i64>,
}

fn foods() -> &'static [Food] {
    static F: OnceLock<Vec<Food>> = OnceLock::new();
    F.get_or_init(|| {
        FOODKEEPER
            .lines()
            .filter(|l| !l.starts_with('#'))
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                let n = |i: usize| c.get(i).and_then(|v| v.trim().parse().ok());
                Some(Food {
                    category: c.get(1)?.to_string(),
                    name: c.get(2)?.to_string(),
                    subtitle: c.get(3)?.to_string(),
                    keywords: c.get(4)?.split(',').map(|k| k.trim().to_lowercase()).filter(|k| k.len() > 2 && !STOP.contains(&k.as_str())).collect(),
                    pantry: n(5),
                    fridge: n(6),
                    freezer: n(7),
                })
            })
            .collect()
    })
}
const STOP: &[&str] = &["food", "foods", "goods", "can", "the", "and", "such", "other", "commercial", "commercially", "homemade", "label"];

/// The FoodKeeper food that best matches a product's name: the most of its keywords
/// found in the name, the food's own name counting double. None below two points.
fn food_for(name: &str, sub: Option<&str>) -> Option<&'static Food> {
    // The form of the food decides first: canned beans are not dried beans.
    const FORMS: [&[&str]; 5] = [&["canned", "can", "tinned", "tin"], &["dried", "dry", "dehydrated", "freeze-dried"], &["frozen"], &["fresh"], &["smoked"]];
    let form_of = |t: &str| FORMS.iter().position(|ws| ws.iter().any(|w| has(t, w)));
    let mine = form_of(name);
    // A shelf-stable product is never a fresh fruit, vegetable, meat or fish.
    let shelf_stable = matches!(sub, Some("Canned" | "Dry goods" | "Ready-to-eat meals" | "Beverages" | "Baby food and formula"));
    // What the product is: its last word ("beef jerky" is jerky).
    let head = name.split_whitespace().last().unwrap_or("").to_lowercase();
    let mut best: Option<(&Food, i32)> = None;
    for f in foods() {
        let hits = f.keywords.iter().filter(|k| has(name, k) && !FORMS.iter().any(|ws| ws.contains(&k.as_str()))).count() as i32;
        let named = has(name, &f.name);
        let theirs = form_of(&format!("{} {} {}", f.name, f.subtitle, f.keywords.join(" ")));
        let same_form = mine.is_some() && theirs == mine;
        // The food's own name, or two of its keywords (one when the form matches, as with
        // "Canned goods, low acid ... beans"), must be in the product's name.
        if !named && hits < 2 && !(same_form && hits >= 1) {
            continue;
        }
        let mut score = hits + if named { 2 } else { 0 };
        if f.keywords.contains(&head) || f.name.to_lowercase().split_whitespace().last() == Some(head.as_str()) {
            score += 1;
        }
        if mine.is_some() {
            score += match theirs {
                Some(_) if same_form => 3,
                Some(_) => -2,
                None => 0,
            };
        }
        if shelf_stable && ["Produce", "Meat / Fresh", "Poultry / Fresh", "Seafood / Fresh", "Seafood / Shellfish"].iter().any(|c| f.category.starts_with(c)) {
            score -= 4;
        }
        if score >= 2 && best.as_ref().is_none_or(|b| score > b.1) {
            best = Some((f, score));
        }
    }
    best.map(|b| b.0)
}

fn shelf_rating(days: i64) -> u8 {
    let t = &file().shelf_days;
    1 + t.iter().filter(|d| days >= **d).count() as u8
}

// ------------------------------------------------------------ a product

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub key: String,
    pub name: String,
    /// 1-5; None when it doesn't apply (a consumable's service life).
    pub value: Option<u8>,
    /// "yours", "foodkeeper", "power source", "storage", "material" or "estimate".
    pub source: String,
    pub why: Option<String>,
    /// What this value means in the standard.
    pub level: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Longevity {
    pub product_id: String,
    pub product: String,
    pub subcategory: Option<String>,
    pub consumable: bool,
    pub score: Option<f64>,
    pub ratings: Vec<Rating>,
    pub notes: Vec<String>,
    /// The same purpose from high tech to low, when one is known.
    pub swap: Option<Swap>,
    /// The household has changed at least one rating.
    pub edited: bool,
}

/// The 0-100 score from ratings (rating 1-5 → 0-100, weighted, leaving out what doesn't apply).
pub fn score(ratings: &[Rating]) -> Option<f64> {
    let w = &file().weights;
    let (mut sum, mut wsum) = (0.0, 0.0);
    for r in ratings {
        if let (Some(v), Some(wt)) = (r.value, w.get(&r.key)) {
            sum += (v as f64 - 1.0) * 25.0 * wt;
            wsum += wt;
        }
    }
    (wsum > 0.0).then(|| (sum / wsum).round())
}

fn spec_for(code: i64, sub: Option<&str>) -> Spec {
    let d = file().defaults.get(&code.to_string());
    d.and_then(|m| sub.and_then(|s| m.get(s)).or_else(|| m.get("_"))).cloned().unwrap_or(Spec { shelf: Some(3), service: Some(3), repair: Some(3), dependency: Some(3), maintenance: Some(3), ..Default::default() })
}

/// Work out a product's longevity from its row.
fn compute(id: &str, name: &str, code: i64, sub: Option<&str>, attrs: &serde_json::Value) -> Longevity {
    let f = file();
    let spec = spec_for(code, sub);
    let txt = |k: &str| attrs.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let words = format!("{name} {} {}", txt("fiber_content"), txt("material"));
    let mut notes: Vec<String> = spec.note.iter().cloned().collect();
    if spec.consumable {
        notes.push(f.consumable_note.clone());
    }
    let mut out: BTreeMap<&str, (Option<u8>, String, Option<String>)> = BTreeMap::new();
    for k in KEYS {
        let applies = !spec.consumable || k == "shelf" || k == "dependency";
        out.insert(k, (if applies { spec.get(k) } else { None }, "estimate".into(), None));
    }
    // Food shelf life from FoodKeeper, by how it is stored.
    let is_food = code == 1 && sub != Some("Filters");
    let storage = txt("storage_type");
    if is_food {
        if let Some(food) = food_for(name, sub) {
            let days = match storage.as_str() {
                "Frozen" => food.freezer.or(food.fridge).or(food.pantry),
                "Refrigerated" => food.fridge.or(food.pantry),
                _ => food.pantry.or(food.fridge).or(food.freezer),
            };
            if let Some(d) = days {
                let label = if food.subtitle.is_empty() { food.name.clone() } else { format!("{}, {}", food.name, food.subtitle) };
                let span = if d >= 36500 { "indefinitely".to_string() } else if d >= 365 { format!("about {:.0} {}", d as f64 / 365.25, if d < 730 { "year" } else { "years" }) } else { format!("about {d} days") };
                out.insert("shelf", (Some(shelf_rating(d)), "foodkeeper".into(), Some(format!("USDA FoodKeeper, {label}: keeps {span} unopened."))));
            }
        }
    }
    // Dependency from how it's kept or powered.
    if is_food && (storage == "Refrigerated" || storage == "Frozen") {
        out.insert("dependency", (Some(1), "storage".into(), Some(format!("{storage}: it needs power to stay cold."))));
    }
    if code == 2 && txt("storage") == "Refrigerated" {
        out.insert("dependency", (Some(1), "storage".into(), Some("Refrigerated: it needs power to stay cold.".into())));
    }
    if let Some(v) = f.power_source.get(&txt("power_source")) {
        out.insert("dependency", (Some(*v), "power source".into(), Some(format!("Power source: {}.", txt("power_source")))));
    }
    // Materials move the estimates (never a FoodKeeper figure or a stated power source).
    for m in &f.materials {
        if !m.words.iter().any(|w| has(&words, w)) {
            continue;
        }
        for (k, v) in &m.set {
            if let Some(e) = out.get_mut(k.as_str()) {
                if e.0.is_some() && (e.1 == "estimate" || e.1 == "material") {
                    *e = (Some(*v), "material".into(), Some(m.why.clone()));
                }
            }
        }
        for (k, d) in &m.add {
            if let Some(e) = out.get_mut(k.as_str()) {
                if let (Some(v), true) = (e.0, e.1 == "estimate" || e.1 == "material") {
                    *e = (Some((v as i8 + d).clamp(1, 5) as u8), "material".into(), Some(m.why.clone()));
                }
            }
        }
    }
    // Clothing: warm when wet (spec: "Clothing adds fiber content and warm-when-wet").
    if txt("warm_when_wet").eq_ignore_ascii_case("no") || attrs.get("warm_when_wet").and_then(|v| v.as_bool()) == Some(false) {
        notes.push("Not warm when wet: in cold, wet weather keep a wool or synthetic layer as well.".into());
    }
    // The household's own ratings win.
    let mine = attrs.get("longevity").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    let mut edited = false;
    for k in KEYS {
        if let Some(v) = mine.get(k).and_then(|v| v.as_u64()).filter(|v| (1..=5).contains(v)) {
            out.insert(k, (Some(v as u8), "yours".into(), None));
            edited = true;
        }
    }
    let ratings: Vec<Rating> = KEYS
        .iter()
        .map(|k| {
            let (value, source, why) = out.remove(k).unwrap_or((None, "estimate".into(), None));
            let dim = f.dimensions.iter().find(|d| d.key == *k);
            Rating {
                key: k.to_string(),
                name: dim.map(|d| d.name.clone()).unwrap_or_default(),
                level: value.and_then(|v| dim.and_then(|d| d.levels.get(v as usize - 1).cloned())),
                value,
                source,
                why,
            }
        })
        .collect();
    let swap = f.swaps.iter().find(|s| s.words.iter().any(|w| has(name, w))).cloned();
    Longevity { product_id: id.into(), product: name.into(), subcategory: sub.map(String::from), consumable: spec.consumable, score: score(&ratings), ratings, notes, swap, edited }
}

type Row = (String, String, i64, Option<String>, Option<String>);

fn rows(conn: &Connection, id: Option<&str>) -> Result<Vec<Row>, InvError> {
    let sql = "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, c.code, s.name, p.attributes FROM product p
               JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
               WHERE p.deleted = 0 AND (?1 IS NULL OR p.id = ?1)";
    Ok(conn.prepare(sql)?.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?)
}

fn from_row((id, name, code, sub, attrs): &Row) -> Longevity {
    let a: serde_json::Value = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    compute(id, name, *code, sub.as_deref(), &a)
}

pub fn of(conn: &Connection, product_id: &str) -> Result<Longevity, InvError> {
    rows(conn, Some(product_id))?.first().map(from_row).ok_or_else(|| InvError::Invalid("That product no longer exists.".into()))
}

/// Every product's longevity, for rankings and sorting.
pub fn all(conn: &Connection) -> Result<Vec<Longevity>, InvError> {
    Ok(rows(conn, None)?.iter().map(from_row).collect())
}

/// Product id → score, for sorting Inventory.
pub fn scores(conn: &Connection) -> Result<HashMap<String, f64>, InvError> {
    Ok(all(conn)?.into_iter().filter_map(|l| l.score.map(|s| (l.product_id, s))).collect())
}

/// Save the household's own ratings (1-5 by dimension), or None to go back to the defaults.
pub fn save(conn: &Connection, product_id: &str, ratings: Option<&BTreeMap<String, u8>>) -> Result<(), InvError> {
    let attrs: Option<Option<String>> = conn.query_row("SELECT attributes FROM product WHERE id = ?1 AND deleted = 0", [product_id], |r| r.get(0)).optional()?;
    let Some(attrs) = attrs else { return Err(InvError::Invalid("That product no longer exists.".into())) };
    let mut a: serde_json::Map<String, serde_json::Value> = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    match ratings {
        Some(r) => {
            for (k, v) in r {
                if !KEYS.contains(&k.as_str()) || !(1..=5).contains(v) {
                    return Err(InvError::Invalid(format!("Each rating is 1 to 5 ({k}: {v}).")));
                }
            }
            a.insert("longevity".into(), serde_json::to_value(r).expect("json"));
        }
        None => {
            a.remove("longevity");
        }
    }
    conn.execute("UPDATE product SET attributes = ?2, modified_at = ?3 WHERE id = ?1", params![product_id, serde_json::Value::Object(a).to_string(), crate::db::now_iso()])?;
    crate::db::log_change(conn, "product", Some(product_id), "updated", "Longevity ratings changed")?;
    Ok(())
}

/// The upper end of a service-life rating, in days (5 = no end).
pub fn service_days(rating: u8) -> Option<f64> {
    file().service_years.get(rating as usize - 1).map(|y| y * 365.25)
}

/// Critical, durable items likely to wear out within `days` (long Hunker-Down scenarios),
/// with the low-tech end of their upgrade spectrum when one is known.
pub fn short_lived_critical(conn: &Connection, days: i64) -> Result<Vec<String>, InvError> {
    let critical: Vec<String> = conn.prepare("SELECT id FROM product WHERE deleted = 0 AND critical = 1")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut out = vec![];
    for id in critical {
        let l = of(conn, &id)?;
        let Some(s) = l.ratings.iter().find(|r| r.key == "service").and_then(|r| r.value) else { continue };
        if service_days(s).is_some_and(|d| d < days as f64) {
            let low = l.swap.as_ref().and_then(|w| w.spectrum.last()).map(|x| format!(" A lower-tech backup: {x}.")).unwrap_or_default();
            out.push(format!("{}: may wear out before day {days} (service life {}).{low}", l.product, l.ratings.iter().find(|r| r.key == "service").and_then(|r| r.level.clone()).unwrap_or_default().to_lowercase()));
        }
    }
    Ok(out)
}
