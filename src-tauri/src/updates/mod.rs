//! Newer public data (Phase 10, author's decisions of 2026-11-24 and 2026-12-02).
//!
//! The household presses **Check for newer data** (Settings). Nothing runs on its own.
//! Two sources can change:
//!
//! * **USDA foods.** SR Legacy is USDA's final release (2018) and never changes; Foundation
//!   Foods is re-released about twice a year. The check reads USDA's download page for the
//!   newest Foundation Foods file, downloads it (about 4 MB), checks every file and column
//!   the app reads, and builds a new table: the built-in SR Legacy rows plus the new
//!   Foundation rows. It reports what changed and how it moves the household's own items
//!   (estimated calories per serving), then keeps the table in the app's folder; it is
//!   used from the next start (`usda::use_downloaded`).
//! * **Radio** (Inventory › Radio): its download now keeps the stations already there when
//!   a source comes back empty or unreadable, and reports what was added and removed.
//!
//! If a source changed its layout, the old data stays and the report says so plainly,
//! naming what is missing, so a software update can follow (author, 2026-11-24).

use crate::inventory::InvError;
use crate::usda::{self, Table};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;

pub const USDA_PAGE: &str = "https://fdc.nal.usda.gov/download-datasets";
pub fn usda_zip_url(release: &str) -> String {
    format!("https://fdc.nal.usda.gov/fdc-datasets/FoodData_Central_foundation_food_csv_{release}.zip")
}

/// (app key, USDA nutrient ids in order of preference, multiply by): the same as
/// tools/usda-convert, which built the table that ships with the app.
const NUTRIENTS: &[(&str, &[u32], f64)] = &[
    ("calories", &[1008, 2048, 2047], 1.0),
    ("protein_g", &[1003], 1.0),
    ("total_fat_g", &[1004, 1085], 1.0),
    ("carbs_g", &[1005, 1050], 1.0),
    ("fiber_g", &[1079, 2033], 1.0),
    ("total_sugars_g", &[2000, 1063], 1.0),
    ("added_sugars_g", &[1235], 1.0),
    ("saturated_fat_g", &[1258], 1.0),
    ("trans_fat_g", &[1257], 1.0),
    ("mono_fat_g", &[1292], 1.0),
    ("poly_fat_g", &[1293], 1.0),
    ("omega3_ala_g", &[1404, 1270], 1.0),
    ("omega3_epa_mg", &[1278, 2023], 1000.0),
    ("omega3_dha_mg", &[1272, 2025], 1000.0),
    ("omega6_la_g", &[1316, 1269], 1.0),
    ("cholesterol_mg", &[1253], 1.0),
    ("sodium_mg", &[1093], 1.0),
    ("potassium_mg", &[1092], 1.0),
    ("magnesium_mg", &[1090], 1.0),
    ("calcium_mg", &[1087], 1.0),
    ("vitamin_c_mg", &[1162], 1.0),
    ("zinc_mg", &[1095], 1.0),
    ("thiamin_mg", &[1165], 1.0),
    ("riboflavin_mg", &[1166], 1.0),
    ("niacin_mg", &[1167], 1.0),
    ("pantothenic_acid_mg", &[1170], 1.0),
    ("vitamin_b6_mg", &[1175], 1.0),
    ("biotin_ug", &[1176], 1.0),
    ("folate_food_ug", &[1187], 1.0),
    ("folic_acid_ug", &[1186], 1.0),
    ("vitamin_b12_ug", &[1178], 1.0),
    ("iron_mg", &[1089], 1.0),
    ("vitamin_d_ug", &[1114], 1.0),
    ("phosphorus_mg", &[1091], 1.0),
    ("vitamin_a_ug", &[1106], 1.0),
    ("vitamin_e_mg", &[1109], 1.0),
    ("selenium_ug", &[1103], 1.0),
    ("choline_mg", &[1180], 1.0),
    ("vitamin_k_ug", &[1185], 1.0),
    ("copper_ug", &[1098], 1000.0),
    ("manganese_mg", &[1101], 1.0),
    ("iodine_ug", &[1100], 1.0),
    ("molybdenum_ug", &[1102], 1.0),
    ("fluoride_mg", &[1099], 0.001),
];

