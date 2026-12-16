//! Rhythm tests. The phase's "done when": a month of simulated dates produces
//! the right reminders, and a repeated snooze appears in reports.

use super::giving::{self, GiftInput};
use super::tasks::{self, LineInput, RunInput, RunLine, TaskInput};
use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{LotInput, ProductInput};

const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";
const UTILITIES: &str = "ca000000-0000-4000-8000-000000000003";

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn product(c: &Connection, name: &str, cat: &str, f: impl FnOnce(&mut ProductInput)) -> String {
    let mut p = ProductInput { name: name.into(), category_id: cat.into(), ..Default::default() };
    f(&mut p);
    inventory::create_product(c, &p).unwrap()
}

fn lot(c: &Connection, p: &str, q: f64, expires: Option<(&str, &str)>, held_for: Option<&str>) -> String {
    let l = LotInput {
        quantity: q,
        acquired_on: "2026-09-01".into(),
        expires_on: expires.map(|e| e.0.into()),
        date_type: expires.map(|e| e.1.into()),
        held_for: held_for.map(Into::into),
        ..Default::default()
    };
    inventory::add_lots(c, p, &l, &[]).unwrap().remove(0)
}

fn day(d: &str, n: i64) -> String {
    (parse_date(d).unwrap() + Duration::days(n)).to_string()
}

fn keys(d: &Digest) -> Vec<String> {
    d.top.iter().chain(d.more.iter()).map(|r| r.key.clone()).collect()
}

fn find<'a>(d: &'a Digest, key: &str) -> Option<&'a Reminder> {
    d.top.iter().chain(d.more.iter()).find(|r| r.key == key)
}

#[test]
fn calendar_helpers() {
    // U.S. daylight saving: second Sunday of March, first Sunday of November.
    assert_eq!(nth_weekday(2026, Month::March, Weekday::Sunday, 2).to_string(), "2026-03-08");
    assert_eq!(nth_weekday(2026, Month::November, Weekday::Sunday, 1).to_string(), "2026-11-01");
    assert_eq!(nth_weekday(2027, Month::November, Weekday::Sunday, 1).to_string(), "2027-11-07");
    assert_eq!(monday_of(parse_date("2026-10-01").unwrap()).to_string(), "2026-09-28");
    // A Feb 29 birthday falls on Mar 1 in a common year.
    assert_eq!(md(2027, "02-29").unwrap().to_string(), "2027-03-01");
}

