//! Phase 6 "done when": a test household's run reproduces hand-checked
//! failure days; the SWOT and actions appear; approved actions become goals.
//! Each test shows its arithmetic. A stock S drawn at R a day from day D
//! fails on day D + ⌊S ÷ R⌋ (when S ÷ R isn't whole, the last day is short).

use super::engine::*;
use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{create_entry, LotInput, ProductInput};
use serde_json::json;
use super::assumptions::{self as asm, CaseFigures};

// The engine's arithmetic tests use fixed figures, so the hand-checked days
// below stay valid whatever the household sets. The sourced defaults have
// their own tests further down.
const FIXED: CaseFigures = CaseFigures {
    reduced_rations: false,
    water_gal: 1.0,
    cold_hold_hours: 24.0,
    item_rate: 1.0,
    filters_count: false,
    phones_after_grid_days: 1,
    water_lost_earlier_days: 0,
    heater_hours: 12.0,
    days_per_cord: 30.0,
    solar_wh_per_watt: 3.0,
};
const BEST: Case = Case { name: "best", f: CaseFigures { reduced_rations: true, cold_hold_hours: 48.0, filters_count: true, ..FIXED } };
const LIKELY: Case = Case { name: "likely", f: FIXED };
const WORST: Case = Case { name: "worst", f: CaseFigures { water_gal: 1.25, cold_hold_hours: 0.0, item_rate: 1.25, ..FIXED } };

fn grid_down() -> Scenario {
    scenarios().into_iter().find(|s| s.id == "grid_down").unwrap()
}

fn household_of_four() -> Inputs {
    Inputs {
        members: 4,
        food_shelf_days: Some(5.5),
        food_power_days: Some(7.5),
        food_shelf_days_reduced: None,
        food_power_days_reduced: None,
        food_limiting: Some("Calories".into()),
        water_gal: 30.0,
        filter_gal: 20.0,
        cooking_meals: Some(9.0),
        battery_wh: 1000.0,
        device_load_wh_day: 400.0,
        powered_devices: vec!["CPAP".into()],
        items: vec![ItemStock {
            product_id: "rx".into(),
            name: "Prescription".into(),
            unit: "tablets".into(),
            lifelines: vec!["health".into()],
            on_hand: 21.0,
            per_day: 1.0,
            code: 2,
            sub: Some("Prescription medications".into()),
        }],
        ..Default::default()
    }
}

fn day(r: &CaseResult, key: &str) -> Option<i64> {
    r.failures.iter().find(|f| f.key == key).map(|f| f.day)
}