/// The files and columns the conversion reads, by position. If USDA moves or renames
/// any of them, the update stops and keeps the old table.
const NEEDS: &[(&str, &[(usize, &str)])] = &[
    ("food.csv", &[(0, "fdc_id"), (2, "description"), (3, "food_category_id")]),
    ("food_nutrient.csv", &[(1, "fdc_id"), (2, "nutrient_id"), (3, "amount")]),
    ("food_category.csv", &[(0, "id"), (2, "description")]),
    ("food_portion.csv", &[(1, "fdc_id"), (3, "amount"), (4, "measure_unit_id"), (5, "portion_description"), (6, "modifier"), (7, "gram_weight")]),
    ("measure_unit.csv", &[(0, "id"), (1, "name")]),
    ("foundation_food.csv", &[(0, "fdc_id")]),
];

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemChange {
    pub product: String,
    pub food: String,
    /// Estimated calories per serving, before and after (None = not measured).
    pub before: Option<f64>,
    pub after: Option<f64>,
    /// Other nutrients whose estimate moved by more than 5%.
    pub others: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsdaReport {
    /// "up_to_date", "updated" or "format_changed".
    pub status: String,
    pub current: String,
    pub newest: Option<String>,
    /// Plain words for the household.
    pub message: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub items: Vec<ItemChange>,
}

/// The newest Foundation Foods release named on USDA's download page.
pub fn newest_release(page: &str) -> Option<String> {
    let key = "foundation_food_csv_";
    page.match_indices(key)
        .filter_map(|(i, _)| page.get(i + key.len()..i + key.len() + 10))
        .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-' && d.chars().filter(|c| c.is_ascii_digit()).count() == 8)
        .map(String::from)
        .max()
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r', '|'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fmt(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// The CSV files in the zip, by file name (folders inside the zip ignored).
fn files(zip_bytes: &[u8]) -> Result<HashMap<String, String>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| format!("the download is not a readable zip file ({e})"))?;
    let mut out = HashMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        if NEEDS.iter().any(|(n, _)| *n == name) {
            let mut s = String::new();
            f.read_to_string(&mut s).map_err(|e| format!("{name} could not be read ({e})"))?;
            out.insert(name, s);
        }
    }
    Ok(out)
}

/// Check every needed file and column; the problems, in plain words.
pub fn layout_problems(files: &HashMap<String, String>) -> Vec<String> {
    let mut out = vec![];
    for (name, cols) in NEEDS {
        let Some(text) = files.get(*name) else {
            out.push(format!("{name} is missing"));
            continue;
        };
        let header: Vec<String> = csv::ReaderBuilder::new()
            .from_reader(text.as_bytes())
            .headers()
            .map(|h| h.iter().map(|s| s.trim().to_string()).collect())
            .unwrap_or_default();
        for (i, col) in *cols {
            if header.get(*i).map(String::as_str) != Some(*col) {
                out.push(format!("{name} no longer has the column \"{col}\" where it was"));
            }
        }
    }
    out
}

fn rows(text: &str) -> impl Iterator<Item = csv::StringRecord> + '_ {
    csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes()).into_records().filter_map(Result::ok)
}