#[test]
fn a_month_of_simulated_dates_produces_the_right_reminders() {
    let (_d, c) = fresh();
    household::save(&c, None, &PersonInput { name: "Kid".into(), birth_date: Some("2020-10-15".into()), ..Default::default() }, "2026-09-01").unwrap();
    // Ibuprofen: use-by Oct 20. A warning 30 days ahead, critical once past.
    let ibu = product(&c, "Ibuprofen", MEDICINE, |_| {});
    let ibu_lot = lot(&c, &ibu, 2.0, Some(("2026-10-20", "use_by")), None);

    let start = "2026-10-01"; // a Thursday; the rotation starts Monday Sep 28
    let mut last: Option<String> = None;
    let mut seen_rotation: Vec<(String, i64)> = vec![]; // (date, category code)
    for n in 0..31 {
        let today = day(start, n);
        let d = digest(&c, &today, last.as_deref()).unwrap();
        last = Some(today.clone());
        let rot = d.top.iter().chain(d.more.iter()).find(|r| r.kind == "rotation");

        // Top 7 in order: critical, then warnings, then this week's category, then the rest.
        assert!(d.top.len() <= DIGEST_TOP);
        let ranks: Vec<u8> = d.top.iter().chain(d.more.iter()).map(rank).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{today}: out of order {ranks:?}");

        // Rotation: done promptly in weeks 1 and 4; week 2 is missed and rolls forward into week 3.
        if let Some(r) = rot {
            seen_rotation.push((today.clone(), d.rotation.code));
            match today.as_str() {
                "2026-10-01" | "2026-10-19" | "2026-10-26" => mark_done(&c, &r.key, &today).unwrap(),
                "2026-10-12" => {
                    assert_eq!(d.rotation.owed, 2, "week 2 rolled forward");
                    assert!(r.detail.contains("Rolled forward"));
                    mark_done(&c, &r.key, &today).unwrap();
                    // The rolled-forward week shows at once, then this week's.
                    let again = digest(&c, &today, last.as_deref()).unwrap();
                    assert_eq!(again.rotation.code, 3);
                    let k = find(&again, "rotation:2").expect("week 3 next").key.clone();
                    mark_done(&c, &k, &today).unwrap();
                    assert!(digest(&c, &today, last.as_deref()).unwrap().rotation.owed == 0);
                }
                _ => {}
            }
        }

        // Seasonal: fall review all month; the daylight-saving review opens 3 days before Nov 1.
        assert!(keys(&d).contains(&"seasonal:fall:2026".to_string()), "{today}");
        assert_eq!(keys(&d).contains(&"seasonal:dst_fall:2026".to_string()), today.as_str() >= "2026-10-29", "{today}");
        // Birthday review from Oct 15.
        let bday = keys(&d).iter().any(|k| k.starts_with("birthday:") && k.ends_with(":2026"));
        assert_eq!(bday, today.as_str() >= "2026-10-15", "{today}");

        // Ibuprofen: a warning before Oct 20, critical after.
        let exp = find(&d, &format!("expired:{ibu_lot}"));
        let soon = find(&d, &format!("expiring:{ibu_lot}"));
        if today.as_str() <= "2026-10-20" {
            assert_eq!(soon.map(|r| r.tier.as_str()), Some("warning"), "{today}");
            assert!(exp.is_none());
        } else if exp.is_some() {
            assert_eq!(exp.unwrap().tier, "critical");
            assert_eq!(d.top[0].key, format!("expired:{ibu_lot}"), "critical first");
        }

        // Oct 21: snooze the expired medicine. Critical: no more than 3 days, and a reason is required.
        if today == "2026-10-21" {
            let k = format!("expired:{ibu_lot}");
            assert!(snooze(&c, &k, 5, "pharmacy closed", &today).is_err(), "critical: 3 days at most");
            assert!(snooze(&c, &k, 2, "", &today).is_err(), "a reason is required");
            assert_eq!(snooze(&c, &k, 3, "pharmacy closed", &today).unwrap(), "2026-10-24");
            assert!(mark_done(&c, &k, &today).is_err(), "a condition can't be marked done");
        }
        if ("2026-10-22".."2026-10-24").contains(&today.as_str()) {
            assert!(find(&d, &format!("expired:{ibu_lot}")).is_none(), "{today}: snoozed");
            assert!(d.snoozed.iter().any(|s| s.key == format!("expired:{ibu_lot}")), "{today}: still listed as snoozed");
        }
        if today == "2026-10-24" {
            // Back, and snoozed again: a repeated snooze.
            snooze(&c, &format!("expired:{ibu_lot}"), 1, "still closed", &today).unwrap();
        }
    }
    // Rotation went 1, 2 (rolled forward), 3, 4, 5 over the month, and Oct 26 started category 5.
    let codes: Vec<i64> = seen_rotation.iter().map(|x| x.1).collect();
    assert_eq!(codes.first(), Some(&1));
    assert!(seen_rotation.iter().any(|(d, c)| d == "2026-10-26" && *c == 5), "{seen_rotation:?}");

    // The fall review, marked done, stays done for the year.
    mark_done(&c, "seasonal:fall:2026", "2026-10-31").unwrap();
    assert!(!keys(&digest(&c, "2026-10-31", None).unwrap()).contains(&"seasonal:fall:2026".to_string()));

    // The repeated snooze appears in the report.
    let rep = honesty_report(&c, "2026-10-31").unwrap();
    let s = rep.snoozes.iter().find(|s| s.key == format!("expired:{ibu_lot}")).unwrap();
    assert_eq!((s.times, s.repeated), (2, true));
    assert_eq!(rep.repeated, 1);
    assert_eq!(s.history[0].2, "still closed");
}

#[test]
fn snoozes_are_limited_to_two_weeks() {
    let (_d, c) = fresh();
    let d = digest(&c, "2026-11-18", None).unwrap();
    let rot = find(&d, "rotation:0").unwrap().key.clone();
    assert!(snooze(&c, &rot, 15, "busy week", "2026-11-18").is_err());
    assert_eq!(snooze(&c, &rot, 14, "busy week", "2026-11-18").unwrap(), "2026-12-02");
    assert!(snooze(&c, "nothing:like:this", 1, "why not", "2026-11-18").is_err());
}

