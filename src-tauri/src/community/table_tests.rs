//! The Table at home (docs/features/exchange-table.md §11, as revised in §12): locks, firearms,
//! the floor warning with its reason, the impact preview against a Test Run done by hand, the
//! rule for who may accept, and that only a paired household can sit at a table.

use super::exchange::{self as xc, PutInput, PutRefusal};
use super::table::{self, TableItem, TableView};
use super::tests::{house_pub, paired_pub};
use super::{identity, peers};
use crate::inventory::{self, LotInput, ProductInput};
use rusqlite::Connection;
use serde_json::json;

const TODAY: &str = "2026-11-29";

fn cat(code: i64) -> String {
    format!("ca000000-0000-4000-8000-00000000000{code}")
}

pub(super) fn stock(c: &Connection, name: &str, code: i64, sub: Option<&str>, attrs: serde_json::Value, qty: f64) -> String {
    let p = ProductInput {
        name: name.into(),
        category_id: cat(code),
        subcategory_id: sub.map(|s| crate::templates::subcategory_id(code, s)),
        attributes: Some(attrs),
        ..Default::default()
    };
    let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    inventory::create_entry(c, &p, Some(&lot), &[]).unwrap()
}

fn good(what: &str, qty: f64) -> TableItem {
    TableItem { kind: "good".into(), what: what.into(), quantity: Some(qty), ..Default::default() }
}

fn put(c: &Connection, item: TableItem, pid: Option<&str>, reason: Option<&str>) -> Result<(TableItem, table::Private), PutRefusal> {
    xc::place(c, &PutInput { item, product_id: pid.map(String::from), reason: reason.map(String::from) }, TODAY)
}

#[test]
fn prescriptions_and_carrot_family_plants_never_go_on_the_table() {
    let (_d, c, _) = house_pub("Smith", "John", "Mary");
    crate::catalog::sync(&c).unwrap();
    let rx = stock(&c, "Lisinopril", 2, Some("Prescription medications"), json!({}), 30.0);
    // Fennel seed is carrot family: it could be stocked only as bought, never foraged.
    let fennel_cat: String = c.query_row("SELECT id FROM catalog_item WHERE name = 'Fennel seed' AND deleted = 0", [], |r| r.get(0)).unwrap();
    let fennel = inventory::create_entry(
        &c,
        &ProductInput {
            name: "Fennel seed".into(),
            category_id: cat(2),
            catalog_item_id: Some(fennel_cat),
            safety: Some(crate::knowledge::safety::SafetyAck { not_foraged: true, look_alike_seen: true, ..Default::default() }),
            ..Default::default()
        },
        Some(&LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), ..Default::default() }),
        &[],
    )
    .unwrap();

    assert_eq!(put(&c, good("Lisinopril", 10.0), Some(&rx), Some("they asked")).unwrap_err(), PutRefusal::Locked { text: xc::PRESCRIPTION_LOCK.into() });
    assert_eq!(put(&c, good("Fennel seed", 1.0), Some(&fennel), Some("a gift")).unwrap_err(), PutRefusal::Locked { text: xc::CARROT_LOCK.into() });
    // Typed by name, or asked for from them: still locked.
    assert!(matches!(put(&c, good("Fennel seed", 1.0), None, None), Err(PutRefusal::Locked { .. })));
    let ask = TableItem { requested: true, ..good("Fennel seed", 1.0) };
    assert!(matches!(put(&c, ask, None, None), Err(PutRefusal::Locked { .. })));

    // In "You have" both show greyed with the reason.
    let lock = |pid: &str| -> Option<String> { goods_only(&c).into_iter().find(|g| g.product_id == pid).unwrap().lock };
    assert_eq!(lock(&rx).as_deref(), Some(xc::PRESCRIPTION_LOCK));
    assert_eq!(lock(&fennel).as_deref(), Some(xc::CARROT_LOCK));
}

fn goods_only(c: &Connection) -> Vec<xc::TrayGood> {
    xc::tray_goods(c, TODAY).unwrap()
}

#[test]
fn firearms_stay_hidden_until_the_heads_turn_them_on() {
    let (_d, c, both) = house_pub("Smith", "John", "Mary");
    let rifle = stock(&c, ".22 rifle", 5, Some("Firearms"), json!({}), 1.0);
    assert!(!goods_only(&c).iter().any(|g| g.product_id == rifle), "hidden by default");
    assert!(matches!(put(&c, TableItem { kind: "loan".into(), what: "Rifle".into(), due: Some("2026-12-05".into()), ..Default::default() }, Some(&rifle), None), Err(PutRefusal::Locked { .. })));
    // One head alone cannot turn it on.
    assert!(xc::set_firearms(&c, true, &both[..1], TODAY).is_err());
    xc::set_firearms(&c, true, &both, TODAY).unwrap();
    assert!(goods_only(&c).iter().any(|g| g.product_id == rifle), "shown once allowed");
    let (item, _) = put(&c, TableItem { kind: "loan".into(), what: "Rifle".into(), due: Some("2026-12-05".into()), ..Default::default() }, Some(&rifle), None).unwrap();
    assert!(item.details.unwrap().contains("Transfer laws"), "the state-law notice travels with it");
}

