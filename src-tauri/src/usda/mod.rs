//! USDA reference foods: filling nutrition blanks (spec: Category 1,
//! "USDA reference data").
//!
//! data/reference/usda-foods.tsv (built by tools/usda-convert from USDA
//! FoodData Central, public domain) is compiled into the app and searched in
//! memory, fully offline. A food product may name one reference food
//! (attributes.reference_fdc_id) and its serving size in grams
//! (attributes.serving_size_g). Then:
//!
//!   per-serving value = the label's value, if entered
//!                     = otherwise reference value per 100 g × serving grams ÷ 100
//!                     = otherwise unknown
//!
//! Label values always win; the reference only fills blanks, and every filled
//! value is marked as an estimate.

use serde::Serialize;
use std::sync::OnceLock;

const TSV: &str = include_str!("../../../data/reference/usda-foods.tsv");

/// Micronutrients with DRIs that the USDA table has no column for.
const LABEL_ONLY: &[&str] = &["chromium_ug", "chloride_mg"];

pub struct RefFood {
    pub fdc_id: u64,
    pub source: String,
    pub description: String,
    pub category: String,
    /// Per 100 g, in the same order as `Table::keys`. None = not measured.
    pub values: Vec<Option<f64>>,
    pub portions: Vec<(String, f64)>,
    search_text: String,
}

pub struct Table {
    pub keys: Vec<String>,
    pub foods: Vec<RefFood>,
}

/// The Foundation Foods release built into this version of the app.
pub const BUILT_IN_RELEASE: &str = "2026-04-30";

/// A newer table the household downloaded (Settings › Newer public data), chosen once at
/// startup by use_downloaded, before the table is first read. None = the built-in one.
static DOWNLOADED: OnceLock<(String, String)> = OnceLock::new();

/// Where a downloaded table is kept: the app's folder, reference\ (public data only).
pub fn downloaded_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("reference").join("usda-foods.tsv")
}

/// The release date written in a table's header ("# release: 2026-10-29"), if any.
pub fn release_of(tsv: &str) -> Option<String> {
    tsv.lines().take_while(|l| l.starts_with('#')).find_map(|l| l.strip_prefix("# release: ").map(|s| s.trim().to_string()))
}

/// At startup: use a downloaded table only if it is newer than the built-in one and has
/// exactly the same columns (a later app version may track more nutrients; then its own
/// table wins until the household checks again). Returns the release in use.
pub fn use_downloaded(dir: &std::path::Path) -> String {
    if let Ok(text) = std::fs::read_to_string(downloaded_path(dir)) {
        if let Some(rel) = release_of(&text) {
            let same_columns = header_of(&text) == header_of(TSV);
            if rel.as_str() > BUILT_IN_RELEASE && same_columns && DOWNLOADED.set((rel.clone(), text)).is_ok() {
                return rel;
            }
        }
    }
    BUILT_IN_RELEASE.to_string()
}

/// A table's column line (the first line that is not a comment).
pub fn header_of(tsv: &str) -> Option<&str> {
    tsv.lines().find(|l| !l.starts_with('#') && !l.is_empty())
}

/// The Foundation Foods release the app is using now.
pub fn release() -> String {
    DOWNLOADED.get().map(|(r, _)| r.clone()).unwrap_or_else(|| BUILT_IN_RELEASE.to_string())
}

/// The built-in table's text (the updater keeps its SR Legacy rows, which never change).
pub fn built_in_text() -> &'static str {
    TSV
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(DOWNLOADED.get().map(|(_, t)| t.as_str()).unwrap_or(TSV)))
}

/// Read a table in the usda-foods.tsv layout.
pub fn parse(tsv: &str) -> Table {
    {
        let mut lines = tsv.lines().filter(|l| !l.starts_with('#') && !l.is_empty());
        let header: Vec<&str> = lines.next().expect("header").split('\t').collect();
        // fdc_id, source, description, category, <nutrients...>, portions
        let keys: Vec<String> = header[4..header.len() - 1].iter().map(|s| s.to_string()).collect();
        let foods = lines
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() != header.len() {
                    return None;
                }
                let portions = f[f.len() - 1]
                    .split('|')
                    .filter_map(|p| {
                        let (label, g) = p.rsplit_once('=')?;
                        Some((label.to_string(), g.parse().ok()?))
                    })
                    .collect();
                Some(RefFood {
                    fdc_id: f[0].parse().ok()?,
                    source: f[1].to_string(),
                    description: f[2].to_string(),
                    category: f[3].to_string(),
                    values: f[4..f.len() - 1].iter().map(|v| v.parse().ok()).collect(),
                    portions,
                    search_text: f[2].to_lowercase(),
                })
            })
            .collect();
        Table { keys, foods }
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub fdc_id: u64,
    pub description: String,
    pub category: String,
    pub source: String,
}