#[test]
fn grid_down_fails_on_hand_checked_days() {
    // Catastrophic grid-down, likely length 60 days, in the cold season.
    // The grid goes on day 1; municipal water on day 3.
    let s = grid_down();
    let inp = household_of_four();
    let r = run(&inp, &s, 60, true, LIKELY);

    // Heat: nothing works without the grid, so day 1.
    assert_eq!(day(&r, "heat"), Some(1));
    // Phones go the day after the grid; no radio on hand: day 2.
    assert_eq!(day(&r, "phones"), Some(2));
    // Power: 1,000 Wh of battery for a CPAP at 50 W × 8 h = 400 Wh a day.
    //   Day 1 and 2 use 800 Wh; day 3 is short: day 3. The CPAP stops with it.
    assert_eq!(day(&r, "power"), Some(3));
    assert_eq!(day(&r, "device:CPAP"), Some(3));
    // Cooking fuel: 9 meals at 2 a day from day 1: 1 + ⌊9 ÷ 2⌋ = day 5.
    assert_eq!(day(&r, "cooking"), Some(5));
    // Food: the fridge isn't on backup, so the cold chain holds 1 day (likely):
    //   day 1 eats 1 day of the 2 days of refrigerated food (the rest spoils);
    //   then 5.5 days of shelf food cover days 2 to 6, and day 7 is short.
    assert_eq!(day(&r, "food"), Some(7));
    // Meal by meal (author, 2026-12-04): day 7's breakfast takes a third of a day, leaving a sixth,
    // so lunch is the first meal short.
    let food = r.failures.iter().find(|f| f.key == "food").unwrap();
    assert!(food.detail.ends_with("drawn meal by meal, lunch is the first meal short"), "{}", food.detail);
    // Author, 2026-12-05: the meal is also on the visible line, not only in the folded detail.
    assert_eq!(food.meal.as_deref(), Some("lunch"));
    assert!(r.failures.iter().filter(|f| f.key != "food").all(|f| f.meal.is_none()));
    // Water: 4 people × 1 gal = 4 gal a day from day 3; 30 gal: 3 + ⌊30 ÷ 4⌋ = day 10.
    assert_eq!(day(&r, "water"), Some(10));
    // Prescription: 21 at 1 a day: 1 + 21 = day 22.
    assert_eq!(day(&r, "item:rx"), Some(22));
    // In order of failure.
    let order: Vec<&str> = r.failures.iter().map(|f| f.key.as_str()).collect();
    // Same-day failures read alphabetically: Backup power, then the CPAP it ran.
    assert_eq!(order, ["heat", "phones", "power", "device:CPAP", "cooking", "food", "water", "item:rx"]);
    assert_eq!(r.events.first(), Some(&(1, "Grid power is lost".to_string())));
}

#[test]
fn best_and_worst_cases_bracket_the_likely_one() {
    let s = grid_down();
    let inp = household_of_four();
    let best = run(&inp, &s, 60, true, BEST);
    let worst = run(&inp, &s, 60, true, WORST);
    // Best: reduced rations stretch food 1.5 times: 8.25 shelf days and 3
    //   refrigerated, which a full freezer keeps 2 days (days 1 and 2 use 2 of the 3).
    //   Shelf food covers days 3 to 10 (8 days), 0.25 left: day 11.
    assert_eq!(day(&best, "food"), Some(11));
    // Best: filters count: 30 + 20 = 50 gal at 4 a day from day 3: 3 + 12 = day 15.
    assert_eq!(day(&best, "water"), Some(15));
    // Worst: the refrigerator is lost after 4 hours, so no refrigerated food;
    //   5.5 shelf days cover days 1 to 5: day 6.
    assert_eq!(day(&worst, "food"), Some(6));
    // Worst: water need up a quarter: 5 gal a day from day 3: 3 + 6 = day 9.
    assert_eq!(day(&worst, "water"), Some(9));
    // Worst: the prescription used a quarter faster: 1.25 a day, 3 + ... = 1 + ⌊21 ÷ 1.25⌋ = day 17.
    assert_eq!(day(&worst, "item:rx"), Some(17));
}

/// Review finding 3: at reduced rations the run uses Readiness's reduced figures, where cooking
/// fuel is not stretched, instead of 1.5 times the normal days.
#[test]
fn reduced_rations_use_readiness_reduced_figures() {
    let s = grid_down();
    // Fuel limits the shelf food: 5.5 days normal, 6.5 (not 8.25) at reduced rations.
    let inp = Inputs { food_shelf_days_reduced: Some(6.5), food_power_days_reduced: Some(9.5), ..household_of_four() };
    let best = run(&inp, &s, 60, true, BEST);
    // 3 refrigerated, 2 kept (days 1 and 2); shelf covers days 3 to 8 (6 days), 0.5 left: day 9.
    assert_eq!(day(&best, "food"), Some(9));
}

#[test]
fn backup_power_keeps_the_fridge_only_when_it_is_a_listed_device() {
    let s = grid_down();
    let mut inp = household_of_four();
    inp.powered_devices = vec!["Chest freezer".into()];
    inp.fridge_on_backup = true;
    // The freezer runs until backup power fails on day 3 (start of day 3 = 2 days in),
    // then holds 1 more day: refrigerated food on days 1 and 2 (all 2 days of it),
    // shelf food (5.5) covers days 3 to 7: day 8.
    assert_eq!(day(&run(&inp, &s, 60, true, LIKELY), "food"), Some(8));
}