#[test]
fn giving_below_the_floor_warns_and_the_reason_is_recorded() {
    let ((_da, a, a_both), (_db, b, _)) = paired_pub();
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    // Ten cans of beans and nothing else: far under 3 months of food, so none is surplus.
    let beans = stock(&a, "Beans", 1, Some("Canned"), json!({ "servings_per_container": 3, "calories": 110 }), 10.0);
    match put(&a, good("Beans", 4.0), Some(&beans), None) {
        Err(PutRefusal::Warning { warnings }) => assert!(warnings[0].contains("3-month supply"), "{warnings:?}"),
        other => panic!("expected a warning, got {other:?}"),
    }
    // More than is on hand is simply refused.
    assert!(matches!(put(&a, good("Beans", 40.0), Some(&beans), Some("x")), Err(PutRefusal::Invalid { .. })));
    // With a reason it goes on the table; the reason stays home (never in the item that crosses).
    let (item, private) = put(&a, good("Beans", 4.0), Some(&beans), Some("Their baby is due and they are out of food")).unwrap();
    assert_eq!(private.floor_reason.as_deref(), Some("Their baby is due and they are out of food"));
    assert!(!serde_json::to_string(&item).unwrap().contains("baby"));

    // Agreed and saved: the reason is on the line and in the change log.
    let mut v = TableView::new(&smith, &jones, "Jones");
    v.apply(table::Side::Ours, &table::Msg::Put { item: item.clone() });
    let d = v.digest();
    v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "John and Mary".into() });
    v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "Tom and Ann".into(), on: TODAY.into() });
    let mut private_map = std::collections::HashMap::new();
    private_map.insert(item.id.clone(), private);
    let id = xc::save_agreed(&a, &v, &private_map, "sealed").unwrap();
    let ex = xc::list(&a, None, TODAY).unwrap();
    assert_eq!(ex[0].id, id);
    assert_eq!(ex[0].lines[0].floor_reason.as_deref(), Some("Their baby is due and they are out of food"));
    let logged: i64 = a.query_row("SELECT COUNT(*) FROM change_log WHERE summary LIKE '%below the 3-month floor%baby%'", [], |r| r.get(0)).unwrap();
    assert_eq!(logged, 1);
    let _ = a_both;
}

#[test]
fn the_impact_preview_matches_a_test_run_done_by_hand() {
    let (_d, c, _) = house_pub("Smith", "John", "Mary");
    // A member with height and weight, so Test Run can count the household.
    crate::household::save(
        &c,
        None,
        &crate::household::PersonInput {
            name: "Ruth".into(),
            birth_date: Some("1990-03-01".into()),
            sex: Some("female".into()),
            height_feet: Some(5.0),
            height_inches: Some(6.0),
            weight_lb: Some(140.0),
            activity_level: Some("low_active".into()),
            ..Default::default()
        },
        TODAY,
    )
    .unwrap();
    // 20 jugs of 5 gal = 100 gal of water for two.
    let water = stock(&c, "Water jugs", 1, Some("Water"), json!({ "capacity_gal": 5, "filled_gal": 5 }), 20.0);
    // The scenario last run in Test Run is the one the preview uses: a long flood (90 days).
    crate::testrun::run_and_save(&c, "flood", "long", TODAY).unwrap();
    let p = xc::preview(&c, &[(water.clone(), 8.0)], TODAY).unwrap();
    assert_eq!(p.scenario_id, "flood", "the scenario last run");
    let line = p.lines.iter().find(|l| l.lifeline.contains("Water") || l.lifeline.contains("Food")).unwrap_or_else(|| panic!("{p:?}"));
    // The preview changed nothing.
    assert_eq!(inventory::on_hand(&c, &water).unwrap(), 20.0);
    // By hand: give the 8 jugs, then run the same Test Run.
    let (scenario, duration) = xc::preview_scenario(&c).unwrap();
    let before = crate::testrun::compute(&c, &scenario, &duration, TODAY).unwrap();
    inventory::reduce(&c, &water, 8.0, "donated", TODAY, None, None).unwrap();
    let after = crate::testrun::compute(&c, &scenario, &duration, TODAY).unwrap();
    let by_hand = |r: &crate::testrun::RunResult| r.lifelines.iter().find(|l| l.name == line.lifeline).unwrap().fail_day;
    assert_eq!(line.before, by_hand(&before));
    assert_eq!(line.after, by_hand(&after));
    assert_ne!(line.before, line.after);
    assert!(p.summary.contains("→"));
}