/// Every word of the query must appear; descriptions that start with the
/// first word, and shorter (more general) descriptions, rank first.
pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let words: Vec<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(String::from).collect();
    if words.is_empty() {
        return vec![];
    }
    let mut found: Vec<(u32, usize, &RefFood)> = table()
        .foods
        .iter()
        .filter(|f| words.iter().all(|w| f.search_text.contains(w.as_str())))
        .map(|f| {
            let starts = !f.search_text.starts_with(words[0].as_str()) as u32;
            (starts, f.description.len(), f)
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    found
        .into_iter()
        .take(limit)
        .map(|(_, _, f)| Hit { fdc_id: f.fdc_id, description: f.description.clone(), category: f.category.clone(), source: f.source.clone() })
        .collect()
}

pub fn food(fdc_id: u64) -> Option<&'static RefFood> {
    table().foods.iter().find(|f| f.fdc_id == fdc_id)
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Portion {
    pub label: String,
    pub grams: f64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FoodView {
    pub fdc_id: u64,
    pub description: String,
    pub category: String,
    pub source: String,
    pub portions: Vec<Portion>,
}

pub fn food_view(fdc_id: u64) -> Option<FoodView> {
    let f = food(fdc_id)?;
    Some(FoodView {
        fdc_id: f.fdc_id,
        description: f.description.clone(),
        category: f.category.clone(),
        source: f.source.clone(),
        portions: f.portions.iter().map(|(l, g)| Portion { label: l.clone(), grams: *g }).collect(),
    })
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Value {
    pub key: String,
    pub amount: Option<f64>,
    /// "label" (entered from the package), "usda" (estimate), or "unknown"
    pub from: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Nutrition {
    /// Per serving, for every nutrient the reference table knows.
    pub per_serving: Vec<Value>,
    pub reference: Option<String>,
    pub serving_size_g: Option<f64>,
    /// Why estimates could not be made, if they could not.
    pub note: Option<String>,
}

fn num(v: Option<&serde_json::Value>) -> Option<f64> {
    match v? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Per-serving nutrition for a product's attributes: label first, then the
/// USDA reference scaled to the serving, then unknown.
pub fn nutrition(attributes: &serde_json::Value) -> Nutrition {
    let t = table();
    let reference = num(attributes.get("reference_fdc_id")).and_then(|id| food(id as u64));
    let grams = num(attributes.get("serving_size_g")).filter(|g| *g > 0.0);
    let note = match (reference, grams) {
        (Some(_), None) => Some("Enter the serving size in grams (printed on the label) to estimate blanks from the USDA reference.".into()),
        (None, _) => Some("Choose a USDA reference food to estimate any values the label doesn't give.".into()),
        _ => None,
    };
    let mut per_serving: Vec<Value> = t
        .keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            if let Some(v) = num(attributes.get(k)) {
                return Value { key: k.clone(), amount: Some(v), from: "label".into() };
            }
            match (reference.and_then(|r| r.values[i]), grams) {
                (Some(per100), Some(g)) => Value { key: k.clone(), amount: Some(per100 * g / 100.0), from: "usda".into() },
                _ => Value { key: k.clone(), amount: None, from: "unknown".into() },
            }
        })
        .collect();
    // Nutrients with DRIs that neither USDA set measures: label values only.
    for k in LABEL_ONLY {
        let amount = num(attributes.get(*k));
        per_serving.push(Value { key: k.to_string(), amount, from: if amount.is_some() { "label" } else { "unknown" }.into() });
    }
    Nutrition { per_serving, reference: reference.map(|r| r.description.clone()), serving_size_g: grams, note }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_table_is_embedded_and_keys_match_the_templates() {
        let t = table();
        assert!(t.foods.len() > 8000, "{} foods", t.foods.len());
        let tmpl = include_str!("../../../data/reference/category-templates.json");
        for k in &t.keys {
            assert!(tmpl.contains(&format!("\"key\": \"{k}\"")), "{k} is not a template field");
        }
    }

    #[test]
    fn energy_roughly_agrees_with_protein_carbs_and_fat() {
        // A transcription check across thousands of foods: 4-4-9 should land
        // near the stated calories for most of them.
        let t = table();
        let ix = |k: &str| t.keys.iter().position(|x| x == k).unwrap();
        let (mut checked, mut close) = (0, 0);
        for f in &t.foods {
            let (Some(kcal), Some(p), Some(c), Some(fat)) = (f.values[ix("calories")], f.values[ix("protein_g")], f.values[ix("carbs_g")], f.values[ix("total_fat_g")]) else {
                continue;
            };
            if kcal < 50.0 {
                continue;
            }
            checked += 1;
            if ((4.0 * p + 4.0 * c + 9.0 * fat) - kcal).abs() / kcal < 0.15 {
                close += 1;
            }
        }
        assert!(checked > 5000);
        assert!(close as f64 / checked as f64 > 0.9, "{close} of {checked}");
    }

    /// Cross-check of the three lists: every vitamin and mineral with a DRI
    /// has a form field, and every such field is either estimated from USDA
    /// or declared label-only. Nothing silently missing from either side.
    #[test]
    fn every_dri_nutrient_has_a_field_and_a_source() {
        let tmpl = include_str!("../../../data/reference/category-templates.json");
        let t = table();
        for col in &crate::profile::dri::table().columns {
            let key = match col.as_str() {
                "group" | "vitamin_a_iu" | "vitamin_d_iu" => continue, // label units, same nutrient
                "folate_ug" => "folate_food_ug",                           // stored as natural + folic acid
                k => k,
            };
            assert!(tmpl.contains(&format!("\"key\": \"{key}\"")), "{key} has a DRI but no form field");
            assert!(t.keys.iter().any(|k| k == key) || LABEL_ONLY.contains(&key), "{key} is neither a USDA column nor label-only");
        }
    }

    /// Newer Foundation foods report fiber under a different USDA code (2033)
    /// than SR Legacy (1079); both must land in fiber_g. Sugars are carried too.
    #[test]
    fn fiber_and_sugars_come_through_from_both_usda_sets() {
        let t = table();
        let ix = |k: &str| t.keys.iter().position(|x| x == k).unwrap();
        let foundation = food(2644285).expect("Foundation: black beans, canned, drained and rinsed");
        assert_eq!(foundation.source, "Foundation");
        assert!(foundation.values[ix("fiber_g")].is_some_and(|v| v > 5.0), "Foundation fiber dropped");
        let sr = food(175238).expect("SR Legacy: black beans, canned, low sodium");
        assert_eq!(sr.values[ix("fiber_g")], Some(6.9));
        assert!(sr.values[ix("total_sugars_g")].is_some());
    }

    #[test]
    fn search_finds_general_matches_first() {
        let hits = search("black beans canned", 10);
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|h| h.description.to_lowercase().contains("bean")));
        assert!(search("", 5).is_empty());
    }

    #[test]
    fn label_wins_reference_fills_blanks_scaled_to_the_serving() {
        let id = search("black beans canned", 1)[0].fdc_id;
        let f = food(id).unwrap();
        let t = table();
        let ix = |k: &str| t.keys.iter().position(|x| x == k).unwrap();
        let protein100 = f.values[ix("protein_g")].unwrap();

        let attrs = json!({ "reference_fdc_id": id, "serving_size_g": 130, "sodium_mg": 460 });
        let n = nutrition(&attrs);
        let get = |k: &str| n.per_serving.iter().find(|v| v.key == k).unwrap().clone();
        assert_eq!(get("sodium_mg"), Value { key: "sodium_mg".into(), amount: Some(460.0), from: "label".into() });
        let p = get("protein_g");
        assert_eq!(p.from, "usda");
        assert!((p.amount.unwrap() - protein100 * 1.3).abs() < 1e-9);
        assert!(n.note.is_none());

        // No serving size: no estimates, and the app says why.
        let n = nutrition(&json!({ "reference_fdc_id": id }));
        assert!(n.per_serving.iter().all(|v| v.from == "unknown"));
        assert!(n.note.unwrap().contains("grams"));
    }
}