#[test]
fn what_the_scenario_keeps_is_not_drawn_on() {
    // A pandemic keeps the grid and water: no heat, power, water or phone failures.
    let s = scenarios().into_iter().find(|s| s.id == "pandemic").unwrap();
    let r = run(&household_of_four(), &s, 90, true, LIKELY);
    for k in ["heat", "power", "water", "phones", "cooking"] {
        assert_eq!(day(&r, k), None, "{k}");
    }
    // Food with the fridge working all along: 7.5 days: day 8.
    assert_eq!(day(&r, "food"), Some(8));
    // A solar array that covers the load means power never fails.
    let mut inp = household_of_four();
    inp.solar_wh_day = 500.0;
    assert_eq!(day(&run(&inp, &grid_down(), 60, true, LIKELY), "power"), None);
    // Heat isn't needed outside the cold season.
    assert_eq!(day(&run(&household_of_four(), &grid_down(), 60, false, LIKELY), "heat"), None);
}

#[test]
fn every_scenario_has_three_lengths_and_the_ladder() {
    let all = scenarios();
    assert_eq!(all.len(), 15);
    for s in &all {
        assert!(s.durations.short.days <= s.durations.likely.days && s.durations.likely.days <= s.durations.long.days, "{}", s.id);
        assert!(["always", "season", "never"].contains(&s.cold.as_str()), "{}", s.id);
    }
    assert_eq!(all.iter().filter(|s| s.id.starts_with("unrest_")).count(), 4, "the four-rung emergency-powers ladder");
    // The likely economic-panic length has no agency figure.
    assert!(all.iter().find(|s| s.id == "economic_panic").unwrap().durations.likely.estimate);
}

// ------------------------------------------------- a household in the database

fn cat(code: i64) -> String {
    format!("ca000000-0000-4000-8000-00000000000{code}")
}

fn entry(c: &Connection, name: &str, code: i64, sub: &str, attrs: serde_json::Value, critical: bool, burn: Option<f64>, qty: f64) -> String {
    let p = ProductInput {
        name: name.into(),
        category_id: cat(code),
        subcategory_id: Some(crate::templates::subcategory_id(code, sub)),
        attributes: Some(attrs),
        critical,
        burn_rate_estimate: burn,
        ..Default::default()
    };
    let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    create_entry(c, &p, Some(&lot), &[]).unwrap()
}