#[test]
fn big_items_wait_for_every_head_and_prepared_ones_need_only_one() {
    let ((_da, a, a_both), (_db, b, _)) = paired_pub();
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let mut v = TableView::new(&smith, &jones, "Jones");
    let eggs = TableItem { id: "e".into(), prepared: true, ..good("Eggs", 12.0) };
    v.apply(table::Side::Ours, &table::Msg::Put { item: eggs });
    assert_eq!(table::approve(&a, &v, &a_both[..1], TODAY).unwrap(), "John", "one head for what was prepared");
    // A loan of six weeks is big, even if prepared.
    let ladder = TableItem { id: "l".into(), kind: "loan".into(), what: "Ladder".into(), prepared: true, due: Some("2027-01-15".into()), ..Default::default() };
    v.apply(table::Side::Ours, &table::Msg::Put { item: ladder });
    assert!(table::approve(&a, &v, &a_both[..1], TODAY).unwrap_err().contains("every head"));
    assert_eq!(table::approve(&a, &v, &a_both, TODAY).unwrap(), "John and Mary");
}

#[test]
fn only_a_paired_household_can_open_a_table() {
    let ((_da, a, a_both), (_db, b, _)) = paired_pub();
    let (_dc, stranger, _) = house_pub("Stranger", "Sam", "Sue");
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let them = identity::view(&stranger).unwrap().unwrap().household_id;
    assert_eq!(xc::can_open(&a, &jones).unwrap(), "Jones, Oak Ave.");
    assert!(xc::can_open(&a, &them).unwrap_err().to_string().contains("paired with in person"));
    // Revoked: no table either, and nothing can be sealed for them.
    peers::revoke(&a, &jones, &a_both[0], TODAY).unwrap();
    assert!(xc::can_open(&a, &jones).is_err());
    assert!(table::seal_msg(&a, &jones, 1, &table::Msg::Bye).is_err());
}

#[test]
fn an_altered_message_is_refused() {
    let ((_da, a, _), (_db, b, _)) = paired_pub();
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let body = table::seal_msg(&a, &jones, 1, &table::Msg::Say { text: "Ten gallons".into() }).unwrap();
    assert!(table::open_msg(&b, &smith, 0, &body).is_ok());
    // Change one character in the middle of the sealed text.
    let mut chars: Vec<char> = body.chars().collect();
    let mid = chars.len() / 2;
    chars[mid] = if chars[mid] == 'A' { 'B' } else { 'A' };
    let bad: String = chars.into_iter().collect();
    let e = table::open_msg(&b, &smith, 0, &bad).unwrap_err();
    assert!(e.contains("refused"), "{e}");
}

fn item(id: &str, kind: &str, what: &str, qty: Option<f64>, due: Option<&str>) -> TableItem {
    TableItem { id: id.into(), kind: kind.into(), what: what.into(), quantity: qty, due: due.map(String::from), category_code: Some(1), ..Default::default() }
}

