use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{create_entry, move_lot, LotInput, ProductInput};

const TODAY: &str = "2026-11-20";

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn person(c: &Connection, name: &str, lb: Option<f64>) -> String {
    household::save(c, None, &PersonInput { name: name.into(), birth_date: Some("1990-03-01".into()), sex: Some("male".into()), weight_lb: lb, ..Default::default() }, TODAY).unwrap()
}

fn item(c: &Connection, name: &str, qty: f64) -> (String, String) {
    let p = ProductInput { name: name.into(), category_id: "ca000000-0000-4000-8000-000000000001".into(), ..Default::default() };
    let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    let pid = create_entry(c, &p, Some(&lot), &[]).unwrap();
    let lid: String = c.query_row("SELECT id FROM lot WHERE product_id = ?1", [&pid], |r| r.get(0)).unwrap();
    (pid, lid)
}

#[test]
fn liquids_weigh_by_their_density_and_water_is_the_default() {
    // A gallon of water: 3785.41 mL × 1 g/mL = 8.35 lb.
    let gal = crate::units::LITERS_PER_US_GALLON * 1000.0;
    let w = unit_weight_g(None, Some(gal), None, None).unwrap();
    assert!((w / GRAMS_PER_POUND - 8.345).abs() < 0.01, "{}", w / GRAMS_PER_POUND);
    // Gasoline from EPA Table MM-1: about 6.2 lb a gallon; diesel about 7.0.
    let gas = unit_weight_g(None, Some(gal), Some("gasoline"), None).unwrap() / GRAMS_PER_POUND;
    assert!((gas - 6.20).abs() < 0.02, "{gas}");
    let diesel = unit_weight_g(None, Some(gal), Some("diesel"), None).unwrap() / GRAMS_PER_POUND;
    assert!((diesel - 7.04).abs() < 0.02, "{diesel}");
    // The item's own figure wins (honey about 1.4 g/mL), and a weight wins over a volume.
    assert!((unit_weight_g(None, Some(1000.0), Some("water"), Some(1.42)).unwrap() - 1420.0).abs() < 1e-9);
    assert_eq!(unit_weight_g(Some(500.0), Some(1000.0), None, None), Some(500.0));
    assert_eq!(unit_weight_g(None, None, None, None), None);
}

#[test]
fn kits_hold_moved_stock_and_a_weighed_bag_wins() {
    let (_d, c) = db();
    let jacob = person(&c, "Jacob", Some(170.0));
    let (water, water_lot) = item(&c, "Water bottle", 24.0);
    set_weight(&c, &water, &WeightInput { volume_ml: Some(500.0), ..Default::default() }).unwrap();
    let (bar, bar_lot) = item(&c, "Ration bar", 6.0);
    let _ = bar;
    let id = save_kit(&c, None, &KitInput { kind: "go_bag".into(), owner_id: Some(jacob.clone()), carrier_id: Some(jacob.clone()), ..Default::default() }).unwrap();
    let k = &kits(&c).unwrap()[0];
    assert_eq!(k.name, "Personal go-bag: Jacob");
    assert_eq!(k.days, Some(3));
    assert!(k.purpose.as_deref().unwrap().contains("on foot"));

    // Packing is a Move: 6 of 24 bottles into the bag; counts stay honest.
    move_lot(&c, &water_lot, Some(&k.location_id), Some(6.0)).unwrap();
    move_lot(&c, &bar_lot, Some(&k.location_id), Some(2.0)).unwrap();
    let k = &kits(&c).unwrap()[0];
    assert_eq!(k.items.len(), 2);
    assert!((k.computed_g - 3000.0).abs() < 1e-6, "6 × 500 g of water");
    assert_eq!(k.unweighed_items, 1, "the ration bar has no weight yet");
    // A weighed bag wins over the calculated sum.
    weigh_kit(&c, &id, Some(5000.0), TODAY).unwrap();
    let k = &kits(&c).unwrap()[0];
    assert_eq!((k.weight_g, k.weighed_on.as_deref()), (5000.0, Some(TODAY)));
    // It can't be removed while it holds anything.
    assert!(delete_kit(&c, &id).is_err());

    // Everything packed appears on the list to organize.
    let m = marked(&c).unwrap();
    assert_eq!(m.iter().filter(|x| x.how == "packed").count(), 2);
    let p = product_bugout(&c, &water).unwrap();
    assert_eq!(p.packed, vec![("Personal go-bag: Jacob".to_string(), 6.0)]);
    assert!(save_kit(&c, None, &KitInput { kind: "rocket".into(), ..Default::default() }).is_err());
}

#[test]
fn grab_items_stay_where_they_are_and_join_the_list() {
    let (_d, c) = db();
    let kate = person(&c, "Kaia", Some(140.0));
    let (meds, _) = item(&c, "Daily medicine", 1.0);
    set_grab(&c, &meds, &GrabInput { grab: true, tier: Some("first".into()), grabber_id: Some(kate) }).unwrap();
    let m = marked(&c).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!((m[0].how.as_str(), m[0].tier.as_deref(), m[0].grabber.as_deref()), ("grab", Some("first"), Some("Kaia")));
    assert!(set_grab(&c, &meds, &GrabInput { grab: true, tier: Some("whenever".into()), grabber_id: None }).is_err());
    // Unmarking clears the tier and grabber.
    set_grab(&c, &meds, &GrabInput { grab: false, tier: Some("first".into()), grabber_id: None }).unwrap();
    assert!(marked(&c).unwrap().is_empty());
    assert_eq!(product_bugout(&c, &meds).unwrap().grab, GrabInput::default());
}