#[test]
fn a_test_household_run_snapshot_swot_and_goals() {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let today = "2026-11-19";
    let adult = |name: &str, sex: &str, lb: f64| PersonInput {
        name: name.into(),
        birth_date: Some("1990-03-01".into()),
        sex: Some(sex.into()),
        height_feet: Some(5.0),
        height_inches: Some(8.0),
        weight_lb: Some(lb),
        activity_level: Some("low_active".into()),
        ..Default::default()
    };
    household::save(&c, None, &adult("Jacob", "male", 180.0), today).unwrap();
    household::save(&c, None, &adult("Kaia", "female", 140.0), today).unwrap();
    // Rice: 2 bags × 50 servings × 160 kcal = 16,000 kcal.
    entry(&c, "Rice", 1, "Dry goods", json!({ "servings_per_container": 50, "calories": 160 }), false, None, 2.0);
    // Water: 6 jugs × 5 gal = 30 gal.
    entry(&c, "Water jugs", 1, "Water", json!({ "capacity_gal": 5, "filled_gal": 5 }), false, None, 6.0);
    // A critical prescription: 7 a week, 21 on hand.
    let rx = entry(&c, "Prescription", 2, "Prescription medications", json!({}), true, Some(7.0), 21.0);
    // A neighbor likely available in a flood, with a hand-pump well.
    let ruth = crate::people::save(&c, None, &crate::people::ContactInput { name: "Ruth".into(), circle_id: "c0000000-0000-4000-8000-000000000003".into(), consent: true, ..Default::default() }).unwrap();
    crate::people::save_resource(&c, None, &crate::people::ResourceInput { person_id: ruth.clone(), name: "Hand-pump well".into(), serves: vec!["water".into()], notes: None }).unwrap();
    crate::people::set_availability(&c, &ruth, "flood", Some("likely"), None).unwrap();

    // Flood, long (90 days): municipal water is lost on day 1; the grid holds.
    let (id, r) = run_and_save(&c, "flood", "long", today).unwrap();
    let rd = readiness::compute(&c, today).unwrap();
    let food_days = rd.shelf_stable.calories_and_macros.days.unwrap();
    let f = |k: &str| r.failures.iter().find(|x| x.key == k).unwrap();
    // Food: 16,000 kcal ÷ the two energy needs; it fails on the day after the whole days run out.
    assert_eq!(f("food").day, food_days.floor() as i64 + 1);
    // Water: 2 people × 1 gal = 2 gal a day from day 1; 30 gal: 1 + 15 = day 16.
    assert_eq!(f("water").day, 16);
    // Best case adds no filters (none held): the same day; worst needs 2.5 a day: 1 + 12 = day 13.
    assert_eq!((f("water").best, f("water").worst), (Some(16), Some(13)));
    // Prescription: 1 a day: day 22.
    assert_eq!(f(&format!("item:{rx}")).day, 22);
    // Limits in order: fixing one reveals the next.
    assert!(r.limits[0].starts_with(&format!("Food runs out on day {}, at ", f("food").day)), "{}", r.limits[0]);
    assert!(r.timeline.iter().any(|e| e.kind == "failure" && e.text.starts_with("Food runs out at ")));
    assert_eq!(r.limits[1], "after fixing that, water is next on day 16");
    assert_eq!(r.limiting.as_deref(), Some("Food"));
    // The lifeline grid: Food, Water, Shelter first fails with the food.
    let fws = r.lifelines.iter().find(|l| l.id == "food_water_shelter").unwrap();
    assert_eq!(fws.fail_day, Some(f("food").day));

    // SWOT: weaknesses in order; Ruth is an opportunity for water; the flood's threats.
    assert!(r.swot.weaknesses[0].starts_with(&format!("Day {}: Food runs out", f("food").day)));
    assert!(r.swot.opportunities.iter().any(|o| o.contains("Ruth") && o.contains("Hand-pump well")), "{:?}", r.swot.opportunities);
    assert!(r.swot.threats.iter().any(|t| t.contains("Contaminated wells")));
    assert!(f("water").people.iter().any(|p| p.starts_with("Ruth")));
    // 3 to 5 actions, the earliest failure first.
    assert!((1..=5).contains(&r.actions.len()));
    assert_eq!(r.actions[0].key, "food");
    // Water: 2 gal a day × (90 − 16 + 1) days short = 150 gal.
    let water = r.actions.iter().find(|a| a.key == "water").unwrap();
    assert_eq!(water.title, "Store about 150 more gallons of water");
    assert!(r.actions.iter().any(|a| a.key == "ask:water" && a.title == "Talk now with Ruth"));

    // Approved actions become goals, once each; nothing is added on its own.
    assert!(crate::planning::goals(&c, today).unwrap().is_empty());
    let goals = approve(&c, &id, &["water".into()], today).unwrap();
    assert_eq!(goals.len(), 1);
    assert!(approve(&c, &id, &["water".into()], today).unwrap().is_empty(), "approving twice adds nothing");
    let g = &crate::planning::goals(&c, today).unwrap()[0];
    assert_eq!(g.title, "Store about 150 more gallons of water");
    assert_eq!((g.lifeline.as_deref(), g.target_date.as_str()), (Some("food_water_shelter"), "2027-02-17"));
    assert!(g.notes.as_deref().unwrap().starts_with("From Hunker-Down Test: Flood and water-system loss (3 months)"));
    // "Plan this" goals arrive with the anti-vision filled in from the finding.
    assert!(g.anti_vision.as_deref().unwrap().starts_with("If nothing changes: In a flood and water-system loss (3 months), water runs out on day 16 (day 13 at worst"), "{:?}", g.anti_vision);
    assert!(approve(&c, &id, &["nonsense".into()], today).is_err());
    assert_eq!(crate::planning::goals(&c, today).unwrap().len(), 1);

    // Snapshots: the run is saved; a later run shows the earlier one.
    let list = saved(&c).unwrap();
    assert_eq!((list.len(), list[0].approved.clone()), (1, vec!["water".to_string()]));
    entry(&c, "More water", 1, "Water", json!({ "capacity_gal": 5, "filled_gal": 5 }), false, None, 10.0);
    let (_, again) = run_and_save(&c, "flood", "long", today).unwrap();
    assert_eq!(again.previous.as_ref().map(|p| p.id.as_str()), Some(id.as_str()));
    // 80 gal now: water lasts to day 41, and the buffer grew.
    assert_eq!(again.failures.iter().find(|x| x.key == "water").unwrap().day, 41);
    assert_eq!(get(&c, &id).unwrap(), r, "a saved snapshot reads back unchanged");

    // After-action review of the run.
    save_review(&c, &ReviewInput { run_id: Some(id.clone()), kind: "test_run".into(), on_date: today.into(), what_happened: "Water ran short first in the worst case".into(), why: Some("Too few jugs".into()), what_changes: Some("Buy two drums".into()), ..Default::default() }).unwrap();
    assert!(save_review(&c, &ReviewInput { kind: "test_run".into(), on_date: today.into(), ..Default::default() }).is_err(), "say what happened");
    assert_eq!(reviews(&c, Some(&id)).unwrap()[0].what_changes.as_deref(), Some("Buy two drums"));

    // The household can reorder the picker; every scenario must stay listed.
    let mut ids: Vec<String> = scenario_list(&c).unwrap().into_iter().map(|s| s.id).collect();
    assert_eq!(ids[0], "winter_storm", "Omaha order by default");
    ids.swap(0, 3);
    save_order(&c, &ids).unwrap();
    assert_eq!(scenario_list(&c).unwrap()[0].id, "flood");
    assert!(save_order(&c, &ids[1..]).is_err());
    // A run changes no inventory.
    assert_eq!(readiness::compute(&c, today).unwrap().water.stored_gal, 80.0);

    // A later run suggests water again (a different amount now): it shows as underway,
    // and approving it does not make a second goal (user request 2026-11-24).
    let (id3, mut r3) = run_and_save(&c, "flood", "long", today).unwrap();
    mark_underway(&c, &mut r3, today).unwrap();
    let w = r3.actions.iter().find(|a| a.key == "water").unwrap();
    assert_ne!(w.title, "Store about 150 more gallons of water");
    assert!(w.underway.as_deref().unwrap().starts_with("Goal underway: 0% done, entered "), "{:?}", w.underway);
    assert!(approve(&c, &id3, &["water".into()], today).unwrap().is_empty());
    assert_eq!(crate::planning::goals(&c, today).unwrap().iter().filter(|g| g.lifeline.as_deref() == Some("food_water_shelter")).count(), 1);
}