/// Seal and part (author, 2026-11-30): today's lines are handed over in one step, what is owed
/// later waits, received goods wait at "Just received" with a reminder until checked and put away.
#[test]
fn seal_and_part_hands_over_today_and_received_goods_wait_to_be_put_away() {
    let ((_da, a, _), (_db, b, _)) = paired_pub();
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let pills = stock(&a, "Pain reliever", 2, None, json!({}), 3.0);
    let ladder = stock(&a, "Extension ladder", 8, None, json!({}), 1.0);
    let mut v = TableView::new(&smith, &jones, "Jones");
    let ours = [
        (item("l-pills", "good", "Pain reliever", Some(1.0), None), Some(pills.clone())),
        (item("l-ladder", "loan", "Extension ladder", Some(1.0), Some("2026-12-13")), Some(ladder.clone())),
        (item("l-wood", "service", "Split firewood", None, Some("2026-12-05")), None),
    ];
    let mut private = std::collections::HashMap::new();
    for (i, pid) in &ours {
        v.apply(table::Side::Ours, &table::Msg::Put { item: i.clone() });
        private.insert(i.id.clone(), table::Private { product_id: pid.clone(), floor_reason: None });
    }
    v.apply(table::Side::Theirs, &table::Msg::Put { item: item("l-honey", "good", "Honey", Some(2.0), None) });
    v.apply(table::Side::Theirs, &table::Msg::Put { item: item("l-eggs", "good", "Eggs", Some(12.0), Some("2026-12-03")) });
    let d = v.digest();
    v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "John".into() });
    v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "Tom".into(), on: TODAY.into() });
    let id = xc::save_agreed(&a, &v, &private, "sealed").unwrap();

    // The terms, before sealing: today, and owed later.
    let plan = xc::seal_plan(&a, &id, TODAY).unwrap();
    let now: Vec<(&str, &str)> = plan.today.iter().map(|l| (l.what.as_str(), l.note.as_str())).collect();
    assert_eq!(now.len(), 3, "{now:?}");
    assert!(now.contains(&("1 Pain reliever", "3 → 2 on hand")), "{now:?}");
    assert!(now.iter().any(|(w, n)| *w == "1 Extension ladder" && n.contains("on loan")), "{now:?}");
    assert!(now.iter().any(|(w, n)| *w == "2 Honey" && n.contains("Just received")), "{now:?}");
    let later: Vec<(&str, &str)> = plan.later.iter().map(|l| (l.what.as_str(), l.note.as_str())).collect();
    assert!(later.contains(&("1 Extension ladder", "comes back to you by 2026-12-13")), "{later:?}");
    assert!(later.contains(&("Split firewood", "on 2026-12-05")), "{later:?}");
    assert!(later.contains(&("12 Eggs", "on 2026-12-03")), "{later:?}");

    // On our Prepare list for them: two things that are now agreed, and one that is not.
    let jones_id: String = a.query_row("SELECT id FROM community_peer LIMIT 1", [], |r| r.get(0)).unwrap();
    let li = |what: &str| super::visit::VisitItem { id: None, kind: "bring".into(), what: what.into(), lifeline: None, product_id: None, quantity: None, table_kind: None, on_hand: None, unit: None };
    super::visit::save_draft(&a, &jones_id, &[li("Pain reliever"), li("Split firewood"), li("Seed potatoes")], "", TODAY).unwrap();
    // Seal: our stock leaves (the ladder until it is returned); theirs goes to Just received.
    xc::seal(&a, &id, TODAY, true).unwrap();
    let left: Vec<String> = super::visit::view(&a, &jones_id, TODAY).unwrap().items.into_iter().map(|i| i.what).collect();
    assert_eq!(left, ["Seed potatoes"], "what was agreed comes off the Prepare list");
    assert_eq!(inventory::on_hand(&a, &pills).unwrap(), 2.0);
    assert_eq!(inventory::on_hand(&a, &ladder).unwrap(), 0.0);
    let ex = xc::get(&a, &id, TODAY).unwrap();
    assert_eq!(ex.status, "agreed", "work and eggs are still owed");
    let left: Vec<&str> = ex.lines.iter().filter(|l| l.handed_on.is_none()).map(|l| l.what.as_str()).collect();
    assert_eq!(left, ["Split firewood", "Eggs"]);
    // Sealing twice changes nothing.
    xc::seal(&a, &id, TODAY, true).unwrap();
    assert_eq!(inventory::on_hand(&a, &pills).unwrap(), 2.0);

    // Received: waiting to be checked and put away, with a reminder.
    let r = xc::received(&a).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].name.as_str(), r[0].quantity, r[0].peer.as_str()), ("Honey", 2.0, "Jones, Oak Ave."));
    let att = crate::attention::attention(&a, TODAY).unwrap();
    assert!(att.caution.iter().any(|x| x.key == "just-received" && x.title == "1 thing from the Table to put away"), "{:?}", att.caution);

    // Put away: name, category, date, place. Then it is off the list and the reminder goes.
    let pantry = inventory::create_location(&a, None, "Pantry", "place").unwrap();
    assert!(xc::put_away(&a, &xc::PutAway { line_id: r[0].line_id.clone(), name: "Wildflower honey".into(), category_id: cat(1), quantity: 2.0, on: TODAY.into(), ..Default::default() }).is_err(), "a place is required");
    let pid = xc::put_away(
        &a,
        &xc::PutAway { line_id: r[0].line_id.clone(), name: "Wildflower honey".into(), category_id: cat(1), quantity: 2.0, expires_on: Some("2028-06-01".into()), location_id: Some(pantry.clone()), on: TODAY.into(), ..Default::default() },
    )
    .unwrap();
    assert!(xc::received(&a).unwrap().is_empty());
    let (name, incomplete): (String, i64) = a.query_row("SELECT name, incomplete FROM product WHERE id = ?1", [&pid], |x| Ok((x.get(0)?, x.get(1)?))).unwrap();
    assert_eq!((name.as_str(), incomplete), ("Wildflower honey", 0));
    let (at, exp): (String, Option<String>) = a.query_row("SELECT location_id, expires_on FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0", [&pid], |x| Ok((x.get(0)?, x.get(1)?))).unwrap();
    assert_eq!((at, exp.as_deref()), (pantry, Some("2028-06-01")));
    assert!(!crate::attention::attention(&a, TODAY).unwrap().caution.iter().any(|x| x.key == "just-received"));
}