/// The Foundation rows, in the table's layout (one line each, without the header).
pub fn foundation_lines(files: &HashMap<String, String>) -> BTreeMap<u64, String> {
    let cats: HashMap<String, String> = rows(&files["food_category.csv"]).map(|r| (r[0].to_string(), r[2].to_string())).collect();
    let units: HashMap<String, String> = rows(&files["measure_unit.csv"]).map(|r| (r[0].to_string(), r[1].to_string())).collect();
    let keep: HashSet<u64> = rows(&files["foundation_food.csv"]).filter_map(|r| r.get(0)?.parse().ok()).collect();
    struct Food {
        description: String,
        category: String,
        values: HashMap<u32, f64>,
        portions: Vec<(String, f64)>,
    }
    let mut foods: BTreeMap<u64, Food> = BTreeMap::new();
    for r in rows(&files["food.csv"]) {
        let Ok(id) = r[0].parse::<u64>() else { continue };
        if keep.contains(&id) {
            foods.insert(id, Food { description: clean(&r[2]), category: cats.get(&r[3]).cloned().unwrap_or_default(), values: HashMap::new(), portions: vec![] });
        }
    }
    let wanted: HashSet<u32> = NUTRIENTS.iter().flat_map(|(_, ids, _)| ids.iter().copied()).collect();
    for r in rows(&files["food_nutrient.csv"]) {
        let (Some(Ok(id)), Some(Ok(nid)), Some(Ok(amount))) = (r.get(1).map(str::parse::<u64>), r.get(2).map(str::parse::<u32>), r.get(3).map(str::parse::<f64>)) else { continue };
        if wanted.contains(&nid) {
            if let Some(f) = foods.get_mut(&id) {
                f.values.insert(nid, amount);
            }
        }
    }
    for r in rows(&files["food_portion.csv"]) {
        let Some(Ok(id)) = r.get(1).map(str::parse::<u64>) else { continue };
        let Some(f) = foods.get_mut(&id) else { continue };
        let Some(Ok(grams)) = r.get(7).map(str::parse::<f64>) else { continue };
        if !(grams > 0.0) {
            continue;
        }
        let unit = units.get(&r[4]).filter(|u| u.as_str() != "undetermined").cloned().unwrap_or_default();
        let label = clean(&[r[3].trim(), unit.as_str(), r[5].trim(), r[6].trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "));
        if !label.is_empty() && !f.portions.iter().any(|(l, _)| *l == label) {
            f.portions.push((label, grams));
        }
    }
    foods
        .into_iter()
        .map(|(id, f)| {
            let mut line = format!("{id}\tFoundation\t{}\t{}", f.description, clean(&f.category));
            for (_, ids, mult) in NUTRIENTS {
                line.push('\t');
                if let Some(v) = ids.iter().find_map(|i| f.values.get(i)) {
                    line.push_str(&fmt(v * mult));
                }
            }
            let portions: Vec<String> = f.portions.iter().map(|(l, g)| format!("{}={}", l.replace('=', " "), fmt(*g))).collect();
            line.push('\t');
            line.push_str(&portions.join("|"));
            (id, line)
        })
        .collect()
}

/// The new table: the built-in header and SR Legacy rows, then the new Foundation rows.
pub fn build_table(built_in: &str, release: &str, foundation: &BTreeMap<u64, String>) -> String {
    let mut out = String::new();
    out.push_str("# USDA FoodData Central reference foods, per 100 g of food.\n");
    out.push_str(&format!("# Source: U.S. Department of Agriculture, Agricultural Research Service, FoodData Central (https://fdc.nal.usda.gov), SR Legacy (April 2018) and Foundation Foods ({release}). Public domain (CC0 1.0).\n"));
    out.push_str("# Updated by Adjuvandum (Settings › Newer public data).\n");
    out.push_str(&format!("# release: {release}\n"));
    out.push_str(usda::header_of(built_in).unwrap_or_default());
    out.push('\n');
    let mut all: BTreeMap<u64, &str> = BTreeMap::new();
    for l in built_in.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).skip(1) {
        let mut f = l.split('\t');
        if let (Some(Ok(id)), Some("SR Legacy")) = (f.next().map(str::parse::<u64>), f.next()) {
            all.insert(id, l);
        }
    }
    for (id, l) in foundation {
        all.insert(*id, l);
    }
    for l in all.values() {
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn per_serving(t: &Table, fdc: u64, key: &str, grams: f64) -> Option<f64> {
    let i = t.keys.iter().position(|k| k == key)?;
    let f = t.foods.iter().find(|f| f.fdc_id == fdc)?;
    f.values.get(i).copied().flatten().map(|v| v * grams / 100.0)
}

/// Compare two tables: foods added, removed and changed (Foundation only), and how the
/// household's own items that use a reference food would move.
pub fn compare(conn: &Connection, old: &Table, new: &Table) -> Result<(usize, usize, usize, Vec<ItemChange>), InvError> {
    let o: HashMap<u64, &usda::RefFood> = old.foods.iter().filter(|f| f.source == "Foundation").map(|f| (f.fdc_id, f)).collect();
    let n: HashMap<u64, &usda::RefFood> = new.foods.iter().filter(|f| f.source == "Foundation").map(|f| (f.fdc_id, f)).collect();
    let added = n.keys().filter(|k| !o.contains_key(k)).count();
    let removed = o.keys().filter(|k| !n.contains_key(k)).count();
    let changed = n.iter().filter(|(k, f)| o.get(k).is_some_and(|g| g.values != f.values)).count();

    let mut items = vec![];
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT COALESCE(brand || ' ', '') || name, attributes FROM product WHERE active = 1 AND json_extract(attributes, '$.reference_fdc_id') IS NOT NULL ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (product, attrs) in rows {
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let fdc = a["reference_fdc_id"].as_u64().or_else(|| a["reference_fdc_id"].as_str().and_then(|s| s.parse().ok()));
        let grams = a["serving_size_g"].as_f64().or_else(|| a["serving_size_g"].as_str().and_then(|s| s.parse().ok()));
        let (Some(fdc), Some(grams)) = (fdc, grams) else { continue };
        let food = new.foods.iter().chain(old.foods.iter()).find(|f| f.fdc_id == fdc).map(|f| f.description.clone()).unwrap_or_default();
        let before = per_serving(old, fdc, "calories", grams);
        let after = per_serving(new, fdc, "calories", grams);
        let mut others = vec![];
        for k in new.keys.iter().filter(|k| k.as_str() != "calories") {
            let (b, x) = (per_serving(old, fdc, k, grams), per_serving(new, fdc, k, grams));
            let moved = match (b, x) {
                (Some(b), Some(x)) => (x - b).abs() > 0.05 * b.abs().max(1e-9),
                (None, None) => false,
                _ => true,
            };
            if moved {
                others.push(k.clone());
            }
        }
        let cal_moved = match (before, after) {
            (Some(b), Some(x)) => (x - b).abs() > 0.5,
            (None, None) => false,
            _ => true,
        };
        if cal_moved || !others.is_empty() {
            items.push(ItemChange { product, food, before, after, others });
        }
    }
    Ok((added, removed, changed, items))
}

/// Fetch a file whole (the household pressed the button). Binary-safe.
pub fn fetch_bytes(url: &str, limit: u64) -> Result<Vec<u8>, InvError> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(90)).user_agent("Adjuvandum (offline preparedness app)").build();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| InvError::Invalid(format!("Could not download {url}: {e}. Is this computer connected to the internet?")))?;
    let mut out = vec![];
    resp.into_reader().take(limit).read_to_end(&mut out).map_err(|e| InvError::Invalid(format!("Could not read {url}: {e}")))?;
    Ok(out)
}

