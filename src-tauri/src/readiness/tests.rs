//! Hand-checked readiness figures (Phase 2 "done when": dashboard numbers
//! match hand calculations on a test household). Each test shows its arithmetic.

use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{create_entry, LotInput, ProductInput};
use serde_json::json;

fn member(name: &str, kcal: f64) -> Member {
    Member { id: name.into(), name: name.into(), age_years: Some(35), needs: HashMap::from([("calories".into(), kcal)]), allergies: vec![], ..Default::default() }
}

fn food(name: &str, servings: f64, kcal: f64) -> FoodItem {
    FoodItem { product_id: name.into(), name: name.into(), servings: Some(servings), per_serving: HashMap::from([("calories".into(), kcal)]), ..Default::default() }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn days_are_food_over_need() {
    // Rice 30 × 200 = 6,000 kcal; beans 20 × 150 = 3,000 kcal; 9,000 kcal.
    // Two adults need 2,000 + 2,500 = 4,500 kcal a day: 9,000 ÷ 4,500 = 2 days.
    let (rice, beans) = (food("Rice", 30.0, 200.0), food("Beans", 20.0, 150.0));
    let m = [member("A", 2000.0), member("B", 2500.0)];
    close(days_for("calories", &[&rice, &beans], &m, 0.0).unwrap(), 2.0);
    // Reduced rations (2/3): 2 ÷ (2/3) = 3 days.
    let f = food_figures(&[&rice, &beans], &m, 0.0);
    close(f.calories_and_macros.reduced_days.unwrap(), 3.0);
    assert_eq!(f.calories_and_macros.limiting.as_deref(), Some("Calories"));
}

#[test]
fn an_allergy_limits_that_member_to_food_they_can_eat() {
    // A (2,000/day) is allergic to peanuts; B (2,000/day) is not.
    // Peanut butter 4,000 kcal; rice 2,000 kcal; 6,000 kcal in all.
    // The plain formula says 6,000 ÷ 4,000 = 1.5 days, but A can eat only the
    // rice: 2,000 ÷ 2,000 = 1 day. The figure is 1 day.
    let mut pb = food("Peanut butter", 20.0, 200.0);
    pb.allergens = tokens("Peanuts, soy");
    let rice = food("Rice", 10.0, 200.0);
    let mut a = member("A", 2000.0);
    a.allergies = tokens("peanut");
    let b = member("B", 2000.0);
    assert!(!edible(&a, &pb) && edible(&b, &pb) && edible(&a, &rice));
    close(days_for("calories", &[&pb, &rice], &[a.clone(), b.clone()], 0.0).unwrap(), 1.0);
    // Without the allergy it is the plain 1.5 days.
    close(days_for("calories", &[&pb, &rice], &[member("A", 2000.0), b], 0.0).unwrap(), 1.5);
}

#[test]
fn food_needing_heat_counts_only_while_cooking_fuel_lasts() {
    // Need 1,000 kcal/day. No-heat food 2,000 kcal; food needing heat 5,000 kcal.
    // Cooking fuel lasts 2 days: eat cooked food for 2 days, then 2 more days
    // of no-heat food = 4 days (not the 7 the calories alone would give).
    let cold = food("Crackers", 10.0, 200.0);
    let mut hot = food("Dry beans", 25.0, 200.0);
    hot.needs_heat = true;
    let m = [member("A", 1000.0)];
    close(days_for("calories", &[&cold, &hot], &m, 2.0).unwrap(), 4.0);
    // With fuel for 10 days the heat isn't the limit: 7,000 ÷ 1,000 = 7.
    close(days_for("calories", &[&cold, &hot], &m, 10.0).unwrap(), 7.0);
}

/// Review finding 3: at reduced rations food lasts longer, but cooking fuel does not
/// ("no less" fuel for a smaller meal, author 2026-12-04).
#[test]
fn reduced_rations_stretch_food_but_not_cooking_fuel() {
    // Need 1,000 kcal/day. 30 days of food that needs heat, fuel for 10 days, nothing no-heat.
    let mut hot = food("Dry beans", 150.0, 200.0);
    hot.needs_heat = true;
    let m = [member("A", 1000.0)];
    close(days_for("calories", &[&hot], &m, 10.0).unwrap(), 10.0);
    // At 2/3 rations: still 10 days (fuel runs out on day 10), not 15.
    close(days_at("calories", &[&hot], &m, 10.0, REDUCED_RATION).unwrap(), 10.0);
    // When food, not fuel, is the limit, 2/3 rations make it last 1.5 times as long.
    close(days_at("calories", &[&hot], &m, 100.0, REDUCED_RATION).unwrap(), 45.0);
    // Mixed: 2,000 kcal no-heat + fuel for 2 days. Normal: 2 + 2 = 4 days.
    // Reduced (667 kcal/day): 2 days cooked, then 2,000 ÷ 667 = 3 more = 5 days.
    let cold = food("Crackers", 10.0, 200.0);
    close(days_at("calories", &[&cold, &hot], &m, 2.0, REDUCED_RATION).unwrap(), 5.0);
}

#[test]
fn water_subtracts_what_the_food_needs_to_prepare() {
    // 20 gal stored. 10 servings × 16 fl oz = 160 fl oz = 1.25 gal to prepare.
    // Two people × 1 gal/day: (20 − 1.25) ÷ 2 = 9.375 days.
    let mut soup = food("Dry soup", 10.0, 100.0);
    soup.water_gal_per_serving = 16.0 / 128.0;
    let w = water(20.0, 30.0, 100.0, &[&soup], 2);
    close(w.prep_gal, 1.25);
    close(w.days.unwrap(), 9.375);
    // Filters shown separately: 100 gal ÷ 2 = 50 days.
    close(w.filter_days.unwrap(), 50.0);
}

#[test]
fn folate_is_scored_as_dietary_folate_equivalents() {
    // 100 mcg natural + 100 mcg folic acid × 1.7 = 270 mcg DFE per serving; 2 servings = 540.
    let mut f = food("Cereal", 2.0, 100.0);
    f.per_serving.insert("folate_food_ug".into(), 100.0);
    f.per_serving.insert("folic_acid_ug".into(), 100.0);
    close(f.total("folate_ug").unwrap(), 540.0);
}

#[test]
fn micros_headline_uses_only_nutrients_with_enough_data() {
    // Vitamin C: known for both foods. Iodine: known for neither (USDA rarely measures it).
    // Need 90 mg C/day; 10 servings × 45 mg + 10 × 45 mg = 900 mg → 10 days.
    let mut a = food("Peaches", 10.0, 50.0);
    let mut b = food("Tomatoes", 10.0, 50.0);
    for f in [&mut a, &mut b] {
        f.per_serving.insert("vitamin_c_mg".into(), 45.0);
    }
    let mut m = member("A", 2000.0);
    m.needs.insert("vitamin_c_mg".into(), 90.0);
    m.needs.insert("iodine_ug".into(), 150.0);
    let f = food_figures(&[&a, &b], &[m], 0.0);
    assert_eq!(f.micros.limiting.as_deref(), Some("Vitamin C"));
    close(f.micros.days.unwrap(), 10.0);
    assert!(f.too_little_data.contains(&"Iodine".to_string()));
}

#[test]
fn limits_compare_the_stores_rate_with_the_household_limit() {
    // 10,000 kcal of food holding 12,000 mg sodium. Two adults need 2,000 kcal/day
    // each (4,000): eating through it uses 40% a day → 4,800 mg/day.
    // Limit: 2 × 2,300 = 4,600 mg. Over.
    let mut f = food("Soup", 50.0, 200.0);
    f.per_serving.insert("sodium_mg".into(), 240.0);
    let w = limit_warnings(&[&f], &[member("A", 2000.0), member("B", 2000.0)]);
    let na = w.iter().find(|x| x.key == "sodium_mg").unwrap();
    close(na.per_day, 4800.0);
    close(na.limit.unwrap(), 4600.0);
    assert!(na.over);
}

#[test]
fn rungs_and_status_cues() {
    assert_eq!(rung_for(2.9), None);
    assert_eq!(rung_for(3.0), Some("72 hours"));
    assert_eq!(rung_for(400.0), Some("1 year"));
    assert_eq!(status_for(None, 14), "unmeasured");
    assert_eq!(status_for(Some(2.0), 14), "out");
    assert_eq!(status_for(Some(10.0), 14), "low");
    assert_eq!(status_for(Some(14.0), 14), "ok");
}

#[test]
fn the_lifeline_map_names_real_subcategories() {
    let file: serde_json::Value = serde_json::from_str(include_str!("../../../data/reference/category-templates.json")).unwrap();
    let specs = lifeline_specs();
    assert_eq!(specs.len(), 7, "FEMA has seven lifelines");
    for s in &specs {
        for r in &s.rules {
            let cat = file["categories"].as_array().unwrap().iter().find(|c| c["code"] == r.category).expect("category");
            for sub in r.sub.iter().flatten() {
                assert!(cat["subcategories"].as_array().unwrap().iter().any(|x| x == sub.as_str()), "{}: {sub}", s.id);
            }
        }
    }
}

// ------------------------------------------------- a test household, end to end

fn cat(code: i64) -> String {
    format!("ca000000-0000-4000-8000-00000000000{code}")
}

fn entry(c: &Connection, name: &str, code: i64, sub: &str, attrs: serde_json::Value, critical: bool, burn: Option<f64>, lots: &[(f64, Option<&str>, &str, Option<&str>)]) {
    let p = ProductInput {
        name: name.into(),
        category_id: cat(code),
        subcategory_id: Some(crate::templates::subcategory_id(code, sub)),
        attributes: Some(attrs),
        critical,
        burn_rate_estimate: burn,
        ..Default::default()
    };
    let first = lots[0];
    let lot = |l: (f64, Option<&str>, &str, Option<&str>)| LotInput {
        quantity: l.0,
        acquired_on: "2026-11-01".into(),
        expires_on: l.1.map(String::from),
        date_type: Some(l.2.into()),
        held_for: l.3.map(String::from),
        ..Default::default()
    };
    let id = create_entry(c, &p, Some(&lot(first)), &[]).unwrap();
    for l in &lots[1..] {
        inventory::add_lots(c, &id, &lot(*l), &[]).unwrap();
    }
}

#[test]
fn a_test_household_matches_hand_calculations() {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let today = "2026-11-17";
    let adult = |name: &str, sex: &str, ft: f64, inch: f64, lb: f64| PersonInput {
        name: name.into(),
        birth_date: Some("1990-03-01".into()),
        sex: Some(sex.into()),
        height_feet: Some(ft),
        height_inches: Some(inch),
        weight_lb: Some(lb),
        activity_level: Some("low_active".into()),
        ..Default::default()
    };
    let a = household::save(&c, None, &adult("Adult one", "male", 5.0, 10.0, 180.0), today).unwrap();
    let b = household::save(&c, None, &adult("Adult two", "female", 5.0, 5.0, 140.0), today).unwrap();
    let kcal = |id: &str| household::needs(&c, id, today).unwrap().energy.kcal.unwrap();
    let need = kcal(&a) + kcal(&b);

    // Canned beans: 3.5 servings per can, 110 kcal per serving (label).
    //   12 cans counted; 4 more are a giving reserve; 2 more passed use-by. Neither counts.
    entry(
        &c,
        "Canned beans",
        1,
        "Canned",
        json!({ "servings_per_container": 3.5, "calories": 110, "storage_type": "Shelf-stable" }),
        false,
        None,
        &[(12.0, Some("2028-01-01"), "best_by", None), (4.0, None, "none", Some("giving_reserve")), (2.0, Some("2026-11-01"), "use_by", None)],
    );
    // Rice: 50 servings per bag, 160 kcal; best-by passed 10 days ago but a 30-day grace keeps it.
    entry(
        &c,
        "Rice",
        1,
        "Dry goods",
        json!({ "servings_per_container": 50, "calories": 160, "grace_days": 30 }),
        false,
        None,
        &[(2.0, Some("2026-11-07"), "best_by", None)],
    );
    // Frozen peas: count only with power. 10 bags × 4 servings × 70 kcal = 2,800 kcal.
    entry(&c, "Frozen peas", 1, "Canned", json!({ "servings_per_container": 4, "calories": 70, "storage_type": "Frozen" }), false, None, &[(10.0, None, "none", None)]);
    // Water: 6 jugs × 5 gal filled.
    entry(&c, "Water jugs", 1, "Water", json!({ "capacity_gal": 5, "filled_gal": 5 }), false, None, &[(6.0, None, "none", None)]);
    // A critical prescription used at 7 a week, 21 on hand: 21 ÷ 1 per day = 21 days.
    entry(&c, "Prescription", 2, "Prescription medications", json!({}), true, Some(7.0), &[(21.0, None, "none", None)]);

    let r = compute(&c, today).unwrap();
    assert_eq!(r.members, 2);

    // Shelf-stable calories: beans 12 × 3.5 × 110 = 4,620; rice 2 × 50 × 160 = 16,000. 20,620 kcal.
    let shelf_kcal = 12.0 * 3.5 * 110.0 + 2.0 * 50.0 * 160.0;
    let cal = |f: &FoodFigures| f.nutrients.iter().find(|n| n.key == "calories").unwrap().days.unwrap();
    close(cal(&r.shelf_stable), shelf_kcal / need);
    // With power, the frozen peas add 10 × 4 × 70 = 2,800 kcal.
    close(cal(&r.with_power), (shelf_kcal + 2800.0) / need);
    // Reduced rations: 1.5 times as long.
    let a_row = r.shelf_stable.nutrients.iter().find(|n| n.key == "calories").unwrap();
    close(a_row.reduced_days.unwrap(), shelf_kcal / need * 1.5);

    // Water: 6 × 5 = 30 gal ÷ (2 people × 1 gal) = 15 days.
    close(r.water.stored_gal, 30.0);
    close(r.water.days.unwrap(), 15.0);

    // Health and Medical: the prescription, 21 days. Lifeline status against the 2-week target: OK.
    let health = r.lifelines.iter().find(|l| l.id == "health").unwrap();
    close(health.days.unwrap(), 21.0);
    assert_eq!(health.status, "ok");
    assert_eq!(health.rung.as_deref(), Some("2 weeks"));

    // Food, Water, Shelter: the smaller of food (calories and macros, shelf-stable) and water.
    let fws = r.lifelines.iter().find(|l| l.id == "food_water_shelter").unwrap();
    let food_days = r.shelf_stable.calories_and_macros.days.unwrap();
    close(fws.days.unwrap(), food_days.min(15.0));

    // Unmeasured lifelines stay unmeasured rather than counting as zero.
    assert_eq!(r.lifelines.iter().find(|l| l.id == "communications").unwrap().status, "unmeasured");

    // Stock target for 2 weeks: water 2 × 1 × 14 = 28 gal, plus the 10% giving reserve (2.8 gal);
    // 30 on hand leaves a gap of 28 + 2.8 − 30 = 0.8 gal.
    let w = r.targets.iter().find(|t| t.name == "Water").unwrap();
    close(w.need, 28.0);
    close(w.reserve, 2.8);
    close(w.gap, 0.8);
}