/// Reopen (author, 2026-11-30): an agreed table can go back to open to fix a mistake, until
/// anything changes hands; the withdrawn record goes, and a new agreement has its own number.
#[test]
fn an_agreed_table_reopens_to_change_a_line_until_something_is_handed_over() {
    let ((_da, a, _), (_db, b, _)) = paired_pub();
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let mut v = TableView::new(&smith, &jones, "Jones");
    let mut beans = item("l-beans", "good", "Beans", Some(4.0), None);
    v.apply(table::Side::Ours, &table::Msg::Put { item: beans.clone() });
    let agree = |v: &mut TableView| {
        let d = v.digest();
        v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "John".into() });
        v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "Tom".into(), on: TODAY.into() });
    };
    agree(&mut v);
    let first = v.agreed.clone().unwrap();
    let none = std::collections::HashMap::new();
    let id = xc::save_agreed(&a, &v, &none, "sealed").unwrap();

    // Meant 3, wrote 4: reopen, change the line, agree again.
    assert!(v.can_reopen());
    v.apply(table::Side::Theirs, &table::Msg::Reopen { reason: "it should be 3 cans".into() });
    assert!(v.agreed.is_none() && v.countered);
    assert_eq!(v.reopened.as_deref(), Some(first.digest.as_str()));
    assert!(v.said.last().unwrap().text.contains("reopened the table to change something: it should be 3 cans"));
    xc::withdraw(&a, &id).unwrap();
    assert!(xc::list(&a, None, TODAY).unwrap().is_empty(), "the withdrawn agreement leaves no record");
    beans.quantity = Some(3.0);
    v.apply(table::Side::Ours, &table::Msg::Put { item: beans });
    assert_eq!(v.ours.len(), 1);
    assert_eq!(v.ours[0].item.quantity, Some(3.0));
    agree(&mut v);
    assert_ne!(v.agreed.as_ref().unwrap().number, first.number, "a different table, a different number");
    let id2 = xc::save_agreed(&a, &v, &none, "sealed").unwrap();

    // Once something is handed over it can no longer be reopened (cancel it instead).
    xc::seal(&a, &id2, TODAY, true).unwrap();
    v.apply(table::Side::Ours, &table::Msg::Handed { id: "l-beans".into(), on: TODAY.into() });
    assert!(!v.can_reopen());
    v.apply(table::Side::Theirs, &table::Msg::Reopen { reason: String::new() });
    assert!(v.agreed.is_some());
    assert!(xc::withdraw(&a, &id2).is_err());
}

/// Teaching is a skill, not goods (hand-test 2026-11-30): only a skill someone here holds at
/// "practiced" or better can be offered; and a line received by mistake can be set aside.
#[test]
fn teaching_is_offered_only_from_our_skills_and_a_mistaken_line_can_be_set_aside() {
    let ((_da, a, a_both), (_db, b, _)) = paired_pub();
    let teach = |c: &Connection, what: &str| put(c, TableItem { kind: "skill".into(), what: what.into(), ..Default::default() }, None, None);
    match teach(&a, "Teach canning") {
        Err(PutRefusal::Invalid { text }) => assert!(text.contains("No one in this household has a skill recorded"), "{text}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    let now = "2026-11-01T00:00:00Z";
    a.execute("INSERT INTO skill (id, name, created_at, modified_at) VALUES ('sk-can', 'Canning', ?1, ?1)", [now]).unwrap();
    a.execute("INSERT INTO person_skill (id, person_id, skill_id, level, created_at, modified_at) VALUES ('ps-1', ?1, 'sk-can', 1, ?2, ?2)", rusqlite::params![a_both[0], now]).unwrap();
    assert!(teach(&a, "Teach canning").is_err(), "a beginner (level 1) does not teach yet");
    a.execute("UPDATE person_skill SET level = 3 WHERE id = 'ps-1'", []).unwrap();
    match teach(&a, "Teaching a skill") {
        Err(PutRefusal::Invalid { text }) => assert_eq!(text, "Choose one of this household's skills to teach: Canning."),
        other => panic!("expected a refusal, got {other:?}"),
    }
    let (lesson, _) = teach(&a, "Teach canning").unwrap();
    assert_eq!(lesson.kind, "skill");

    // On the other side: a "lesson" that came as goods by mistake is set aside, and leaves the inventory.
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let mut v = TableView::new(&jones, &smith, "Smith");
    v.apply(table::Side::Theirs, &table::Msg::Put { item: item("l-oops", "good", "Teaching a skill", Some(1.0), None) });
    let d = v.digest();
    v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "Tom".into() });
    v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "John".into(), on: TODAY.into() });
    let id = xc::save_agreed(&b, &v, &std::collections::HashMap::new(), "sealed").unwrap();
    xc::seal(&b, &id, TODAY, true).unwrap();
    let r = xc::received(&b).unwrap();
    assert_eq!(r.len(), 1);
    let pid = r[0].product_id.clone().unwrap();
    xc::dismiss_received(&b, "l-oops", TODAY).unwrap();
    assert!(xc::received(&b).unwrap().is_empty());
    let deleted: i64 = b.query_row("SELECT deleted FROM product WHERE id = ?1", [&pid], |x| x.get(0)).unwrap();
    assert_eq!(deleted, 1);
    assert!(xc::get(&b, &id, TODAY).unwrap().history.iter().any(|h| h.contains("set aside")));
}

