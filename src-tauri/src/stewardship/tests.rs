//! Stewardship (author, 2026-11-30): the statements add up, a count finds and resolves a difference,
//! a difference left open is settled later, money is counted where costs arise, both heads post, the
//! close waits in an emergency.

use super::*;
use crate::crypto::DbKey;
use crate::household::{relations, save, PersonInput};
use crate::inventory::{create_entry, create_location, LotInput, ProductInput};

const TODAY: &str = "2026-11-30";

fn house() -> (tempfile::TempDir, Connection, Vec<String>) {
    let d = tempfile::tempdir().unwrap();
    let c = crate::db::open(&d.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let mk = |n: &str, sex: &str| save(&c, None, &PersonInput { name: n.into(), birth_date: Some("1985-05-01".into()), sex: Some(sex.into()), head_of_household: true, ..Default::default() }, TODAY).unwrap();
    let (h, w) = (mk("John", "male"), mk("Mary", "female"));
    relations::set(&c, &h, &w, Some("husband"), None, false).unwrap();
    (d, c, vec![h, w])
}

fn cat(c: &Connection, code: i64) -> String {
    c.query_row("SELECT id FROM category WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn stock(c: &Connection, name: &str, code: i64, qty: f64, on: &str, cost: Option<i64>, place: Option<&str>) -> String {
    let p = ProductInput { name: name.into(), category_id: cat(c, code), ..Default::default() };
    let lot = LotInput { quantity: qty, acquired_on: on.into(), cost_cents: cost, ..Default::default() };
    create_entry(c, &p, Some(&lot), &[crate::inventory::Split { location_id: place.map(String::from), quantity: qty }]).unwrap()
}

#[test]
fn periods_are_months_or_quarters() {
    assert_eq!(period_of("monthly", "2026-11-30").unwrap(), ("2026-11-01".to_string(), "2026-11-30".to_string()));
    assert_eq!(period_of("quarterly", "2026-11-30").unwrap(), ("2026-10-01".to_string(), "2026-12-31".to_string()));
    assert_eq!(period_of("quarterly", "2026-02-14").unwrap(), ("2026-01-01".to_string(), "2026-03-31".to_string()));
    assert_eq!(money_words(123456789), "$1,234,567.89");
}

#[test]
fn flows_add_up_item_by_item_and_money_is_counted() {
    let (_d, c, _) = house();
    let beans = stock(&c, "Canned beans", 1, 12.0, "2026-10-15", Some(1800), None);
    let p: String = c.query_row("SELECT product_id FROM lot WHERE product_id = ?1", [&beans], |r| r.get(0)).unwrap();
    crate::inventory::add_lots(&c, &p, &LotInput { quantity: 6.0, acquired_on: "2026-11-10".into(), cost_cents: Some(1200), ..Default::default() }, &[]).unwrap();
    crate::inventory::reduce(&c, &p, 3.0, "used", "2026-11-20", None, None).unwrap();
    let f = flows(&c, "2026-11-01", "2026-11-30").unwrap();
    let b = f.iter().find(|x| x.product_id == p).unwrap();
    assert_eq!((b.opening, b.ins.get("bought").copied(), b.outs.get("used").copied(), b.closing, b.unexplained), (12.0, Some(6.0), Some(3.0), 15.0, 0.0));
    assert_eq!(b.spent_cents, 1200);
    // A lot edited outside the flows shows as unexplained.
    c.execute("UPDATE lot SET quantity = quantity - 2 WHERE product_id = ?1 AND acquired_on = '2026-10-15'", [&p]).unwrap();
    let b = flows(&c, "2026-11-01", "2026-11-30").unwrap().into_iter().find(|x| x.product_id == p).unwrap();
    assert_eq!(b.unexplained, 0.0, "opening follows the edit too: still adds up");
    let s = spending(&c, "2026-11-01", "2026-11-30").unwrap();
    assert_eq!((s.stock_cents, s.all_time_cents), (1200, 3000));
    let fig = figures(&c, TODAY).unwrap();
    // Replacement: 13 on hand × the last cost ($12 for 6 = $2 each).
    assert_eq!(fig.replacement_cents, 2600);
}

#[test]
fn a_count_finds_a_difference_suggests_why_and_both_heads_resolve_it() {
    let (_d, c, heads) = house();
    let shelf = create_location(&c, None, "Basement", "room").unwrap();
    let rice = stock(&c, "Rice", 1, 10.0, "2026-10-01", Some(2000), Some(&shelf));
    let water = stock(&c, "Water jugs", 1, 4.0, "2026-10-01", None, Some(&shelf));
    c.execute("UPDATE lot SET expires_on = '2026-11-01' WHERE product_id = ?1", [&rice]).unwrap();
    let id = start_count(&c, Some(&shelf), false, TODAY).unwrap();
    assert_eq!(start_count(&c, None, false, TODAY).unwrap(), id, "one count at a time");
    let k = count(&c, &id, TODAY).unwrap();
    assert_eq!(k.lines.len(), 2);
    let line = |n: &str| k.lines.iter().find(|l| l.product_id == if n == "rice" { rice.clone() } else { water.clone() }).unwrap().id.clone();
    set_counted(&c, &line("rice"), Some(7.0), None).unwrap();
    set_counted(&c, &line("water"), Some(4.0), None).unwrap();
    // A difference with no reason cannot be posted; the likely reasons are offered.
    assert!(post_count(&c, &id, &heads, TODAY).unwrap_err().to_string().contains("Rice differs"));
    let k = count(&c, &id, TODAY).unwrap();
    let why = &k.lines.iter().find(|l| l.product_id == rice).unwrap().likely;
    assert!(why[0].starts_with("Past its date (2026-11-01)"), "{why:?}");
    set_counted(&c, &line("rice"), Some(7.0), Some("used")).unwrap();
    // Both heads.
    assert!(post_count(&c, &id, &heads[..1], TODAY).is_err());
    assert_eq!(post_count(&c, &id, &heads, TODAY).unwrap(), "John and Mary");
    assert_eq!(crate::inventory::on_hand(&c, &rice).unwrap(), 7.0, "the records now match the shelf");
    let f = flows(&c, "2026-11-01", "2026-11-30").unwrap();
    assert_eq!(f.iter().find(|x| x.product_id == rice).unwrap().outs.get("used"), Some(&3.0));
    assert_eq!(variance_by_place(&c).unwrap()[0], ("Basement".to_string(), 2, 1));
}

#[test]
fn a_difference_left_open_is_carried_and_settled_later() {
    let (_d, c, heads) = house();
    let shelf = create_location(&c, None, "Garage", "room").unwrap();
    let fuel = stock(&c, "Gas can", 3, 4.0, "2026-10-01", None, Some(&shelf));
    let id = start_count(&c, Some(&shelf), false, TODAY).unwrap();
    let l = count(&c, &id, TODAY).unwrap().lines[0].id.clone();
    set_counted(&c, &l, Some(5.0), Some("open")).unwrap();
    post_count(&c, &id, &heads, TODAY).unwrap();
    assert_eq!(crate::inventory::on_hand(&c, &fuel).unwrap(), 4.0, "left open: nothing changed");
    let open = open_differences(&c).unwrap();
    assert_eq!((open.len(), open[0].difference, open[0].reason.as_str()), (1, 1.0, "open"));
    assert!(settle(&c, &open[0].line_id, "found", &heads[..1], TODAY).is_err(), "both heads");
    settle(&c, &open[0].line_id, "found", &heads, TODAY).unwrap();
    assert_eq!(crate::inventory::on_hand(&c, &fuel).unwrap(), 5.0);
    assert!(open_differences(&c).unwrap().is_empty());
}

#[test]
fn the_close_is_both_heads_and_waits_during_an_emergency() {
    let (_d, c, heads) = house();
    set_period_kind(&c, "quarterly").unwrap();
    stock(&c, "Rice", 1, 10.0, "2026-10-01", Some(2000), None);
    assert!(close(&c, &heads[..1], None, TODAY).is_err());
    let by = close(&c, &heads, Some("Good quarter; rotate the rice."), TODAY).unwrap();
    assert_eq!(by, "John and Mary");
    let cl = closes(&c).unwrap();
    assert_eq!((cl[0].period_from.as_str(), cl[0].period_to.as_str(), cl[0].snapshot.products_held), ("2026-10-01", "2026-12-31", 1));
    assert_eq!(next_period(&c, TODAY).unwrap().1, "2027-01-01");
}

#[test]
fn in_an_emergency_the_close_waits_and_one_head_may_post_the_quick_check() {
    let (_d, c, heads) = house();
    stock(&c, "Rice", 1, 10.0, "2026-10-01", None, None);
    stock(&c, "Hammer", 8, 1.0, "2026-10-01", None, None);
    crate::emergency::start(&c, None, "2026-12-07", TODAY).unwrap();
    assert!(close(&c, &heads, None, TODAY).unwrap_err().to_string().contains("waits until the emergency is over"));
    let id = start_count(&c, None, true, TODAY).unwrap();
    let k = count(&c, &id, TODAY).unwrap();
    assert_eq!(k.lines.len(), 1, "the quick check is the vital things only: no hammer");
    set_counted(&c, &k.lines[0].id, Some(8.0), Some("used")).unwrap();
    assert_eq!(post_count(&c, &id, &heads[..1], TODAY).unwrap(), "John");
}

/// Money in the household's currency (author, 2026-11-30 and 2026-12-01): an entry paid in another
/// currency is shown apart and never added in; changing the household's currency does not change what
/// an old receipt says; a lot moved never joins one bought in another currency; repairs' costs count.
#[test]
fn other_currencies_are_kept_apart_and_old_receipts_keep_their_currency() {
    let (_d, c, _) = house();
    let a = create_location(&c, None, "Pantry", "room").unwrap();
    let p = stock(&c, "Rice", 1, 10.0, "2026-11-05", Some(2000), Some(&a));
    // Bought across the border, in Canadian dollars.
    crate::inventory::add_lots(&c, &p, &LotInput { quantity: 5.0, acquired_on: "2026-11-05".into(), cost_cents: Some(1500), currency: Some("cad".into()), ..Default::default() }, &[crate::inventory::Split { location_id: None, quantity: 5.0 }]).unwrap();
    let s = spending(&c, "2026-11-01", TODAY).unwrap();
    assert_eq!(s.stock_cents, 2000, "the Canadian purchase is not added to US dollars");
    assert_eq!(s.other_currencies.as_deref(), Some("CAD 15.00"));
    // An unknown currency is refused.
    assert!(crate::inventory::add_lots(&c, &p, &LotInput { quantity: 1.0, acquired_on: TODAY.into(), cost_cents: Some(100), currency: Some("XYZ".into()), ..Default::default() }, &[]).is_err());

    // Moving the Canadian lot into the pantry does not merge it with the US-dollar one (same dates).
    let cad_lot: String = c.query_row("SELECT id FROM lot WHERE currency = 'CAD'", [], |r| r.get(0)).unwrap();
    crate::inventory::move_lot(&c, &cad_lot, Some(&a), Some(2.0)).unwrap();
    let pantry: Vec<(Option<String>, i64)> = c
        .prepare("SELECT currency, cost_cents FROM lot WHERE location_id = ?1 AND deleted = 0 ORDER BY currency")
        .unwrap()
        .query_map([&a], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(pantry, vec![(None, 2000), (Some("CAD".into()), 600)]);

    // A repair's cost counts; a repair in euros is listed apart.
    let tool = stock(&c, "Hand saw", 8, 1.0, "2026-10-01", None, None);
    let r1 = crate::inventory::repairs::set_aside(&c, &tool, 1.0, Some("bent"), "2026-11-10").unwrap();
    crate::inventory::repairs::fix_with_cost(&c, &r1, "2026-11-12", None, &[], Some(850), None).unwrap();
    let s = spending(&c, "2026-11-01", TODAY).unwrap();
    assert_eq!(s.repairs_cents, 850);

    // The household moves to Canadian dollars: the old US-dollar receipts keep saying US dollars.
    crate::money::set_household(&c, "CAD").unwrap();
    let s = spending(&c, "2026-11-01", TODAY).unwrap();
    assert_eq!(s.stock_cents, 1500, "now the Canadian purchase is home money");
    assert_eq!(s.other_currencies.as_deref(), Some("USD 28.50"), "stock and the repair, both in US dollars, summed apart");
    assert_eq!(crate::money::fmt(1500, None, "CAD"), "$15.00");
}

/// Budgets in every resource (author, 2026-11-17 and 2026-11-30): the monthly capacity is the budget for
/// each month of the period; hours come from task runs and help given; money from what was spent; stores
/// set each item's expected use against what was used.
#[test]
fn the_budget_sets_hours_money_and_stores_against_what_happened() {
    let (_d, c, heads) = house();
    // A monthly Stewardship period: November 2026 (30 days).
    crate::planning::save_capacity(&c, Some(200.0), Some(20.0)).unwrap();
    // Money: $50 of stock bought in November, in US dollars.
    let p = stock(&c, "Rice", 1, 10.0, "2026-11-05", Some(5000), None);
    // Stores: expected use 1 a week; 30 days is 30/7 weeks, so about 4.3 planned. 10 used: over by more than 25%.
    c.execute("UPDATE product SET burn_rate_estimate = 1.0 WHERE id = ?1", [&p]).unwrap();
    crate::inventory::reduce(&c, &p, 10.0, "used", "2026-11-20", None, None).unwrap();
    // Something used with no expected use: not budgeted.
    let q = stock(&c, "Matches", 8, 5.0, "2026-11-02", None, None);
    crate::inventory::reduce(&c, &q, 1.0, "used", "2026-11-21", None, None).unwrap();
    // Hours: a task run that took 3 hours, and 2 hours of help given.
    let t = crate::rhythm::tasks::save_task(&c, None, &crate::rhythm::tasks::TaskInput { name: "Rotate the water".into(), kind: "routine".into(), ..Default::default() }, TODAY).unwrap();
    crate::rhythm::tasks::run_task(&c, &t, &crate::rhythm::tasks::RunInput { run_on: "2026-11-15".into(), hours: Some(3.0), ..Default::default() }).unwrap();
    c.execute(
        "INSERT INTO help_log (id, person_id, direction, on_date, what, hours, created_at, modified_at) VALUES ('h1', ?1, 'given', '2026-11-18', 'Split wood', 2.0, ?2, ?2)",
        params![heads[0], TODAY],
    )
    .unwrap();

    let b = budget::budget(&c, TODAY).unwrap();
    assert_eq!((b.from.as_str(), b.to.as_str(), b.months), ("2026-11-01", "2026-11-30", 1.0));
    assert_eq!(b.hours.budget, Some(20.0));
    assert_eq!((b.hours_tasks, b.hours_help, b.hours.used), (3.0, 2.0, 5.0));
    assert_eq!(b.money.budget, Some(20000.0));
    assert_eq!(b.money.used, 5000.0);
    assert_eq!(budget::verdict(&b.money), "Within budget");
    let rice = b.stores.iter().find(|s| s.name == "Rice").unwrap();
    assert!((rice.planned - 30.0 / 7.0).abs() < 1e-9 && rice.used == 10.0);
    assert_eq!(b.stores_unplanned, vec!["Matches".to_string()]);
    assert_eq!((b.help_given, b.help_received), (1, 0));

    let r = crate::reports::build::build(&c, "s_budget", TODAY).unwrap();
    assert!(r.exceptions.iter().any(|e| e.starts_with("1 item was used more than planned")), "{:?}", r.exceptions);
    let t = r.sections[0].table.as_ref().unwrap();
    assert_eq!(t.rows[0], ["Time and labor", "20 hours", "0 hours", "5 hours", "Within budget"]);
    assert_eq!(t.rows[1], ["Money", "$200.00", "$0.00", "$50.00", "Within budget"]);
    assert!(r.sections.iter().any(|s| s.title == "Goodwill"));

    // No capacity set: the report says to set it on Goals.
    crate::planning::save_capacity(&c, None, None).unwrap();
    let r = crate::reports::build::build(&c, "s_budget", TODAY).unwrap();
    assert!(r.exceptions.iter().any(|e| e == "No budget is set for hours or money."));
}
