//! Batch C: the stockpile's shopping list, vendors, the spending split and trips.

use super::*;
use crate::crypto::DbKey;
use crate::inventory::{self, LotInput, ProductInput};

const FOOD: &str = "ca000000-0000-4000-8000-000000000001";
const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";
const MORALE: &str = "ca000000-0000-4000-8000-000000000009";
const TODAY: &str = "2026-11-24";

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn product(c: &Connection, name: &str, cat: &str, min: f64) -> String {
    let p = ProductInput { name: name.into(), category_id: cat.into(), min_on_hand: Some(min), ..Default::default() };
    let l = LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), cost_cents: Some(400), ..Default::default() };
    inventory::create_entry(c, &p, Some(&l), &[]).unwrap()
}

#[test]
fn vendor_kinds_load_with_examples() {
    let k = vendor_kinds();
    assert!(k.len() >= 10);
    assert!(k.iter().any(|v| v.kind == "Pharmacy" && v.examples.iter().any(|e| e == "Walgreens")));
    assert_eq!(k.last().unwrap().kind, "Other");
}

#[test]
fn stores_and_a_products_vendor() {
    let (_d, c) = fresh();
    let p = product(&c, "Ibuprofen", MEDICINE, 0.0);
    let a = save_store(&c, None, &StoreInput { name: "Hy-Vee 72nd St".into(), vendor_kind: Some("Grocery store".into()), ..Default::default() }).unwrap();
    let b = save_store(&c, None, &StoreInput { name: "Walgreens Dodge".into(), vendor_kind: Some("Pharmacy".into()), ..Default::default() }).unwrap();
    assert!(save_store(&c, None, &StoreInput { name: "hy-vee 72nd st".into(), ..Default::default() }).is_err(), "no duplicate names");
    set_product_vendor(&c, &p, Some("Pharmacy"), &[a.clone(), b.clone()]).unwrap();
    let v = product_vendor(&c, &p).unwrap();
    assert_eq!(v.vendor_kind.as_deref(), Some("Pharmacy"));
    assert_eq!(v.store_ids, vec![a.clone(), b.clone()]);
    assert_eq!(stores(&c).unwrap().iter().map(|s| s.products).collect::<Vec<_>>(), vec![1, 1]);
    delete_store(&c, &a).unwrap();
    assert_eq!(product_vendor(&c, &p).unwrap().store_ids, vec![b]);
}

#[test]
fn the_list_orders_by_tier_and_splits_by_cost() {
    let (_d, c) = fresh();
    let med = product(&c, "Ibuprofen", MEDICINE, 5.0);
    let game = product(&c, "Playing cards", MORALE, 3.0);
    let l = list(&c, TODAY).unwrap();
    let ids: Vec<_> = l.lines.iter().filter_map(|x| x.product_id.clone()).collect();
    assert_eq!(ids, vec![med.clone(), game.clone()], "tier 1 before tier 4");
    let m = l.lines.iter().find(|x| x.product_id.as_deref() == Some(&med)).unwrap();
    assert_eq!((m.tier, m.unit_price_cents), (1, Some(400)));
    // Equal prices: the split is even between the two tiers, and adds to 100.
    assert_eq!(l.split, vec![TierShare { tier: 1, pct: 50.0 }, TierShare { tier: 4, pct: 50.0 }]);
    assert!(!l.split_is_custom);
    // The household's own split, then back to the default.
    save_split(&c, Some(&[TierShare { tier: 1, pct: 80.0 }, TierShare { tier: 4, pct: 20.0 }])).unwrap();
    assert!(save_split(&c, Some(&[TierShare { tier: 1, pct: 80.0 }])).is_err(), "must add to 100");
    let l = list(&c, TODAY).unwrap();
    assert!(l.split_is_custom);
    assert_eq!(l.split[0].pct, 80.0);
    save_split(&c, None).unwrap();
    assert!(!list(&c, TODAY).unwrap().split_is_custom);
}

#[test]
fn default_split_without_prices_counts_items() {
    let line = |tier: i64| ShopLine {
        key: format!("k{tier}"),
        title: "x".into(),
        amount: None,
        unit: String::new(),
        why: String::new(),
        kind: "restock".into(),
        urgent: false,
        tier,
        product_id: None,
        category: None,
        vendor_kind: None,
        stores: vec![],
        unit_price_cents: None,
        est_cents: None,
    };
    let (s, basis) = default_split(&[line(1), line(1), line(2)]);
    assert_eq!(s, vec![TierShare { tier: 1, pct: 67.0 }, TierShare { tier: 2, pct: 33.0 }]);
    assert!(basis.contains("no prices"));
}