#[test]
fn a_second_run_of_the_same_scenario_shows_the_first() {
    // The user's hand-test: "Extended power outage", 3 days (likely), run twice.
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let today = "2026-11-19";
    let p = PersonInput {
        name: "Jacob".into(),
        birth_date: Some("1990-03-01".into()),
        sex: Some("male".into()),
        height_feet: Some(5.0),
        height_inches: Some(8.0),
        weight_lb: Some(180.0),
        activity_level: Some("low_active".into()),
        ..Default::default()
    };
    household::save(&c, None, &p, today).unwrap();
    entry(&c, "Water jugs", 1, "Water", json!({ "capacity_gal": 5, "filled_gal": 5 }), false, None, 1.0);

    let (first, r1) = run_and_save(&c, "power_outage", "likely", today).unwrap();
    assert!(r1.previous.is_none(), "nothing to compare with yet");
    let (second, r2) = run_and_save(&c, "power_outage", "likely", today).unwrap();
    let prev = r2.previous.as_ref().expect("the second run shows the first");
    assert_eq!((prev.id.as_str(), prev.duration.as_str(), prev.duration_label.as_str()), (first.as_str(), "likely", "3 days"));
    // The saved snapshot keeps the comparison when it is opened again.
    assert_eq!(get(&c, &second).unwrap().previous, r2.previous);

    // A different length still compares with the last run of the scenario, and names its length.
    let (_, r3) = run_and_save(&c, "power_outage", "long", today).unwrap();
    let prev = r3.previous.unwrap();
    assert_eq!((prev.id.as_str(), prev.duration_label.as_str()), (second.as_str(), "3 days"));
    // Another scenario has its own history.
    assert!(run_and_save(&c, "tornado", "likely", today).unwrap().1.previous.is_none());

    // The household's own length (batch G): any whole number of days, 1 to 730.
    let (_, r4) = run_and_save(&c, "power_outage", "45", today).unwrap();
    assert_eq!((r4.duration_days, r4.duration_label.as_str(), r4.duration_estimate), (45, "45 days (your own length)", false));
    let (_, r5) = run_and_save(&c, "power_outage", "10", today).unwrap();
    assert_eq!(r5.previous.unwrap().duration_label, "45 days (your own length)", "a saved own length keeps its name");
    for wrong in ["0", "731", "-3", "forever"] {
        assert!(compute(&c, "power_outage", wrong, today).is_err(), "{wrong} is not a length");
    }
}