#[test]
fn carry_capacity_from_body_weight_ability_and_stated_limits() {
    let (_d, c) = db();
    let jacob = person(&c, "Jacob", Some(170.0));
    let felix = person(&c, "Felix", Some(30.0));
    let nobody = person(&c, "No weight", None);
    let _ = nobody;
    // Normal: 15% of 170 lb = 25.5 lb.
    let cap = capacity(&c, TODAY).unwrap();
    let j = cap.carriers.iter().find(|x| x.name == "Jacob").unwrap();
    assert!((j.limit_g.unwrap() / GRAMS_PER_POUND - 25.5).abs() < 1e-6);
    assert_eq!(cap.missing_weight, ["No weight"]);
    // Strong: 30% = 51 lb (the user's own figure). Felix: can't carry.
    set_carry(&c, &jacob, &CarryInput { ability: Some("strong".into()), ..Default::default() }).unwrap();
    set_carry(&c, &felix, &CarryInput { ability: Some("none".into()), ..Default::default() }).unwrap();
    // An exact percent overrides the level.
    let cap = capacity(&c, TODAY).unwrap();
    let j = cap.carriers.iter().find(|x| x.name == "Jacob").unwrap();
    assert!((j.limit_g.unwrap() / GRAMS_PER_POUND - 51.0).abs() < 1e-6);
    assert_eq!(cap.carriers.iter().find(|x| x.name == "Felix").unwrap().limit_g, Some(0.0));
    assert!(set_carry(&c, &jacob, &CarryInput { ability: Some("heroic".into()), ..Default::default() }).is_err());

    // Felix's bag goes on Jacob: its weight counts against Jacob, and too much is flagged.
    let bag = save_kit(&c, None, &KitInput { kind: "child".into(), owner_id: Some(felix.clone()), carrier_id: Some(jacob.clone()), ..Default::default() }).unwrap();
    weigh_kit(&c, &bag, Some(60.0 * GRAMS_PER_POUND), TODAY).unwrap();
    let cap = capacity(&c, TODAY).unwrap();
    let j = cap.carriers.iter().find(|x| x.name == "Jacob").unwrap();
    assert_eq!(j.carries, ["Infant and child kit: Felix"]);
    assert!(j.over, "60 lb is over Jacob's 51 lb");

    // A cooperating relation counts only with consent, by their stated limit.
    let ruth = crate::people::save(&c, None, &crate::people::ContactInput { name: "Ruth".into(), circle_id: "c0000000-0000-4000-8000-000000000003".into(), consent: false, ..Default::default() }).unwrap();
    assert!(set_carry(&c, &ruth, &CarryInput { limit_g: Some(35.0 * GRAMS_PER_POUND), ..Default::default() }).is_err());
    c.execute("UPDATE person SET consent = 1 WHERE id = ?1", [&ruth]).unwrap();
    set_carry(&c, &ruth, &CarryInput { limit_g: Some(35.0 * GRAMS_PER_POUND), ..Default::default() }).unwrap();
    let cap = capacity(&c, TODAY).unwrap();
    let r = cap.carriers.iter().find(|x| x.name == "Ruth").unwrap();
    assert!(!r.household);
    assert!((cap.total_limit_g / GRAMS_PER_POUND - (51.0 + 35.0)).abs() < 1e-6, "Jacob 51 + Felix 0 + Ruth 35");
}

#[test]
fn food_weighs_itself_from_its_label() {
    let (_d, c) = db();
    let p = ProductInput {
        name: "Beans".into(),
        category_id: "ca000000-0000-4000-8000-000000000001".into(),
        attributes: Some(serde_json::json!({ "serving_size_g": 130, "servings_per_container": 3.5 })),
        ..Default::default()
    };
    let id = create_entry(&c, &p, None, &[]).unwrap();
    let b = product_bugout(&c, &id).unwrap();
    assert!(b.from_label);
    assert!((b.unit_weight_g.unwrap() - 455.0).abs() < 1e-9, "130 g × 3.5 servings");
    // A typed weight wins over the label.
    set_weight(&c, &id, &WeightInput { weight_g: Some(500.0), ..Default::default() }).unwrap();
    let b = product_bugout(&c, &id).unwrap();
    assert!(!b.from_label);
    assert_eq!(b.unit_weight_g, Some(500.0));
}

/// What each place is for (author, 2026-12-14): hunkering down, bugging out, or both; a kit and a vehicle start as
/// bugging out, a place inside another starts as that one is, and a place can't be for nothing.
#[test]
fn a_location_says_what_it_is_for() {
    use crate::inventory::{create_location, set_location_use, views::locations};
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let home = create_location(&c, None, "Home", "place").unwrap();
    let garage = create_location(&c, Some(&home), "Garage", "room").unwrap();
    let car = create_location(&c, None, "Car", "vehicle").unwrap();
    let bag = super::save_kit(&c, None, &super::KitInput { kind: "go_bag".into(), ..Default::default() }).unwrap();
    let bag_loc: String = c.query_row("SELECT location_id FROM kit WHERE id = ?1", [&bag], |r| r.get(0)).unwrap();
    let of = |id: &str| locations(&c).unwrap().into_iter().find(|l| l.id == id).map(|l| (l.for_hunker, l.for_bugout)).unwrap();
    assert_eq!(of(&home), (true, false));
    assert_eq!(of(&garage), (true, false), "inside Home, it starts as Home is");
    assert_eq!(of(&car), (false, true));
    assert_eq!(of(&bag_loc), (false, true));
    set_location_use(&c, &garage, true, true).unwrap();
    assert_eq!(of(&garage), (true, true), "a garage can serve both");
    assert!(set_location_use(&c, &garage, false, false).is_err());
    assert_eq!(of(&garage), (true, true));
}