fn goal_by(c: &Connection, key: &str) -> (String, String, String) {
    c.query_row("SELECT id, title, person_ids FROM goal WHERE source_key = ?1 AND deleted = 0", [key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap()
}

fn finish(c: &Connection, id: &str, title: &str, people: Vec<String>) -> Result<String, crate::inventory::InvError> {
    crate::planning::save_goal(
        c,
        Some(id),
        &crate::planning::GoalInput { title: title.into(), kind: Some("learning".into()), target_date: "2026-12-30".into(), person_ids: people, status: Some("done".into()), ..Default::default() },
        TODAY,
    )
}

/// Lessons and work after the Table (author, 2026-11-30): the learner's household gets a Goal, the
/// teacher's household a Goal to teach, and work becomes a Task; finishing them closes the loop, and
/// a learned skill goes onto the person's profile at Novice.
#[test]
fn a_lesson_becomes_goals_on_both_sides_and_learning_adds_the_skill_at_novice() {
    let ((_da, a, a_both), (_db, b, b_both)) = paired_pub();
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let teacher: String = a.query_row("SELECT name FROM person WHERE id = ?1", [&a_both[0]], |r| r.get(0)).unwrap();
    let lesson = TableItem { id: "l-can".into(), kind: "skill".into(), what: "Teach canning".into(), due: Some("2026-12-12".into()), details: Some(format!("Taught by {teacher}.")), ..Default::default() };
    let work = TableItem { id: "l-wood".into(), kind: "service".into(), what: "Split firewood".into(), due: Some("2026-12-05".into()), details: Some(format!("Done by {teacher}.")), ..Default::default() };
    let agree = |c: &Connection, me: &str, peer: &str, name: &str, side: table::Side| {
        let mut v = TableView::new(me, peer, name);
        v.apply(side, &table::Msg::Put { item: lesson.clone() });
        v.apply(side, &table::Msg::Put { item: work.clone() });
        let d = v.digest();
        v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "x".into() });
        v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "y".into(), on: TODAY.into() });
        let id = xc::save_agreed(c, &v, &std::collections::HashMap::new(), "sealed").unwrap();
        xc::seal(c, &id, TODAY, true).unwrap();
        id
    };
    // The teacher's household (Smith) gives; the learner's (Jones) receives.
    let ida = agree(&a, &smith, &jones, "Jones", table::Side::Ours);
    let idb = agree(&b, &jones, &smith, "Smith", table::Side::Theirs);
    let smith_name: String = b.query_row("SELECT name FROM community_peer LIMIT 1", [], |r| r.get(0)).unwrap();
    let jones_name: String = a.query_row("SELECT name FROM community_peer LIMIT 1", [], |r| r.get(0)).unwrap();

    // Learner's side: a Goal to learn it (who learns: later), and a Task for the work.
    let (gid, title, people) = goal_by(&b, "table-learn:l-can");
    assert_eq!(title, format!("Have {teacher} ({smith_name}) teach you canning"));
    assert_eq!(people, "[]");
    let (tid, tname): (String, String) = b.query_row("SELECT id, name FROM task_template WHERE source_key = 'table-work:l-wood'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(tname, format!("{teacher} ({smith_name}) helps with: Split firewood"));
    // Done without saying who learned: refused, with the reason.
    let e = finish(&b, &gid, &title, vec![]).unwrap_err().to_string();
    assert!(e.contains("Add who learned canning to this goal first"), "{e}");
    // Done with the learner: Canning is on their profile at Novice, learned from the teacher.
    finish(&b, &gid, &title, vec![b_both[1].clone()]).unwrap();
    let (level, notes): (i64, String) = b
        .query_row("SELECT ps.level, ps.notes FROM person_skill ps JOIN skill s ON s.id = ps.skill_id WHERE ps.person_id = ?1 AND s.name = 'Canning'", [&b_both[1]], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(level, 1);
    assert_eq!(crate::planning::LEVELS[0], "Novice");
    assert!(notes.contains(&format!("Learned from {teacher} ({smith_name})")), "{notes}");
    // The work done: received.
    crate::rhythm::tasks::run_task(&b, &tid, &crate::rhythm::tasks::RunInput { currency: None, hours: None, run_on: "2026-12-05".into(), notes: None, lines: vec![], cost_cents: None }).unwrap();
    let ex = xc::get(&b, &idb, TODAY).unwrap();
    assert!(ex.lines.iter().all(|l| l.arrived_on.is_some()), "{:?}", ex.lines);

    // Teacher's side: a Goal to teach it, for the named teacher; done hands the lesson over.
    let (tg, ttitle, tpeople) = goal_by(&a, "table-teach:l-can");
    assert_eq!(ttitle, format!("Teach canning to {jones_name}"));
    assert!(tpeople.contains(&a_both[0]), "{tpeople}");
    assert!(xc::get(&a, &ida, TODAY).unwrap().lines.iter().find(|l| l.id == "l-can").unwrap().handed_on.is_none());
    finish(&a, &tg, &ttitle, vec![a_both[0].clone()]).unwrap();
    assert!(xc::get(&a, &ida, TODAY).unwrap().lines.iter().find(|l| l.id == "l-can").unwrap().handed_on.is_some());
}

/// Hand-test 2026-11-30, second round: a lesson worded under Goods is still a skill; and a lesson
/// for a skill already being worked toward counts toward that goal, with no duplicate goal.
#[test]
fn a_lesson_is_never_goods_and_counts_toward_a_goal_already_under_way() {
    let ((_da, a, _), (_db, b, b_both)) = paired_pub();
    // Laid down as goods, worded as a lesson: it is a skill (and must be one of ours to give).
    match put(&a, TableItem { kind: "good".into(), what: "Teaching a skill".into(), quantity: Some(1.0), ..Default::default() }, None, None) {
        Err(PutRefusal::Invalid { text }) => assert!(text.contains("skill"), "{text}"),
        other => panic!("expected the skill rule, got {other:?}"),
    }
    let (asked, _) = put(&a, TableItem { kind: "good".into(), what: "Teach us first aid".into(), requested: true, ..Default::default() }, None, None).unwrap();
    assert_eq!(asked.kind, "skill", "asking for a lesson is asking for a skill");

    // Jones is already working toward first aid, for one person.
    let goal = crate::planning::save_goal(
        &b,
        None,
        &crate::planning::GoalInput { title: "Learn first aid".into(), kind: Some("learning".into()), target_date: "2027-03-01".into(), person_ids: vec![b_both[0].clone()], progress_pct: Some(10.0), ..Default::default() },
        TODAY,
    )
    .unwrap();
    let jones = identity::view(&b).unwrap().unwrap().household_id;
    let smith = identity::view(&a).unwrap().unwrap().household_id;
    let mut v = TableView::new(&jones, &smith, "Smith");
    v.apply(table::Side::Theirs, &table::Msg::Put { item: TableItem { id: "l-fa".into(), kind: "skill".into(), what: "Teach first aid".into(), due: Some("2026-12-12".into()), details: Some("Taught by Tony Testy.".into()), ..Default::default() } });
    let d = v.digest();
    v.apply(table::Side::Ours, &table::Msg::Propose { digest: d.clone(), by: "x".into() });
    v.apply(table::Side::Theirs, &table::Msg::Accept { digest: d, by: "y".into(), on: TODAY.into() });
    let id = xc::save_agreed(&b, &v, &std::collections::HashMap::new(), "sealed").unwrap();
    xc::seal(&b, &id, TODAY, true).unwrap();
    // No second goal; the lesson is noted on the one under way.
    let n: i64 = b.query_row("SELECT COUNT(*) FROM goal WHERE deleted = 0 AND status = 'active' AND instr(lower(title), 'first aid') > 0", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let notes: String = b.query_row("SELECT notes FROM goal WHERE id = ?1", [&goal], |r| r.get(0)).unwrap();
    assert!(notes.contains("Tony Testy") && notes.contains("will teach first aid"), "{notes}");
    // Lesson received: progress moves 25 points, and first aid is on that person's profile at Novice.
    xc::lesson_received(&b, "l-fa", "2026-12-12").unwrap();
    let p: f64 = b.query_row("SELECT progress_pct FROM goal WHERE id = ?1", [&goal], |r| r.get(0)).unwrap();
    assert_eq!(p, 35.0);
    let level: i64 = b
        .query_row("SELECT ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id WHERE ps.person_id = ?1 AND s.name = 'First aid'", [&b_both[0]], |r| r.get(0))
        .unwrap();
    assert_eq!(level, 1);
    assert!(xc::get(&b, &id, TODAY).unwrap().lines[0].arrived_on.is_some());
}

/// Cut and choose (author, 2026-12-01): one household divides a shared lot, the other chooses, and the
/// choice becomes one ordinary line that reads the same on both computers.
#[test]
fn cut_and_choose_makes_one_line_the_same_on_both_tables() {
    use table::{Division, Msg, Side};
    let mut a = TableView::new("hh-a", "hh-b", "The Joneses");
    let mut b = TableView::new("hh-b", "hh-a", "The Smiths");
    let both = |a: &mut TableView, b: &mut TableView, from_a: bool, m: Msg| {
        if from_a {
            a.apply(Side::Ours, &m);
            b.apply(Side::Theirs, &m);
        } else {
            b.apply(Side::Ours, &m);
            a.apply(Side::Theirs, &m);
        }
    };
    // The Smiths (a) divide the buck; the Joneses (b) have it hanging in their shed.
    let d = table::check_division(" the buck we took together ", &["hindquarters".into(), "forequarters and backstrap".into()], false, "John".into()).unwrap();
    let id = d.id.clone();
    both(&mut a, &mut b, true, Msg::Divide { division: d.clone() });
    assert_eq!(a.divisions[0].divided_by, "ours");
    assert_eq!(b.divisions[0].divided_by, "theirs");
    assert!(a.ours.is_empty() && a.theirs.is_empty());

    // Proposing before the choice is refused on both screens.
    let dg = a.digest();
    both(&mut a, &mut b, true, Msg::Propose { digest: dg, by: "John".into() });
    assert!(a.proposal.is_none() && b.proposal.is_none());

    // The divider cannot choose; the shares cannot be changed by laying a line with the same id.
    both(&mut a, &mut b, true, Msg::Choose { id: id.clone(), pick: 0, by: "John".into() });
    assert!(a.divisions[0].chosen.is_none());

    // The Joneses choose the hindquarters. They hold the buck, so they give the Smiths the other share.
    both(&mut a, &mut b, false, Msg::Choose { id: id.clone(), pick: 0, by: "Ann".into() });
    assert_eq!(a.divisions[0].chosen, Some(0));
    assert_eq!(a.theirs.len(), 1, "the Joneses give");
    assert_eq!(b.ours.len(), 1);
    let line = &a.theirs[0];
    assert_eq!(line.item.what, "the buck we took together: forequarters and backstrap");
    assert_eq!(
        line.item.details.as_deref(),
        Some("Cut and choose: John divided the buck we took together, and Ann chose. The other share stays with the giver: hindquarters.")
    );
    // The Smiths, who receive, already said yes by dividing.
    assert_eq!(line.reply.as_ref().map(|r| r.answer.as_str()), Some("yes"));
    assert_eq!(a.digest(), b.digest());

    let mut changed = line.item.clone();
    changed.what = "the buck we took together: the neck".into();
    both(&mut a, &mut b, false, Msg::Put { item: changed });
    assert_eq!(a.theirs[0].item.what, "the buck we took together: forequarters and backstrap");
    // No second choice.
    both(&mut a, &mut b, false, Msg::Choose { id: id.clone(), pick: 1, by: "Ann".into() });
    assert_eq!(a.theirs.len(), 1);

    // Now it can be proposed and accepted like any table.
    let dg = a.digest();
    both(&mut a, &mut b, true, Msg::Propose { digest: dg.clone(), by: "John".into() });
    assert!(b.proposal.is_some());
    both(&mut a, &mut b, false, Msg::Accept { digest: dg, by: "Ann".into(), on: TODAY.into() });
    assert_eq!(a.agreed.as_ref().map(|x| x.number.clone()), b.agreed.as_ref().map(|x| x.number.clone()));

    // When the divider holds the lot, the divider gives the chooser the share it chose.
    let mut a = TableView::new("hh-a", "hh-b", "The Joneses");
    let mut b = TableView::new("hh-b", "hh-a", "The Smiths");
    let d = Division { divider_holds: true, ..table::check_division("the cord of oak", &["the split half".into(), "the rounds".into()], true, "John".into()).unwrap() };
    let id = d.id.clone();
    both(&mut a, &mut b, true, Msg::Divide { division: d });
    both(&mut a, &mut b, false, Msg::Choose { id: id.clone(), pick: 1, by: "Ann".into() });
    assert_eq!(a.ours.len(), 1, "the Smiths give");
    assert_eq!(a.ours[0].item.what, "the cord of oak: the rounds");
    // Either household may withdraw it before agreement, line and all.
    both(&mut a, &mut b, false, Msg::Take { id });
    assert!(a.divisions.is_empty() && a.ours.is_empty() && b.theirs.is_empty());
}

#[test]
fn a_division_needs_two_different_shares() {
    assert!(table::check_division("", &["a".into(), "b".into()], true, "J".into()).is_err());
    assert!(table::check_division("wood", &["half".into(), " ".into()], true, "J".into()).is_err());
    assert!(table::check_division("wood", &["Half".into(), "half".into()], true, "J".into()).is_err());
    assert!(table::check_division("wood", &["one".into()], true, "J".into()).is_err());
}
