//! The opening window's two lists follow the household's rules (batch B).

use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{self, LotInput, ProductInput};
use crate::people::{self, ContactInput};
use crate::rhythm::tasks::TaskInput;

const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";
const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
const TODAY: &str = "2026-11-24";

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn lot(c: &Connection, p: &str, expires: &str) {
    let l = LotInput {
        quantity: 1.0,
        acquired_on: "2026-09-01".into(),
        expires_on: Some(expires.into()),
        date_type: Some("use_by".into()),
        ..Default::default()
    };
    inventory::add_lots(c, p, &l, &[]).unwrap();
}

fn keys(v: &[Alert]) -> Vec<String> {
    v.iter().map(|a| a.key.clone()).collect()
}

#[test]
fn an_empty_household_needs_nothing() {
    let (_d, c) = fresh();
    let a = attention(&c, TODAY).unwrap();
    assert!(a.critical.is_empty() && a.caution.is_empty(), "{a:?}");
}

#[test]
fn critical_and_caution_follow_the_rules() {
    let (_d, c) = fresh();
    let dad = PersonInput {
        name: "Dad".into(),
        birth_date: Some("1990-01-01".into()),
        sex: Some("male".into()),
        height_feet: Some(5.0),
        height_inches: Some(10.0),
        weight_lb: Some(180.0),
        activity_level: Some("low_active".into()),
        ..Default::default()
    };
    household::save(&c, None, &dad, TODAY).unwrap();

    // Medicine: one lot expired (critical), one expiring in 10 days (caution), one fine.
    let p = inventory::create_product(&c, &ProductInput { name: "Ibuprofen".into(), category_id: MEDICINE.into(), ..Default::default() }).unwrap();
    lot(&c, &p, "2026-11-20");
    lot(&c, &p, "2026-12-04");
    lot(&c, &p, "2027-06-01");

    // Tasks: one overdue (critical), one due in 5 days (caution), one in 20 days (neither).
    for (name, due) in [("Overdue", "2026-11-20"), ("Soon", "2026-11-29"), ("Later", "2026-12-14")] {
        tasks::save_task(&c, None, &TaskInput { name: name.into(), kind: "maintenance".into(), every_days: Some(30), next_due: Some(due.into()), ..Default::default() }, "2026-10-01").unwrap();
    }

    // Ruth: rated yes, but last confirmed over a year ago (stale). Ann: entered directly and
    // rated yes just now (confirmed). Tom: unsure (never raised or listed). Bea: known only
    // through Ann, rated yes, never confirmed (counts as unsure).
    let ruth = people::save(&c, None, &ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("yes".into()), ..Default::default() }).unwrap();
    c.execute("UPDATE person SET trust_confirmed_on = '2025-10-01' WHERE id = ?1", [&ruth]).unwrap();
    let ann = people::save(&c, None, &ContactInput { name: "Ann".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("yes".into()), ..Default::default() }).unwrap();
    people::save(&c, None, &ContactInput { name: "Tom".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("unsure".into()), ..Default::default() }).unwrap();
    let bea = people::network::quick_contact(&c, &people::network::QuickContact { name: "Bea".into(), met_through: Some(ann.clone()), ..Default::default() }).unwrap();
    let mut bea_in = ContactInput { name: "Bea".into(), circle_id: NEIGHBORS.into(), trust: Some("yes".into()), ..Default::default() };
    people::save(&c, Some(&bea), &bea_in).unwrap();

    let a = attention(&c, TODAY).unwrap();
    let crit = keys(&a.critical);
    let caut = keys(&a.caution);
    // No water stored: water has its own line, and Food, Water, Shelter (set by water) is not repeated.
    assert!(crit.contains(&"water".to_string()), "{crit:?}");
    assert!(!crit.contains(&"lifeline:food_water_shelter".to_string()), "{crit:?}");
    assert_eq!(a.critical.iter().filter(|x| x.kind == "expired").count(), 1);
    assert_eq!(a.caution.iter().filter(|x| x.kind == "expiring").count(), 1);
    assert!(a.critical.iter().any(|x| x.title == "Overdue task: Overdue"), "{crit:?}");
    assert!(a.caution.iter().any(|x| x.title == "Task due: Soon"), "{caut:?}");
    assert!(!a.caution.iter().chain(a.critical.iter()).any(|x| x.title.ends_with("Later")));
    // Vital roles nobody holds: ONE caution line in ordinary times.
    assert!(!a.critical.iter().any(|x| x.kind == "role"), "{crit:?}");
    assert_eq!(a.caution.iter().filter(|x| x.kind == "role").count(), 1);
    // Stale or unconfirmed trusted ties: Ruth and Bea, with Reconfirm offered.
    let ties: Vec<&Alert> = a.caution.iter().filter(|x| x.kind == "tie").collect();
    assert_eq!(ties.iter().map(|t| t.key.clone()).collect::<Vec<_>>(), vec![format!("tie:{bea}"), format!("tie:{ruth}")]);
    assert!(ties.iter().all(|t| t.reconfirm));

    // Dealing with a thing is the only way it leaves: help exchanged with Ruth, Bea reconfirmed.
    c.execute(
        "INSERT INTO help_log (id, person_id, direction, on_date, what, created_at, modified_at) VALUES ('h1', ?1, 'given', '2026-11-01', 'soup', '', '')",
        [&ruth],
    )
    .unwrap();
    // Saving Bea's rating again does not confirm someone known only through another.
    bea_in.trust = Some("likely".into());
    people::save(&c, Some(&bea), &bea_in).unwrap();
    assert!(keys(&attention(&c, TODAY).unwrap().caution).contains(&format!("tie:{bea}")));
    people::trust::reconfirm(&c, &bea, TODAY).unwrap();
    let a = attention(&c, TODAY).unwrap();
    assert!(!a.caution.iter().any(|x| x.kind == "tie"), "{:?}", keys(&a.caution));

    // In a declared emergency the missing roles turn red.
    emergency::start(&c, None, "likely", TODAY).unwrap();
    let a = attention(&c, TODAY).unwrap();
    assert!(a.critical.iter().any(|x| x.kind == "role"));
}

#[test]
fn a_declared_emergency_is_critical_until_ended() {
    let (_d, c) = fresh();
    emergency::start(&c, None, "likely", TODAY).unwrap();
    assert_eq!(keys(&attention(&c, TODAY).unwrap().critical), vec!["emergency"]);
}