#[test]
fn time_away_puts_critical_first_then_one_combined_list() {
    let (_d, c) = fresh();
    let p = product(&c, "Ibuprofen", MEDICINE, |_| {});
    lot(&c, &p, 1.0, Some(("2026-11-10", "use_by")), None);
    let old = product(&c, "Lamp oil", UTILITIES, |p| p.critical = true); // critical and out since before
    let _ = old;
    let d = digest(&c, "2026-11-20", Some("2026-11-01")).unwrap();
    assert_eq!(d.away_days, Some(19));
    assert!(d.catch_up);
    let order: Vec<(&str, bool)> = d.top.iter().chain(d.more.iter()).map(|r| (r.tier.as_str(), r.new_since_last)).collect();
    let first_non_critical = order.iter().position(|o| o.0 != "critical").unwrap_or(order.len());
    assert!(order[..first_non_critical].iter().all(|o| o.0 == "critical"));
    // After the critical items: everything new since the last opening, then the rest.
    let rest = &order[first_non_critical..];
    let first_old = rest.iter().position(|o| !o.1).unwrap_or(rest.len());
    assert!(rest[first_old..].iter().all(|o| !o.1), "{order:?}");

    // Opening twice in a day keeps the earlier answer.
    assert_eq!(record_open(&c, "2026-11-01").unwrap(), None);
    assert_eq!(record_open(&c, "2026-11-20").unwrap().as_deref(), Some("2026-11-01"));
    assert_eq!(record_open(&c, "2026-11-20").unwrap().as_deref(), Some("2026-11-01"));
}

#[test]
fn unsecured_weapons_are_critical_and_storage_is_checked_monthly() {
    let (_d, c) = fresh();
    const SECURITY: &str = "ca000000-0000-4000-8000-000000000005";
    let gun = product(&c, "Shotgun", SECURITY, |p| p.attributes = Some(serde_json::json!({ "secured_how": "Not secured" })));
    lot(&c, &gun, 1.0, None, None);
    let d = digest(&c, "2026-11-18", None).unwrap();
    assert_eq!(d.top[0].key, format!("unsecured:{gun}"));
    assert_eq!(d.top[0].max_snooze_days, 3);

    inventory::views::update_product(&c, &gun, &ProductInput {
        name: "Shotgun".into(), category_id: SECURITY.into(), attributes: Some(serde_json::json!({ "secured_how": "Safe" })), ..Default::default()
    }).unwrap();
    let d = digest(&c, "2026-11-18", None).unwrap();
    assert!(find(&d, &format!("unsecured:{gun}")).is_none());
    assert!(find(&d, "weapon_check:2026-11").is_some());
    mark_done(&c, "weapon_check:2026-11", "2026-11-18").unwrap();
    assert!(find(&digest(&c, "2026-11-30", None).unwrap(), "weapon_check:2026-11").is_none());
    assert!(find(&digest(&c, "2026-12-01", None).unwrap(), "weapon_check:2026-12").is_some(), "every month");
}

#[test]
fn a_lowered_target_is_recorded_for_reports() {
    let (_d, c) = fresh();
    planning::save_settings(&c, &planning::Settings { purpose: None, target_rung_days: 90, checkin_days: 0 }).unwrap();
    planning::save_settings(&c, &planning::Settings { purpose: None, target_rung_days: 14, checkin_days: 0 }).unwrap();
    let rep = honesty_report(&c, "2026-11-18").unwrap();
    assert_eq!(rep.lowered_targets.len(), 1);
    assert_eq!(rep.lowered_targets[0].summary, "Target lowered from 3 months to 2 weeks");
}