#[test]
fn each_case_has_its_own_headline() {
    // One adult, 5 gal of stored water, flood (long, 90 days): every case fails
    // somewhere, and the worst case never lasts longer than the likely one,
    // nor the best case shorter.
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let today = "2026-11-19";
    let p = PersonInput {
        name: "Jacob".into(),
        birth_date: Some("1990-03-01".into()),
        sex: Some("male".into()),
        height_feet: Some(5.0),
        height_inches: Some(8.0),
        weight_lb: Some(180.0),
        activity_level: Some("low_active".into()),
        ..Default::default()
    };
    household::save(&c, None, &p, today).unwrap();
    entry(&c, "Water jug", 1, "Water", json!({ "capacity_gal": 5, "filled_gal": 5 }), false, None, 1.0);
    let r = compute(&c, "flood", "long", today).unwrap();
    let names: Vec<&str> = r.cases.iter().map(|c| c.case.as_str()).collect();
    assert_eq!(names, ["best", "likely", "worst"]);
    let water = |case: &str| r.cases.iter().find(|c| c.case == case).unwrap().clone();
    // Each headline names the first failure of its own case.
    for c in &r.cases {
        assert_eq!(c.headline, format!("{} runs out on day {}", c.first.clone().unwrap(), c.day.unwrap()));
        assert!(!c.how.is_empty());
    }
    let likely = water("likely");
    assert_eq!(likely.day, Some(r.failures[0].day), "the likely headline matches the main failure list");
    assert!(water("worst").day.unwrap() <= likely.day.unwrap());
    assert!(water("best").day.unwrap() >= likely.day.unwrap());
}

