//! Batch H: the dependency chain and its cascades, triggers, and Cynefin on reviews.

use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{create_entry, LotInput, ProductInput};

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

const TODAY: &str = "2026-11-23";
const FRIDGE: &str = "h5000000-0000-4000-8000-000000000001";
const CHARGING: &str = "h5000000-0000-4000-8000-000000000009";

fn product(c: &Connection, name: &str, qty: f64) -> String {
    let p = ProductInput {
        name: name.into(),
        category_id: "ca000000-0000-4000-8000-000000000003".into(),
        subcategory_id: Some(crate::templates::subcategory_id(3, "Power")),
        ..Default::default()
    };
    let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    create_entry(c, &p, (qty > 0.0).then_some(&lot), &[]).unwrap()
}

fn power() -> Need {
    Need { kind: "power".into(), reference: None }
}

#[test]
fn the_starter_list_shows_a_grid_failure_travelling_two_rounds() {
    let (_d, c) = db();
    let s = systems(&c).unwrap();
    assert_eq!(s.len(), 12);
    let phones = s.iter().find(|x| x.input.name == "Cell phones").unwrap();
    assert_eq!(phones.needs_text, ["Cell service", "Phone charging"]);
    let g = cascade(&c, &power()).unwrap();
    assert_eq!(g.input, "Grid power");
    assert_eq!(g.depth, 2);
    let round = |name: &str| g.fails.iter().find(|f| f.system == name).map(|f| f.round);
    assert_eq!(round("Refrigerator and freezer"), Some(1));
    assert_eq!(round("Garage door opener"), Some(1));
    assert_eq!(round("Cell phones"), Some(2), "phones fail because charging did");
    assert_eq!(round("Running water (city)"), None, "city water doesn't need home power");
    assert!(g.fails.iter().find(|f| f.system == "Cell phones").unwrap().because.contains("Phone charging"));
    // Inputs in use: power, water, fuel, internet, cell (the kinds the starters name).
    let kinds: Vec<String> = inputs(&c).unwrap().into_iter().map(|n| n.kind).collect();
    assert_eq!(kinds, ["power", "water", "fuel", "internet", "cell"]);
    assert_eq!(cascades(&c).unwrap()[0].input, "Grid power", "widest first");
}

#[test]
fn a_backup_on_hand_keeps_a_system_running_and_breaks_the_chain() {
    let (_d, c) = db();
    let bank = product(&c, "Power bank", 2.0);
    let empty = product(&c, "Generator", 0.0);
    let s = systems(&c).unwrap();
    let charging = s.iter().find(|x| x.id == CHARGING).unwrap();
    let mut input = charging.input.clone();
    input.backups = vec![Backup { covers: "power".into(), product_id: Some(bank.clone()), note: None }];
    save_system(&c, Some(CHARGING), &input).unwrap();
    let fridge = s.iter().find(|x| x.id == FRIDGE).unwrap();
    let mut input = fridge.input.clone();
    input.backups = vec![Backup { covers: "power".into(), product_id: Some(empty), note: None }];
    save_system(&c, Some(FRIDGE), &input).unwrap();

    let g = cascade(&c, &power()).unwrap();
    assert_eq!(g.depth, 1, "charging holds, so the phones never fail");
    assert!(!g.fails.iter().any(|f| f.system == "Phone charging" || f.system == "Cell phones"));
    assert_eq!(g.covered.iter().map(|k| (k.system.as_str(), k.by.as_str())).collect::<Vec<_>>(), [("Phone charging", "Power bank")]);
    // A generator with none on hand is no backup.
    assert!(g.fails.iter().any(|f| f.system == "Refrigerator and freezer"));
    let view = systems(&c).unwrap();
    let f = view.iter().find(|x| x.id == FRIDGE).unwrap();
    assert!(!f.backups_text[0].usable);
    assert!(f.backups_text[0].text.contains("none on hand"));
    // A note alone is the household's word.
    let mut input = f.input.clone();
    input.backups = vec![Backup { covers: "power".into(), product_id: None, note: Some("Neighbor's generator, by agreement".into()) }];
    save_system(&c, Some(FRIDGE), &input).unwrap();
    assert!(!cascade(&c, &power()).unwrap().fails.iter().any(|f| f.system == "Refrigerator and freezer"));
}

#[test]
fn a_person_can_be_what_a_system_needs() {
    let (_d, c) = db();
    let p = PersonInput { name: "Kaia".into(), birth_date: Some("1992-05-01".into()), sex: Some("female".into()), ..Default::default() };
    let kate = household::save(&c, None, &p, TODAY).unwrap();
    let id = save_system(
        &c,
        None,
        &SystemInput { name: "Insulin schedule".into(), needs: vec![Need { kind: "person".into(), reference: Some(kate.clone()) }], vital: true, ..Default::default() },
    )
    .unwrap();
    let g = cascade(&c, &Need { kind: "person".into(), reference: Some(kate.clone()) }).unwrap();
    assert_eq!(g.input, "Kaia");
    assert_eq!(g.fails[0].system, "Insulin schedule");
    assert!(g.fails[0].vital);
    assert!(inputs(&c).unwrap().iter().any(|n| n.reference.as_deref() == Some(kate.as_str())));
    // Validation.
    assert!(save_system(&c, None, &SystemInput { name: " ".into(), ..Default::default() }).is_err());
    assert!(save_system(&c, None, &SystemInput { name: "X".into(), needs: vec![Need { kind: "person".into(), reference: None }], ..Default::default() }).is_err());
    assert!(save_system(&c, Some(&id), &SystemInput { name: "Loop".into(), needs: vec![Need { kind: "system".into(), reference: Some(id.clone()) }], ..Default::default() }).is_err());
    assert!(save_system(&c, None, &SystemInput { name: "X".into(), needs: vec![Need { kind: "magic".into(), reference: None }], ..Default::default() }).is_err());
    delete_system(&c, &id).unwrap();
    assert_eq!(systems(&c).unwrap().len(), 12);
}