#[test]
fn finishing_a_trip_puts_it_away_and_records_spending() {
    let (_d, c) = fresh();
    let med = product(&c, "Ibuprofen", MEDICINE, 5.0);
    let rice = product(&c, "Rice", FOOD, 0.0);
    let t = TripInput {
        currency: None,
        trip_date: TODAY.into(),
        store: Some("Hy-Vee".into()),
        budget_cents: Some(5000),
        split: vec![TierShare { tier: 1, pct: 100.0 }],
        notes: None,
        lines: vec![
            TripLine { product_id: med.clone(), quantity: 4.0, cost_cents: Some(1600), expires_on: Some("2028-06-01".into()), location_id: None },
            TripLine { product_id: rice.clone(), quantity: 2.0, cost_cents: Some(900), expires_on: None, location_id: None },
        ],
    };
    let done = finish_trip(&c, &t).unwrap();
    assert_eq!(done.lots, 2);
    assert_eq!(done.to_finish, vec!["Rice".to_string()], "food without a date is marked to finish");
    let on_hand: f64 = c.query_row("SELECT SUM(on_hand) FROM lot_on_hand WHERE product_id = ?1", [&med], |r| r.get(0)).unwrap();
    assert_eq!(on_hand, 5.0);
    let incomplete: i64 = c.query_row("SELECT incomplete FROM product WHERE id = ?1", [&rice], |r| r.get(0)).unwrap();
    assert_eq!(incomplete, 1);
    let tr = trips(&c).unwrap();
    assert_eq!(tr.len(), 1);
    assert_eq!((tr[0].spent_cents, tr[0].items, tr[0].budget_cents), (2500, 2, Some(5000)));
    assert_eq!(tr[0].by_tier, vec![(1, 2500)]);
    // The new price is the one the list uses next.
    let l = list(&c, TODAY).unwrap();
    assert!(l.lines.iter().all(|x| x.product_id.as_deref() != Some(&med)), "restocked past its reorder point");
    // Nothing checked off is refused.
    assert!(finish_trip(&c, &TripInput { lines: vec![], ..t }).is_err());
}

#[test]
fn pantry_days_are_kept_apart() {
    let (_d, c) = fresh();
    assert_eq!(pantry_days(&c).unwrap(), None);
    set_pantry_days(&c, Some(10.0)).unwrap();
    assert_eq!(pantry_days(&c).unwrap(), Some(10.0));
    assert!(set_pantry_days(&c, Some(-1.0)).is_err());
    set_pantry_days(&c, None).unwrap();
    assert_eq!(pantry_days(&c).unwrap(), None);
}

/// Audit A1 (author, 2026-12-11): Readiness › Add to shopping trip puts a line on the trip by hand; buying it
/// finishes it, and a product is never on the trip twice.
#[test]
fn a_hand_added_line_joins_the_trip_until_bought() {
    let (_d, c) = fresh();
    let rice = product(&c, "Rice", FOOD, 0.0);
    let id = add_to_trip(&c, Some(&rice), "Rice", Some(3.0), "bag", Some("Readiness: Food")).unwrap();
    assert_eq!(add_to_trip(&c, Some(&rice), "Rice", Some(4.0), "bag", None).unwrap(), id, "the same product is not added twice");
    let line = list(&c, TODAY).unwrap().lines.into_iter().find(|l| l.kind == "added").unwrap();
    assert_eq!((line.title.as_str(), line.amount, line.why.as_str()), ("Rice", Some(4.0), "Added by hand, from Readiness: Food."));
    assert!(add_to_trip(&c, None, "  ", None, "", None).is_err());
    let t = TripInput {
        currency: None,
        trip_date: TODAY.into(),
        store: None,
        budget_cents: None,
        split: vec![],
        notes: None,
        lines: vec![TripLine { product_id: rice.clone(), quantity: 4.0, cost_cents: None, expires_on: None, location_id: None }],
    };
    finish_trip(&c, &t).unwrap();
    assert!(list(&c, TODAY).unwrap().lines.iter().all(|l| l.kind != "added"));
    // Removing one takes it off.
    let id = add_to_trip(&c, None, "Matches", None, "", None).unwrap();
    remove_added(&c, &id).unwrap();
    assert!(list(&c, TODAY).unwrap().lines.iter().all(|l| l.kind != "added"));
}