#[test]
fn running_a_task_posts_its_outflows_and_learns() {
    let (_d, c) = fresh();
    let gas = product(&c, "Gasoline", UTILITIES, |p| p.unit = Some("gal".into()));
    lot(&c, &gas, 10.0, None, None);
    let generator = product(&c, "Generator", UTILITIES, |_| {});
    lot(&c, &generator, 1.0, None, None);
    let t = tasks::save_task(&c, None, &TaskInput {
        name: "Monthly generator test".into(),
        kind: "maintenance".into(),
        every_days: Some(30),
        next_due: Some("2026-11-18".into()),
        lines: vec![
            LineInput { product_id: gas.clone(), mode: "consume".into(), planned: 0.5, ..Default::default() },
            LineInput { product_id: generator.clone(), mode: "wear".into(), planned: 1.0, wear_unit: Some("hours".into()), ..Default::default() },
        ],
        ..Default::default()
    }, "2026-11-18").unwrap();

    // Due today: in the digest.
    let d = digest(&c, "2026-11-18", None).unwrap();
    assert!(find(&d, &format!("task:{t}:2026-11-18")).is_some());

    let task = tasks::tasks(&c, "2026-11-18").unwrap().remove(0);
    assert_eq!(task.lines[0].unit_label, "gals");
    let gas_line = task.lines[0].id.clone();
    // Too much: refused, nothing posted.
    assert!(tasks::run_task(&c, &t, &RunInput { run_on: "2026-11-18".into(), lines: vec![RunLine { line_id: gas_line.clone(), actual: 11.0 }], ..Default::default() }).is_err());
    assert_eq!(inventory::on_hand(&c, &gas).unwrap(), 10.0);

    // Actual use was 0.75 gal and 1 hour.
    tasks::run_task(&c, &t, &RunInput { run_on: "2026-11-18".into(), lines: vec![RunLine { line_id: gas_line.clone(), actual: 0.75 }], ..Default::default() }).unwrap();
    assert!((inventory::on_hand(&c, &gas).unwrap() - 9.25).abs() < 1e-9);
    assert_eq!(tasks::wear(&c, &generator).unwrap().hours, 1.0);
    let task = tasks::tasks(&c, "2026-11-18").unwrap().remove(0);
    assert_eq!(task.lines[0].planned, 0.75, "planned learns from actual");
    assert_eq!(task.next_due.as_deref(), Some("2026-12-18"));
    assert!(!task.due);
    assert!(find(&digest(&c, "2026-11-18", None).unwrap(), &format!("task:{t}:2026-11-18")).is_none());

    // A second run at 0.25: planned becomes the average, 0.5.
    tasks::run_task(&c, &t, &RunInput { run_on: "2026-12-18".into(), lines: vec![RunLine { line_id: gas_line, actual: 0.25 }], ..Default::default() }).unwrap();
    assert_eq!(tasks::tasks(&c, "2026-12-18").unwrap()[0].lines[0].planned, 0.5);
    let runs = tasks::task_runs(&c, &t).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].lines[0].variance, 0.25 - 0.75);
    // Used, not donated: the burn rate sees it.
    let used: f64 = c.query_row("SELECT SUM(quantity) FROM stock_reduction WHERE reason = 'used'", [], |r| r.get(0)).unwrap();
    assert!((used - 1.0).abs() < 1e-9);
}