#[test]
fn triggers_start_blank_and_count_once_set() {
    let (_d, c) = db();
    let t = triggers(&c).unwrap();
    assert_eq!(t.len(), 5);
    assert!(t.iter().all(|t| !t.set && t.input.watch.is_some()));
    let plan = crate::emergency::plans(&c, TODAY).unwrap().into_iter().find(|p| p.input.event == "tornado").unwrap();
    let wind = &t[1];
    let mut input = wind.input.clone();
    input.line = Some("A tornado warning for our county".into());
    input.action = Some("Everyone to the basement".into());
    input.plan_id = Some(plan.id.clone());
    save_trigger(&c, Some(&wind.id), &input).unwrap();
    let t = triggers(&c).unwrap();
    assert!(t[1].set);
    assert_eq!(t[1].plan.as_deref(), Some(plan.input.title.as_str()));
    assert_eq!(triggers_for_plan(&c, &plan.id).unwrap().len(), 1);
    assert!(save_trigger(&c, None, &TriggerInput { hazard: "".into(), ..Default::default() }).is_err());
    assert!(save_trigger(&c, None, &TriggerInput { hazard: "Ice".into(), plan_id: Some("nope".into()), ..Default::default() }).is_err());
    delete_trigger(&c, &t[0].id).unwrap();
    assert_eq!(triggers(&c).unwrap().len(), 4);
}

#[test]
fn reviews_can_name_their_kind_of_situation() {
    let (_d, c) = db();
    assert_eq!(domain(&Some(" complex ".into())).unwrap().as_deref(), Some("complex"));
    assert_eq!(domain(&Some("".into())).unwrap(), None);
    assert!(domain(&Some("simple".into())).is_err());
    let d = crate::emergency::drills(&c, TODAY).unwrap();
    let fire = d.iter().find(|d| d.input.name == "Home fire drill").unwrap();
    for (m, k) in [(5.0, "chaotic"), (3.5, "chaotic")] {
        crate::emergency::log_drill(
            &c,
            &crate::emergency::DrillLogInput { drill_id: fire.id.clone(), minutes: Some(m), cynefin: Some(k.into()), ..Default::default() },
            TODAY,
        )
        .unwrap();
    }
    let d = crate::emergency::drills(&c, TODAY).unwrap();
    assert_eq!(d.iter().find(|x| x.id == fire.id).unwrap().logs[0].cynefin.as_deref(), Some("chaotic"));
    assert!(crate::emergency::log_drill(
        &c,
        &crate::emergency::DrillLogInput { drill_id: fire.id.clone(), cynefin: Some("odd".into()), ..Default::default() },
        TODAY
    )
    .is_err());
    let rev = crate::testrun::ReviewInput { kind: "drill".into(), on_date: TODAY.into(), what_happened: "Smoke alarm test".into(), cynefin: Some("clear".into()), ..Default::default() };
    crate::testrun::save_review(&c, &rev).unwrap();
    assert_eq!(crate::testrun::reviews(&c, None).unwrap()[0].cynefin.as_deref(), Some("clear"));

    // The Kinds of situation report counts them; the Practice loop shows the fire drill getting faster.
    let r = crate::reports::build::build(&c, "domains", TODAY).unwrap();
    let t = r.sections[0].table.as_ref().unwrap();
    assert_eq!(t.rows.iter().find(|x| x[0] == "Chaotic").unwrap()[1], "2");
    assert_eq!(t.rows.iter().find(|x| x[0] == "Clear").unwrap()[1], "1");
    let p = crate::reports::build::build(&c, "practice", TODAY).unwrap();
    let row = &p.sections[0].table.as_ref().unwrap().rows[0];
    assert_eq!(row[0], "Home fire drill");
    assert_eq!((row[2].as_str(), row[3].as_str()), ("5", "4"));
    assert!(row[5].contains("faster"), "{row:?}");
}

#[test]
fn diversity_is_shannons_index_against_five_kinds() {
    use crate::reports::build4::shannon;
    assert_eq!(shannon(&[0, 0, 0, 0, 0]).1, 0.0);
    assert_eq!(shannon(&[4, 0, 0, 0, 0]).1, 0.0, "one kind, however many, is no diversity");
    assert_eq!(shannon(&[1, 1, 1, 1, 1]).1, 100.0);
    let (h, s) = shannon(&[1, 1, 0, 0, 0]);
    assert!((h - 2f64.ln()).abs() < 1e-9);
    assert_eq!(s, 43.0);
}

#[test]
fn cascades_and_tipping_points_report_what_needs_action() {
    let (_d, c) = db();
    let r = crate::reports::build::build(&c, "cascades", TODAY).unwrap();
    assert!(r.exceptions.iter().any(|e| e == "If Grid power fails, Refrigerator and freezer goes down with no backup; it is vital."));
    assert!(r.exceptions.iter().any(|e| e == "A chain: Grid power → Refrigerator and freezer → Cell phones."));
    let t = crate::reports::build::build(&c, "tipping", TODAY).unwrap();
    assert!(t.exceptions.iter().any(|e| e.starts_with("Triggers without a line or an action: Flooding")));
    let s = crate::reports::build::build(&c, "resilience", TODAY).unwrap();
    assert!(s.sections[0].title.starts_with("Specified resilience: "));
    assert!(s.sections[1].title.starts_with("General resilience: "));
}
