//! Batch C: medicines for people or shared, days of supply, the household's
//! red/yellow rules, and the cited dosing guide.

use super::*;
use crate::crypto::DbKey;
use crate::inventory::{self, LotInput, ProductInput};

const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";
const FOOD: &str = "ca000000-0000-4000-8000-000000000001";
const TODAY: &str = "2026-11-24";

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn sub(c: &Connection, name: &str) -> String {
    c.query_row("SELECT id FROM subcategory WHERE name = ?1", [name], |r| r.get(0)).unwrap()
}

/// A medicine with `packages` on hand of `per` units each.
fn med_product(c: &Connection, name: &str, subcat: &str, ingredient: &str, per: f64, packages: f64) -> String {
    let p = ProductInput {
        name: name.into(),
        category_id: MEDICINE.into(),
        subcategory_id: Some(sub(c, subcat)),
        attributes: Some(serde_json::json!({ "units_per_package": per, "active_ingredient": ingredient })),
        ..Default::default()
    };
    let l = LotInput { quantity: packages, acquired_on: "2026-11-01".into(), ..Default::default() };
    inventory::create_entry(c, &p, Some(&l), &[]).unwrap()
}

fn person(c: &Connection, name: &str, birth: &str, kg: Option<f64>) -> String {
    let id = crate::db::new_id();
    c.execute(
        "INSERT INTO person (id, name, birth_date, weight_kg, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, '2026-11-01', '2026-11-01')",
        params![id, name, birth, kg],
    )
    .unwrap();
    id
}

