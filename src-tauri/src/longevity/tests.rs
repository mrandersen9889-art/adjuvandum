//! Batch F: the longevity standard, food shelf life from FoodKeeper, materials and
//! power sources, the household's own ratings, and the upgrade spectrum.

use super::*;
use crate::crypto::DbKey;
use crate::inventory::{self, LotInput, ProductInput};

const CAT: [&str; 10] = [
    "",
    "ca000000-0000-4000-8000-000000000001",
    "ca000000-0000-4000-8000-000000000002",
    "ca000000-0000-4000-8000-000000000003",
    "ca000000-0000-4000-8000-000000000004",
    "ca000000-0000-4000-8000-000000000005",
    "ca000000-0000-4000-8000-000000000006",
    "ca000000-0000-4000-8000-000000000007",
    "ca000000-0000-4000-8000-000000000008",
    "ca000000-0000-4000-8000-000000000009",
];

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn item(c: &Connection, name: &str, code: usize, sub: &str, attrs: serde_json::Value, critical: bool) -> String {
    let sub_id: String = c.query_row("SELECT id FROM subcategory WHERE name = ?1", [sub], |r| r.get(0)).unwrap();
    let p = ProductInput { name: name.into(), category_id: CAT[code].into(), subcategory_id: Some(sub_id), attributes: Some(attrs), critical, ..Default::default() };
    inventory::create_entry(c, &p, Some(&LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), ..Default::default() }), &[]).unwrap()
}

fn rating(l: &Longevity, k: &str) -> (Option<u8>, String) {
    let r = l.ratings.iter().find(|r| r.key == k).unwrap();
    (r.value, r.source.clone())
}

#[test]
fn the_standard_weights_sum_to_one_hundred_and_scores_run_0_to_100() {
    let s = standard();
    assert_eq!(s.weights.values().sum::<f64>(), 100.0);
    assert_eq!(s.dimensions.len(), 5);
    assert!(s.dimensions.iter().all(|d| d.levels.len() == 5));
    let all = |v: u8| KEYS.iter().map(|k| Rating { key: k.to_string(), name: String::new(), value: Some(v), source: String::new(), why: None, level: None }).collect::<Vec<_>>();
    assert_eq!(score(&all(1)), Some(0.0));
    assert_eq!(score(&all(5)), Some(100.0));
    assert_eq!(score(&all(3)), Some(50.0));
    // A dimension that doesn't apply is left out, not counted as zero.
    let mut two = all(5);
    two[2].value = None;
    assert_eq!(score(&two), Some(100.0));
    assert!(s.sources.iter().any(|x| x.contains("FoodKeeper")));
}

#[test]
fn food_shelf_life_comes_from_foodkeeper_by_name_and_storage() {
    let (_d, c) = fresh();
    let beans = item(&c, "Canned black beans", 1, "Canned", serde_json::json!({}), true);
    let l = of(&c, &beans).unwrap();
    let (v, src) = rating(&l, "shelf");
    assert_eq!(src, "foodkeeper");
    assert_eq!(v, Some(4), "low-acid canned goods keep 2 to 5 years");
    assert!(l.consumable && rating(&l, "service").0.is_none(), "a can has no service life");
    assert!(l.ratings.iter().find(|r| r.key == "shelf").unwrap().why.as_deref().unwrap().contains("Canned goods, low acid"));
    // Frozen food depends on power.
    let peas = item(&c, "Frozen peas", 1, "Dry goods", serde_json::json!({ "storage_type": "Frozen" }), false);
    assert_eq!(rating(&of(&c, &peas).unwrap(), "dependency"), (Some(1), "storage".to_string()));
    // No match: the subcategory's estimate.
    let mre = item(&c, "Zzyzx ration", 1, "Ready-to-eat meals", serde_json::json!({}), false);
    assert_eq!(rating(&of(&c, &mre).unwrap(), "shelf").1, "estimate");
}