#[test]
fn the_sourced_defaults_make_three_distinct_cases() {
    // Catastrophic grid-down, 60 days, cold: the grid goes on day 1, city water on day 3.
    // Four people, 30 gal stored, 20 gal of filters, one cord of firewood, no radio.
    let d = asm::defaults();
    let s = grid_down();
    let inp = Inputs { cords: 1.0, ..household_of_four() };
    let [best, likely, worst] = ["best", "likely", "worst"].map(|n| run(&inp, &s, 60, true, Case::new(n, *d.case(n))));

    // Water. Best (mild): city water day 3; 30 + 20 filterable = 50 gal at 4 a day:
    //   12 whole days (days 3-14), day 15 is short.
    // Likely (harsh): city water a day earlier, day 2; 30 gal at 4 a day: days 2-8, day 9.
    // Worst (heavy, harsh): 5 gal a day from day 2: days 2-7, day 8.
    assert_eq!((day(&best, "water"), day(&likely, "water"), day(&worst, "water")), (Some(15), Some(9), Some(8)));

    // Heat: one cord is 45, 36 or 30 days [4][5]; drawn from day 1, it fails the day after.
    assert_eq!((day(&best, "heat"), day(&likely, "heat"), day(&worst, "heat")), (Some(46), Some(37), Some(31)));

    // Phones: the day after the grid in mild conditions, the same day in harsh ones [7].
    assert_eq!((day(&best, "phones"), day(&likely, "phones"), day(&worst, "phones")), (Some(2), Some(1), Some(1)));

    // Rations: frugal in best and likely (2/3), full in worst [3]. 5.5 days of shelf food
    // become 8.25 at reduced rations, so likely food outlasts worst food.
    assert!(day(&likely, "food").unwrap() > day(&worst, "food").unwrap());

    // Solar: 100 W of panels give 390 Wh a day in mild conditions, 230 in harsh [6];
    // against the CPAP's 400 Wh, only the best case nearly covers it.
    assert_eq!((d.best.solar_wh_per_watt, d.likely.solar_wh_per_watt), (3.9, 2.3));
}

#[test]
fn the_household_can_change_the_figures_and_reset_them() {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    assert_eq!(asm::load(&c).unwrap(), asm::defaults());
    let mut a = asm::defaults();
    a.likely.heater_hours = 10.0;
    asm::save(&c, &a).unwrap();
    assert_eq!(asm::load(&c).unwrap().likely.heater_hours, 10.0);
    // Out-of-range figures are refused, and say which case.
    let mut wrong = a;
    wrong.worst.water_gal = 0.1;
    assert!(asm::save(&c, &wrong).unwrap_err().to_string().contains("Worst case"));
    asm::reset(&c).unwrap();
    assert_eq!(asm::load(&c).unwrap(), asm::defaults());
    // Every [n] used in a description has a source listed.
    let text = asm::describe(&a.worst, true, true, true) + &asm::describe(&a.best, true, true, true);
    for n in 1..=12 {
        if text.contains(&format!("[{n}]")) {
            assert!(asm::sources().iter().any(|s| s.n == n), "source {n} missing");
        }
    }
}