fn plan(product: &str, person: Option<&str>, dose: f64, times: &[&str]) -> MedInput {
    MedInput {
        product_id: product.into(),
        person_id: person.map(String::from),
        dose: Some(dose),
        dose_unit: Some("tablet".into()),
        times: times.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

#[test]
fn days_of_supply_follow_the_household_rules() {
    let (_d, c) = fresh();
    let ann = person(&c, "Ann", "1985-03-02", Some(60.0));
    let tom = person(&c, "Tom", "1983-07-09", Some(80.0));
    // 1 bottle of 10 tablets, Ann takes 1 twice a day: 5 days, a prescription: critical.
    let rx = med_product(&c, "Lisinopril", "Prescription medications", "lisinopril", 10.0, 1.0);
    save_med(&c, None, &plan(&rx, Some(&ann), 1.0, &["morning", "evening"])).unwrap();
    // A supplement with 5 days left is only ever a caution.
    let vit = med_product(&c, "Vitamin D3", "Supplements", "cholecalciferol", 5.0, 1.0);
    save_med(&c, None, &plan(&vit, Some(&tom), 1.0, &["morning"])).unwrap();
    // Shared cabinet, as needed: no days, fine.
    let ibu = med_product(&c, "Ibuprofen", "Over-the-counter medications", "ibuprofen", 100.0, 1.0);
    save_med(&c, None, &MedInput { as_needed: true, ..plan(&ibu, None, 2.0, &[]) }).unwrap();
    let all = meds(&c, TODAY).unwrap();
    let by = |p: &str| all.iter().find(|m| m.product_id == p).unwrap();
    assert_eq!((by(&rx).status.as_str(), by(&rx).days_left), ("critical", Some(5.0)));
    assert_eq!(by(&rx).kind, "prescription");
    assert_eq!((by(&vit).status.as_str(), by(&vit).days_left), ("caution", Some(5.0)));
    assert_eq!((by(&ibu).status.as_str(), by(&ibu).person.as_str()), ("ok", "Shared"));
    assert_eq!(all.last().unwrap().person, "Shared", "the cabinet comes last");
    // Two people on the same bottle share it: 3 bottles of 10 = 30, 2 x 2 a day = 4 a day: 7.5 days: caution.
    inventory::add_lots(&c, &rx, &LotInput { quantity: 2.0, acquired_on: TODAY.into(), ..Default::default() }, &[]).unwrap();
    save_med(&c, None, &plan(&rx, Some(&tom), 1.0, &["morning", "bedtime"])).unwrap();
    let all = meds(&c, TODAY).unwrap();
    let r = all.iter().find(|m| m.product_id == rx).unwrap();
    assert_eq!((r.status.as_str(), r.days_left), ("caution", Some(7.5)));
    // A refill date within a week is a caution even with plenty on hand.
    let id = all.iter().find(|m| m.product_id == ibu).unwrap().id.clone();
    save_med(&c, Some(&id), &MedInput { as_needed: true, next_refill: Some("2026-11-27".into()), ..plan(&ibu, None, 2.0, &[]) }).unwrap();
    let m = meds(&c, TODAY).unwrap().into_iter().find(|m| m.id == id).unwrap();
    assert_eq!(m.status, "caution");
    assert!(m.status_note.contains("Refill due 2026-11-27"));
    // Stopped is fine.
    save_med(&c, Some(&id), &MedInput { stop_on: Some("2026-11-01".into()), start_on: Some("2026-10-01".into()), ..plan(&ibu, None, 2.0, &[]) }).unwrap();
    let m = meds(&c, TODAY).unwrap().into_iter().find(|m| m.id == id).unwrap();
    assert_eq!((m.active, m.status.as_str()), (false, "ok"));
}

#[test]
fn bad_input_is_refused() {
    let (_d, c) = fresh();
    let rice = inventory::create_entry(&c, &ProductInput { name: "Rice".into(), category_id: FOOD.into(), ..Default::default() }, None, &[]).unwrap();
    assert!(save_med(&c, None, &plan(&rice, None, 1.0, &["morning"])).is_err(), "food is not a medicine");
    let ibu = med_product(&c, "Ibuprofen", "Over-the-counter medications", "ibuprofen", 100.0, 1.0);
    assert!(save_med(&c, None, &plan(&ibu, None, 0.0, &["morning"])).is_err());
    assert!(save_med(&c, None, &plan(&ibu, None, 1.0, &["midnight"])).is_err());
    assert!(save_med(&c, None, &MedInput { start_on: Some("2026-12-01".into()), stop_on: Some("2026-11-01".into()), ..plan(&ibu, None, 1.0, &[]) }).is_err());
}

#[test]
fn the_dosing_guide_uses_weight_then_age_and_never_guesses() {
    let (_d, c) = fresh();
    let r = dosing_reference();
    assert!(r.guides.len() >= 10);
    assert!(r.never.iter().any(|(t, _)| t.contains("12 weeks")));
    assert!(r.guides.iter().all(|g| !g.sources.is_empty()), "every guide is cited");
    let acet = med_product(&c, "Children's Tylenol", "Over-the-counter medications", "acetaminophen", 120.0, 1.0);
    let ibu = med_product(&c, "Infants' Motrin", "Over-the-counter medications", "ibuprofen", 30.0, 1.0);
    let zyr = med_product(&c, "Zyrtec", "Over-the-counter medications", "cetirizine", 30.0, 1.0);
    // Felix, 2 years 11 months, 30 lb (13.6 kg).
    let felix = person(&c, "Felix", "2023-12-20", Some(13.6));
    let m = save_med(&c, None, &MedInput { as_needed: true, ..plan(&acet, Some(&felix), 5.0, &[]) }).unwrap();
    let g = dosing_for(&c, &m, TODAY).unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].for_person.as_deref(), Some("5 mL (160 mg)"));
    assert!(g[0].chosen_by.as_deref().unwrap().starts_with("By weight: 30 lb"));
    // A 5-month-old at 16 lb: ibuprofen's table starts at 6 months, so no dose, at any weight.
    let baby = person(&c, "Baby", "2026-06-10", Some(7.3));
    let m = save_med(&c, None, &MedInput { as_needed: true, ..plan(&ibu, Some(&baby), 1.25, &[]) }).unwrap();
    let g = dosing_for(&c, &m, TODAY).unwrap();
    assert!(g[0].for_person.as_deref().unwrap().contains("Not under 6 months"));
    // No weight recorded: by age, and it says to weigh the child.
    let kid = person(&c, "Kid", "2021-01-15", None);
    let m = save_med(&c, None, &MedInput { as_needed: true, ..plan(&acet, Some(&kid), 7.5, &[]) }).unwrap();
    let g = dosing_for(&c, &m, TODAY).unwrap();
    assert_eq!(g[0].for_person.as_deref(), Some("7.5 mL (240 mg)"), "5 years 10 months: the 4-to-5-year line");
    assert!(g[0].chosen_by.as_deref().unwrap().contains("no weight"));
    // Cetirizine under 2: the label gives none, and neither does the app.
    let m = save_med(&c, None, &MedInput { as_needed: true, ..plan(&zyr, Some(&baby), 1.0, &[]) }).unwrap();
    let g = dosing_for(&c, &m, TODAY).unwrap();
    assert!(g[0].for_person.as_deref().unwrap().contains("does not estimate"), "{g:?}");
}