/// The first half of a check, with no database held: what USDA offers, and the file.
pub struct Fetched {
    pub newest: Option<String>,
    pub zip: Option<Vec<u8>>,
}

pub fn fetch_usda(current: &str) -> Result<Fetched, InvError> {
    let page = String::from_utf8_lossy(&fetch_bytes(USDA_PAGE, 8 * 1024 * 1024)?).into_owned();
    let newest = newest_release(&page);
    let zip = match &newest {
        Some(n) if n.as_str() > current => Some(fetch_bytes(&usda_zip_url(n), 64 * 1024 * 1024)?),
        _ => None,
    };
    Ok(Fetched { newest, zip })
}

/// The second half: check the layout, build and compare. Returns the report and, when
/// there is a newer table to keep, its text.
pub fn prepare(conn: &Connection, current: &str, fetched: &Fetched) -> Result<(UsdaReport, Option<String>), InvError> {
    let base = |status: &str, message: String| UsdaReport {
        status: status.to_string(),
        current: current.to_string(),
        newest: fetched.newest.clone(),
        message,
        added: 0,
        removed: 0,
        changed: 0,
        items: vec![],
    };
    let Some(newest) = &fetched.newest else {
        return Ok((base("format_changed", "USDA's download page no longer lists Foundation Foods files the way it did. The food data you have stays in use; a software update will follow USDA's new layout.".into()), None));
    };
    let Some(zip) = &fetched.zip else {
        return Ok((base("up_to_date", format!("The USDA food data is up to date (Foundation Foods {current}).")), None));
    };
    let files = match files(zip) {
        Ok(f) => f,
        Err(e) => return Ok((base("format_changed", format!("USDA's Foundation Foods {newest} could not be used: {e}. The food data you have ({current}) stays in use.")), None)),
    };
    let problems = layout_problems(&files);
    if !problems.is_empty() {
        return Ok((
            base(
                "format_changed",
                format!(
                    "USDA changed the layout of Foundation Foods {newest}: {}. The food data you have ({current}) stays in use until a software update reads the new layout.",
                    problems.join("; ")
                ),
            ),
            None,
        ));
    }
    let lines = foundation_lines(&files);
    let had = usda::table().foods.iter().filter(|f| f.source == "Foundation").count();
    if lines.len() * 2 < had {
        return Ok((
            base("format_changed", format!("USDA's Foundation Foods {newest} has {} foods where {current} had {had}: too few to trust. The food data you have stays in use.", lines.len())),
            None,
        ));
    }
    let text = build_table(usda::built_in_text(), newest, &lines);
    let new = usda::parse(&text);
    let (added, removed, changed, items) = compare(conn, usda::table(), &new)?;
    let mut r = base(
        "updated",
        format!(
            "USDA Foundation Foods {newest} is ready ({} foods: {added} new, {removed} removed, {changed} with changed values). It is used from the next time Adjuvandum opens. Values you typed from labels are never changed.",
            lines.len()
        ),
    );
    r.added = added;
    r.removed = removed;
    r.changed = changed;
    r.items = items;
    Ok((r, Some(text)))
}

/// Radio: what a new download adds and removes, by service, frequency and name.
#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RadioChanges {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Sources that came back empty: their old stations were kept.
    pub kept: Vec<String>,
}

pub fn radio_stations(conn: &Connection) -> Result<Vec<(String, String)>, InvError> {
    Ok(conn
        .prepare("SELECT service, printf('%s %g: %s', upper(service), freq_mhz, label) FROM radio_station ORDER BY service, freq_mhz")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

pub fn radio_diff(before: &[(String, String)], after: &[(String, String)]) -> RadioChanges {
    let b: HashSet<&str> = before.iter().map(|x| x.1.as_str()).collect();
    let a: HashSet<&str> = after.iter().map(|x| x.1.as_str()).collect();
    let mut added: Vec<String> = a.difference(&b).map(|s| s.to_string()).collect();
    let mut removed: Vec<String> = b.difference(&a).map(|s| s.to_string()).collect();
    added.sort();
    removed.sort();
    RadioChanges { added, removed, kept: vec![] }
}

#[cfg(test)]
mod tests;