#[test]
fn job_loss_draws_only_on_food_medicine_and_hygiene() {
    // Job loss, 12 weeks (84 days). Utilities keep working: no grid, water or heat failures.
    let s = scenarios().into_iter().find(|s| s.id == "job_loss").unwrap();
    let item = |id: &str, code: i64, sub: &str, on_hand: f64| ItemStock {
        product_id: id.into(),
        name: id.into(),
        unit: "each".into(),
        lifelines: vec!["health".into()],
        on_hand,
        per_day: 1.0,
        code,
        sub: Some(sub.into()),
    };
    let inp = Inputs {
        items: vec![
            item("Prescription", 2, "Prescription medications", 21.0),
            item("Vitamin D", 2, "Supplements", 30.0),
            item("Diapers", 7, "Diapers and wipes", 40.0),
            item("Toilet paper", 8, "Paper goods", 50.0),
            item("Formula", 1, "Baby food and formula", 60.0),
            item("Gasoline", 3, "Fuel", 5.0),
            item("AA batteries", 3, "Power", 10.0),
        ],
        ..household_of_four()
    };
    let r = run(&inp, &s, 84, false, LIKELY);
    // Each drawn item at 1 a day fails the day after its stock: 22, 31, 41, 51, 61.
    for (k, d) in [("Prescription", 22), ("Vitamin D", 31), ("Diapers", 41), ("Toilet paper", 51), ("Formula", 61)] {
        assert_eq!(day(&r, &format!("item:{k}")), Some(d), "{k}");
    }
    // Fuel and batteries are utilities: not drawn on, so neither fails nor holds.
    assert!(r.failures.iter().all(|f| !f.key.contains("Gasoline") && !f.key.contains("AA batteries")));
    assert!(r.holds.iter().all(|h| !h.key.contains("Gasoline") && !h.key.contains("AA batteries")));
    for k in ["water", "heat", "power", "phones", "cooking"] {
        assert_eq!(day(&r, k), None, "{k} keeps working");
    }
    // Every other scenario draws on everything.
    assert!(scenarios().iter().filter(|x| x.id != "job_loss").all(|x| x.draws_on(3, Some("Fuel"))));
}


#[test]
fn no_heat_says_why_and_what_to_do() {
    // Author, 2026-12-08: the Test said only "No heat source that works without the grid".
    let detail = |inp: &Inputs| run(inp, &grid_down(), 60, true, LIKELY).failures.into_iter().find(|f| f.key == "heat").unwrap().detail;
    let plain = detail(&household_of_four());
    assert!(plain.starts_with("No heat source that works without the grid. No heater that burns fuel"), "{plain}");
    let mut inp = household_of_four();
    inp.heat_note = Some("Buddy heater is in Inventory but not counted: open it and pick it from the list.".into());
    let named = detail(&inp);
    assert!(named.ends_with("Buddy heater is in Inventory but not counted: open it and pick it from the list"), "{named}");
}

#[test]
fn a_part_day_of_heat_is_said_in_hours_not_zero_days() {
    // Author's hand-test, 2026-12-09: "it still reads, '0 days of heat that doesn't need the grid.'"
    // A fifth of a day was rounded to 0; now it is hours, and the fuel says what burns it.
    let mut inp = household_of_four();
    inp.heat_days = 0.2;
    inp.heat_parts = vec!["Propane: 2 lb lasts 4.8 hours with Buddy heater 24 h a day".into()];
    let f = run(&inp, &grid_down(), 60, true, LIKELY).failures.into_iter().find(|f| f.key == "heat").unwrap();
    assert!(f.detail.starts_with("4.8 hours of heat that doesn't need the grid. Propane: 2 lb"), "{}", f.detail);
    assert!(!f.detail.contains("0 days"), "{}", f.detail);
    assert_eq!((super::say_days(1.0), super::say_days(2.5), super::say_days(1.0 / 24.0)), ("1 day".into(), "2.5 days".into(), "1 hour".into()));
}

#[test]
fn the_first_day_says_what_happens_to_the_leaving_fuel_and_any_unsafe_burner() {
    // Author, 2026-12-10: "Protect the fuel for leaving" per plan, and an unsafe combination marked wherever it is counted.
    let mut inp = household_of_four();
    inp.leaving_note = Some("5 gal of fuel kept for leaving goes to the generator first (off by default: 2 days, a short hunker-down)".into());
    inp.unsafe_note = Some("The plan relies on combinations marked unsafe: Grill".into());
    let r = run(&inp, &grid_down(), 60, true, LIKELY);
    let first: Vec<&String> = r.events.iter().filter(|(d, _)| *d == 1).map(|(_, t)| t).collect();
    assert!(first.iter().any(|t| t.starts_with("⚠ The plan relies on combinations marked unsafe: Grill")), "{first:?}");
    assert!(first.iter().any(|t| t.starts_with("Fuel kept for leaving: 5 gal")), "{first:?}");
}