#[test]
fn giving_keeps_a_three_month_floor_and_needs_approval_from_surplus() {
    let (_d, c) = fresh();
    let head = household::save(&c, None, &PersonInput { name: "Parent".into(), head_of_household: true, ..Default::default() }, "2026-11-18").unwrap();
    let kid = household::save(&c, None, &PersonInput { name: "Kid".into(), ..Default::default() }, "2026-11-18").unwrap();
    // Candles: 7 a week. 90 days keeps 90 plus safety stock 5; 120 on hand leaves 25 givable.
    let candles = product(&c, "Candles", UTILITIES, |p| {
        p.burn_rate_estimate = Some(7.0);
        p.safety_stock = Some(5.0);
    });
    lot(&c, &candles, 120.0, None, None);
    lot(&c, &candles, 6.0, None, Some("giving_reserve"));
    let rice = product(&c, "Lamp wicks", UTILITIES, |_| {}); // no use rate: surplus unknown
    lot(&c, &rice, 3.0, Some(("2026-12-01", "best_by")), None);

    let g = giving::giving(&c, "2026-11-18").unwrap();
    let s = g.surplus.iter().find(|x| x.product_id == candles).unwrap();
    assert!((s.givable - 25.0).abs() < 1e-9 && (s.keep - 95.0).abs() < 1e-9, "{s:?}");
    assert_eq!(g.reserve.iter().find(|x| x.product_id == candles).unwrap().givable, 6.0);
    assert_eq!(g.unrated, 1);
    assert_eq!(g.near_expiry.len(), 1, "wicks expire in 13 days");
    assert_eq!(g.heads.len(), 1);

    let gift = |kind: &str, qty: f64, by: Option<&str>| GiftInput {
        kind: kind.into(), given_on: "2026-11-18".into(), recipient: "The Novaks".into(), product_id: Some(candles.clone()),
        quantity: Some(qty), approved_by: by.map(Into::into), ..Default::default()
    };
    // Past the floor: refused.
    assert!(giving::log_gift(&c, &gift("surplus", 30.0, None), "2026-11-18").is_err());
    // Within surplus but unapproved: pending, stock untouched.
    let pending = giving::log_gift(&c, &gift("surplus", 20.0, None), "2026-11-18").unwrap();
    assert_eq!(inventory::on_hand(&c, &candles).unwrap(), 126.0);
    assert_eq!(giving::giving(&c, "2026-11-18").unwrap().pending.len(), 1);
    assert!(find(&digest(&c, "2026-11-18", None).unwrap(), &format!("gift:{pending}")).is_some(), "awaits approval in the digest");
    // Only a head of household approves.
    assert!(giving::approve_gift(&c, &pending, &kid, "2026-11-18").is_err());
    giving::approve_gift(&c, &pending, &head, "2026-11-18").unwrap();
    assert_eq!(inventory::on_hand(&c, &candles).unwrap(), 106.0);
    // Reserve stock wasn't touched by a surplus gift.
    assert_eq!(giving::giving(&c, "2026-11-18").unwrap().reserve.iter().find(|x| x.product_id == candles).unwrap().givable, 6.0);
    // Now only 5 more are above the floor.
    assert!(giving::log_gift(&c, &gift("surplus", 6.0, Some(&head)), "2026-11-18").is_err());

    // The reserve, from reserve lots only. Every gift needs approval (user, 2026-11-20): unapproved, it waits.
    let r = giving::log_gift(&c, &gift("reserve", 6.0, None), "2026-11-18").unwrap();
    assert_eq!(inventory::on_hand(&c, &candles).unwrap(), 106.0, "waiting: stock untouched");
    giving::approve_gift(&c, &r, &head, "2026-11-18").unwrap();
    assert_eq!(inventory::on_hand(&c, &candles).unwrap(), 100.0);
    // Skills and money, approved as they are logged.
    giving::log_gift(&c, &GiftInput { kind: "skill".into(), given_on: "2026-11-18".into(), recipient: "Parish".into(), hours: Some(3.0),
        description: Some("Canning lesson".into()), approved_by: Some(head.clone()), ..Default::default() }, "2026-11-18").unwrap();
    giving::log_gift(&c, &GiftInput { kind: "money".into(), given_on: "2026-11-18".into(), recipient: "Food bank".into(), amount_usd: Some(40.0),
        approved_by: Some(head.clone()), ..Default::default() }, "2026-11-18").unwrap();
    let h = giving::giving(&c, "2026-11-18").unwrap().history;
    assert!(h.iter().any(|x| x.what == "3 hours: Canning lesson"));
    assert!(h.iter().any(|x| x.what == "$40.00"));
    assert!(h.iter().any(|x| x.what.starts_with("20 ") && x.approved_by.as_deref() == Some("Parent")));
    // Donations are recorded as donations, linked to their gift.
    let linked: i64 = c.query_row("SELECT count(*) FROM stock_reduction WHERE reason = 'donated' AND gift_id IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert!(linked >= 2);
}

#[test]
fn stock_targets_carry_a_ten_percent_giving_reserve() {
    let (_d, c) = fresh();
    household::save(&c, None, &PersonInput { name: "Adult".into(), ..Default::default() }, "2026-11-18").unwrap();
    // A critical medicine at 7 a week: 14 days needs 14; the reserve adds 1.4.
    let p = product(&c, "Allergy tablets", MEDICINE, |p| {
        p.critical = true;
        p.burn_rate_estimate = Some(7.0);
    });
    lot(&c, &p, 10.0, None, None);
    lot(&c, &p, 1.0, None, Some("giving_reserve"));
    let r = readiness::compute(&c, "2026-11-18").unwrap();
    let t = r.targets.iter().find(|t| t.name == "Allergy tablets").unwrap();
    assert!((t.need - 14.0).abs() < 1e-9 && (t.reserve - 1.4).abs() < 1e-9, "{t:?}");
    assert_eq!((t.have, t.reserve_have), (10.0, 1.0));
    assert!((t.gap - 4.4).abs() < 1e-9);
}

#[test]
fn giving_is_one_action_stock_gift_and_the_help_log_together() {
    let (_d, c) = fresh();
    let water = product(&c, "Water jug", "ca000000-0000-4000-8000-000000000001", |_| {});
    lot(&c, &water, 10.0, None, None);
    let ruth = crate::people::save(&c, None, &crate::people::ContactInput { name: "Ruth".into(), circle_id: "c0000000-0000-4000-8000-000000000003".into(), consent: true, ..Default::default() }).unwrap();
    let head = household::save(&c, None, &PersonInput { name: "Jacob".into(), head_of_household: true, ..Default::default() }, "2026-11-20").unwrap();
    let kid = household::save(&c, None, &PersonInput { name: "Felix".into(), ..Default::default() }, "2026-11-20").unwrap();
    let by = Some(head.clone());

    // Every gift needs a head of household's approval, given in the same window.
    let give = |q: f64, approver: Option<String>| giving::GiveInput { product_id: water.clone(), quantity: q, on: "2026-11-20".into(), person_id: Some(ruth.clone()), approved_by: approver, ..Default::default() };
    assert!(giving::give_from_stock(&c, &give(2.0, None)).is_err(), "no approval: not given");
    assert!(giving::give_from_stock(&c, &give(2.0, Some(kid))).is_err(), "only a head of household approves");
    // From the Take window: 2 jugs to Ruth, a contact, approved by Jacob.
    let msg = giving::give_from_stock(&c, &give(2.0, by.clone())).unwrap();
    assert_eq!(msg, "Gave 2 each of Water jug to Ruth.");
    let on_hand: f64 = c.query_row("SELECT sum(on_hand) FROM lot_on_hand WHERE product_id = ?1", [&water], |r| r.get(0)).unwrap();
    assert_eq!(on_hand, 8.0);
    let help: (String, String) = c.query_row("SELECT direction, what FROM help_log WHERE person_id = ?1", [&ruth], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(help, ("given".to_string(), "2 each of Water jug".to_string()));

    // A typed name, saved as a new contact on the way.
    giving::give_from_stock(&c, &giving::GiveInput {
        product_id: water.clone(), quantity: 1.0, on: "2026-11-20".into(), recipient: "Family at the door".into(),
        save_contact_circle: Some("c0000000-0000-4000-8000-000000000004".into()), approved_by: by.clone(), ..Default::default()
    }).unwrap();
    let saved: i64 = c.query_row("SELECT count(*) FROM person WHERE name = 'Family at the door'", [], |r| r.get(0)).unwrap();
    assert_eq!(saved, 1);
    // A typed name without saving: no new contact, still given.
    giving::give_from_stock(&c, &giving::GiveInput { product_id: water.clone(), quantity: 1.0, on: "2026-11-20".into(), recipient: "A shelter".into(), approved_by: by.clone(), ..Default::default() }).unwrap();
    assert!(giving::give_from_stock(&c, &giving::GiveInput { product_id: water, quantity: 1.0, on: "2026-11-20".into(), approved_by: by.clone(), ..Default::default() }).is_err(), "who?");

    // A gift on the Giving screen to a contact logs the help too (skills: with hours).
    giving::log_gift(&c, &GiftInput { kind: "skill".into(), given_on: "2026-11-20".into(), person_id: Some(ruth.clone()), hours: Some(2.0), description: Some("Canning lesson".into()), approved_by: by, ..Default::default() }, "2026-11-20").unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM help_log WHERE person_id = ?1 AND hours = 2", [&ruth], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let rec: String = c.query_row("SELECT recipient FROM gift WHERE person_id = ?1", [&ruth], |r| r.get(0)).unwrap();
    assert_eq!(rec, "Ruth");
}

/// Audit E1 (author, 2026-12-11: Fix): food is eaten through Inventory › Meals, not a task; "meal" is no
/// longer a task kind.
#[test]
fn a_task_cannot_use_up_food() {
    let (_d, c) = fresh();
    let rice = product(&c, "Rice", "ca000000-0000-4000-8000-000000000001", |_| {});
    lot(&c, &rice, 4.0, None, None);
    let line = LineInput { product_id: rice.clone(), mode: "consume".into(), planned: 1.0, ..Default::default() };
    let e = tasks::save_task(&c, None, &TaskInput { name: "Rice night".into(), kind: "routine".into(), lines: vec![line.clone()], ..Default::default() }, "2026-12-11").unwrap_err();
    assert!(e.to_string().contains("Inventory › Meals"), "{e}");
    assert!(tasks::save_task(&c, None, &TaskInput { name: "Rice night".into(), kind: "meal".into(), ..Default::default() }, "2026-12-11").is_err());
    assert_eq!(inventory::on_hand(&c, &rice).unwrap(), 4.0);
}