#[test]
fn materials_and_power_sources_move_the_estimates_and_the_household_has_the_last_word() {
    let (_d, c) = fresh();
    let iron = item(&c, "Cast iron skillet", 3, "Cooking", serde_json::json!({}), false);
    let non = item(&c, "Nonstick frying pan", 3, "Cooking", serde_json::json!({}), false);
    let (li, ln) = (of(&c, &iron).unwrap(), of(&c, &non).unwrap());
    assert_eq!(rating(&li, "service"), (Some(5), "material".to_string()));
    assert_eq!(rating(&ln, "repair").0, Some(1));
    assert!(li.score > ln.score);
    // The swap: the same purpose from high tech to low.
    let sw = ln.swap.unwrap();
    assert_eq!(sw.purpose, "Cooking pan");
    assert!(sw.spectrum.last().unwrap().contains("Cast-iron"));
    // A power source sets dependency; "sealed" does not match "led".
    let lamp = item(&c, "Sealed lantern", 3, "Lighting", serde_json::json!({ "power_source": "None (manual)" }), false);
    let l = of(&c, &lamp).unwrap();
    assert_eq!(rating(&l, "dependency"), (Some(5), "power source".to_string()));
    assert_eq!(rating(&l, "service").1, "estimate", "\"sealed\" is not an LED");
    // Clothing: cotton chills when wet.
    let jeans = item(&c, "Jeans", 8, "Adult clothing and footwear", serde_json::json!({ "fiber_content": "Cotton", "warm_when_wet": "No" }), false);
    let j = of(&c, &jeans).unwrap();
    assert_eq!(rating(&j, "service").0, Some(2));
    assert!(j.notes.iter().any(|n| n.contains("Not warm when wet")));
    // The household's own ratings win, and can be taken back.
    let mine: BTreeMap<String, u8> = [("service".to_string(), 4u8)].into();
    save(&c, &non, Some(&mine)).unwrap();
    let ln = of(&c, &non).unwrap();
    assert_eq!(rating(&ln, "service"), (Some(4), "yours".to_string()));
    assert!(ln.edited);
    assert!(save(&c, &non, Some(&[("service".to_string(), 9u8)].into())).is_err());
    save(&c, &non, None).unwrap();
    assert!(!of(&c, &non).unwrap().edited);
    assert!(scores(&c).unwrap().contains_key(&iron));
}

#[test]
fn long_scenarios_flag_critical_gear_that_may_wear_out() {
    let (_d, c) = fresh();
    item(&c, "Nonstick frying pan", 3, "Cooking", serde_json::json!({}), true);
    item(&c, "Cast iron skillet", 3, "Cooking", serde_json::json!({}), true);
    let flags = short_lived_critical(&c, 4 * 365).unwrap();
    assert!(flags.iter().any(|f| f.starts_with("Nonstick frying pan") && f.contains("Cast-iron")), "{flags:?}");
    assert!(!flags.iter().any(|f| f.starts_with("Cast iron")));
    assert!(short_lived_critical(&c, 90).unwrap().is_empty(), "nothing wears out in 3 months");
}


#[test]
fn foodkeeper_matches_what_the_food_is_or_nothing() {
    let m = |n: &str, sub: &str| food_for(n, Some(sub)).map(|f| f.name.clone());
    assert_eq!(m("Beef jerky", "Dry goods").as_deref(), Some("Jerky"), "the last word says what it is");
    assert_eq!(m("Canned tuna", "Canned").as_deref(), Some("Tuna"));
    assert_eq!(m("Dried pinto beans", "Dry goods").as_deref(), Some("Beans"));
    assert_eq!(m("White rice", "Dry goods").as_deref(), Some("Rice"));
    // Better no match than a wrong one: wheat berries are not fresh berries.
    assert_eq!(m("Wheat berries", "Dry goods"), None);
    assert_eq!(m("Canned peaches", "Canned"), None);
}