#[test]
fn medicines_reach_the_opening_window_and_the_report() {
    let (_d, c) = fresh();
    let ann = person(&c, "Ann", "1985-03-02", Some(60.0));
    let rx = med_product(&c, "Lisinopril", "Prescription medications", "lisinopril", 10.0, 1.0);
    save_med(&c, None, &MedInput { prescriber: Some("Dr. Lee".into()), ..plan(&rx, Some(&ann), 1.0, &["morning", "evening"]) }).unwrap();
    let vit = med_product(&c, "Vitamin D3", "Supplements", "cholecalciferol", 3.0, 1.0);
    save_med(&c, None, &plan(&vit, Some(&ann), 1.0, &["morning"])).unwrap();
    let a = crate::attention::attention(&c, TODAY).unwrap();
    assert!(a.critical.iter().any(|x| x.kind == "medicine" && x.title == "Lisinopril for Ann" && x.screen == "medicines"));
    assert!(a.caution.iter().any(|x| x.kind == "medicine" && x.title == "Vitamin D3 for Ann"), "a supplement is only ever a caution");
    assert!(!a.critical.iter().any(|x| x.title.starts_with("Vitamin D3")));
    let r = crate::reports::build::build(&c, "medical", TODAY).unwrap();
    let titles: Vec<_> = r.sections.iter().map(|s| s.title.as_str()).collect();
    assert!(titles.contains(&"Ann: medicines and supplements") && titles.contains(&"The dosing schedule"), "{titles:?}");
    assert!(r.exceptions.iter().any(|e| e.contains("Lisinopril for Ann")));
}

#[test]
fn a_dose_in_mg_counts_against_the_strength() {
    // A 100 mg dose of a 200 mg tablet is half a tablet.
    assert_eq!(units_per_dose(100.0, Some("mg"), Some("200 mg")), Some(0.5));
    assert_eq!(units_per_dose(2.0, Some("tablets"), Some("200 mg")), Some(2.0));
    assert_eq!(units_per_dose(1.0, None, None), Some(1.0));
    // A liquid: 160 mg of 160 mg per 5 mL is 5 mL; a dose in mL is itself.
    assert_eq!(units_per_dose(160.0, Some("mg"), Some("160 mg/5 mL")), Some(5.0));
    assert_eq!(units_per_dose(80.0, Some("mg"), Some("160 mg per 5 mL")), Some(2.5));
    assert_eq!(units_per_dose(7.5, Some("mL"), None), Some(7.5));
    assert_eq!(units_per_dose(1.0, Some("tsp"), None), Some(5.0));
    // mcg against mg, and IU.
    assert_eq!(units_per_dose(500.0, Some("mcg"), Some("1 mg")), Some(0.5));
    assert_eq!(units_per_dose(2000.0, Some("IU"), Some("1,000 IU")), Some(2.0));
    // Cannot be matched: mg with no strength, or mg against IU.
    assert_eq!(units_per_dose(100.0, Some("mg"), None), None);
    assert_eq!(units_per_dose(100.0, Some("mg"), Some("1000 IU")), None);
}

/// Walk-through, 2026-12-08: a guess of "0.5 bottles a week" read as 0.5 tablets once 60 tablets a
/// bottle was set, giving 1,680 days of a twice-daily pill. The guess now keeps its meaning when the
/// count inside changes, and a dose schedule sets the rate everywhere (product, lifelines, tests).
#[test]
fn a_dose_schedule_sets_the_use_rate_and_a_guess_keeps_its_meaning() {
    let (_d, c) = fresh();
    let ruth = person(&c, "Ruth", "1951-11-30", Some(59.0));
    let p = ProductInput {
        name: "Metformin 500 mg".into(),
        category_id: MEDICINE.into(),
        subcategory_id: Some(sub(&c, "Prescription medications")),
        burn_rate_estimate: Some(0.5),
        critical: true,
        ..Default::default()
    };
    let l = LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), ..Default::default() };
    let id = inventory::create_entry(&c, &p, Some(&l), &[]).unwrap();
    // 0.5 bottles a week: 2 bottles last 28 days.
    assert!((inventory::flow(&c, &id, TODAY).unwrap().days_of_coverage.unwrap() - 28.0).abs() < 1e-9);
    // 60 tablets a bottle set, the guess left as it was: still 28 days, now 30 tablets a week.
    let p2 = ProductInput { attributes: Some(serde_json::json!({ "units_per_package": 60, "unit_name": "tablet" })), ..p.clone() };
    inventory::views::update_product(&c, &id, &p2).unwrap();
    let f = inventory::flow(&c, &id, TODAY).unwrap();
    assert_eq!(f.burn_rate_estimate, Some(30.0));
    assert!((f.days_of_coverage.unwrap() - 28.0).abs() < 1e-9);
    // One tablet morning and evening: 14 a week, 120 tablets = 60 days, whatever was guessed.
    save_med(&c, None, &MedInput { person_id: Some(ruth), ..plan(&id, None, 1.0, &["morning", "evening"]) }).unwrap();
    let f = inventory::flow(&c, &id, TODAY).unwrap();
    assert_eq!(f.burn_rate_scheduled, Some(14.0));
    assert!((f.days_of_coverage.unwrap() - 60.0).abs() < 1e-9, "{:?}", f.days_of_coverage);
}
