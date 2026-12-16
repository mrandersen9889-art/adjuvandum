use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use time::macros::date;

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

const TODAY: &str = "2026-11-17";

fn person(c: &Connection, name: &str) -> String {
    household::save(c, None, &PersonInput { name: name.into(), ..Default::default() }, TODAY).unwrap()
}

#[test]
fn a_need_on_a_single_pathway_is_flagged() {
    let (_d, c) = fresh();
    let r = readiness::compute(&c, TODAY).unwrap();
    // Nothing yet: every need has no pathway.
    let water = |c: &Connection| pathways(c, &readiness::compute(c, TODAY).unwrap()).unwrap().into_iter().find(|n| n.need == "water").unwrap();
    assert!(pathways(&c, &r).unwrap().iter().all(|n| n.state == "none" && n.flagged));

    // City water only: grid only, flagged.
    save_pathway(&c, None, &PathwayInput { need: "water".into(), kind: "grid".into(), name: "City water".into(), notes: None }).unwrap();
    let w = water(&c);
    assert_eq!((w.state.as_str(), w.flagged, w.score), ("grid_only", true, 0));

    // Add a rain barrel: one independent pathway. Still flagged: a single pathway.
    save_pathway(&c, None, &PathwayInput { need: "water".into(), kind: "produced".into(), name: "Rain barrel".into(), notes: None }).unwrap();
    let w = water(&c);
    assert_eq!((w.state.as_str(), w.flagged, w.score), ("single", true, 33));

    // A household member who can purify water at Practiced: a second, independent pathway.
    let p = person(&c, "Adult");
    save_person_skill(&c, &PersonSkillInput { person_id: p.clone(), skill: "Water purification".into(), level: 2, ..Default::default() }).unwrap();
    let w = water(&c);
    assert_eq!((w.state.as_str(), w.flagged, w.score), ("two", false, 67));
    assert!(w.pathways.iter().any(|x| x.kind == "skill" && x.name.contains("Adult")));

    // Merely aware of a skill doesn't count as a pathway.
    save_person_skill(&c, &PersonSkillInput { person_id: p, skill: "Water purification".into(), level: 1, ..Default::default() }).unwrap();
    assert_eq!(water(&c).state, "single");

    // The dashboard lists the single pathway as an action.
    let d = dashboard(&c, TODAY).unwrap();
    let all = actions(&c, &d.readiness, &d.needs, TODAY).unwrap();
    assert!(all.iter().any(|a| a.title == "Water: a single pathway"));
}

#[test]
fn goals_pace_evenly_and_spread_what_remains() {
    // Jan 1 to Dec 31 is 364 days; on July 2 (182 days) the even pace is 50%.
    let res = [Resource { resource: "money".into(), amount: 600.0, unit: "$".into(), spent: None }, Resource { resource: "labor".into(), amount: 40.0, unit: "hours".into(), spent: None }];
    let (expected, behind, overdue, monthly) = pace(date!(2026 - 01 - 01), date!(2026 - 12 - 31), date!(2026 - 07 - 02), 30.0, &res);
    assert!((expected - 50.0).abs() < 1e-9);
    assert!(behind, "30% done when 50% was expected is more than 10 points behind");
    assert!(!overdue);
    // 70% of $600 = $420 left over 182 days = 5.98 months: about $70.24 a month.
    let money = &monthly[0];
    assert!((money.per_month - 420.0 / (182.0 / 30.4375)).abs() < 1e-9);
    // 45% done is within 10 points: on pace.
    assert!(!pace(date!(2026 - 01 - 01), date!(2026 - 12 - 31), date!(2026 - 07 - 02), 45.0, &res).1);
}

#[test]
fn goals_list_newest_first_once_each_and_check_resources() {
    let (_d, c) = fresh();
    let g = |title: &str, tier: i64| GoalInput { title: title.into(), maslow_tier: Some(tier), target_date: "2027-06-01".into(), ..Default::default() };
    save_goal(&c, None, &g("Learn guitar", 5), TODAY).unwrap();
    save_goal(&c, None, &g("Two weeks of water", 1), TODAY).unwrap();
    save_goal(&c, None, &g("Add a rain barrel", 1), TODAY).unwrap();
    // Newest entry first; entries made the same day, alphabetical (user request 2026-11-24).
    c.execute("UPDATE goal SET created_at = '2026-01-01T00:00:00Z' WHERE title = 'Two weeks of water'", []).unwrap();
    let list = goals(&c, TODAY).unwrap();
    let titles: Vec<&str> = list.iter().map(|x| x.title.as_str()).collect();
    assert_eq!(titles, ["Add a rain barrel", "Learn guitar", "Two weeks of water"]);
    // One active goal per aim, whatever the case.
    assert!(save_goal(&c, None, &g("learn GUITAR ", 5), TODAY).is_err());
    let guitar = list[1].id.clone();
    assert!(save_goal(&c, Some(&guitar), &g("Learn guitar", 4), TODAY).is_ok(), "editing a goal keeps its own title");
    assert!(save_goal(&c, None, &GoalInput { resources: vec![Resource { resource: "gold".into(), amount: 1.0, unit: "oz".into(), spent: None }], ..g("X", 1) }, TODAY).is_err());
    assert!(save_goal(&c, None, &GoalInput { title: " ".into(), ..g("X", 1) }, TODAY).is_err());
}

#[test]
fn certifications_warn_before_they_expire() {
    let (_d, c) = fresh();
    let p = person(&c, "Adult");
    let cert = |kind: &str, exp: Option<&str>| CertInput { person_id: p.clone(), kind: kind.into(), expires_on: exp.map(String::from), ..Default::default() };
    save_cert(&c, None, &cert("cpr", Some("2026-12-31"))).unwrap(); // 44 days: expiring
    save_cert(&c, None, &cert("first_aid", Some("2026-10-01"))).unwrap(); // expired
    save_cert(&c, None, &cert("ham", None)).unwrap(); // no expiry
    let list = certifications(&c, TODAY).unwrap();
    let state = |n: &str| list.iter().find(|x| x.name == n).unwrap().state.clone();
    assert_eq!(state("CPR"), "expiring");
    assert_eq!(state("First aid"), "expired");
    assert_eq!(state("Ham radio license"), "no_expiry");
    let r = readiness::compute(&c, TODAY).unwrap();
    let a = actions(&c, &r, &[], TODAY).unwrap();
    assert!(a.iter().any(|x| x.title == "Renew Adult's CPR"));
    assert!(a.iter().any(|x| x.title == "Adult's First aid has expired"));
}

#[test]
fn outside_dependencies_start_with_the_spec_list_and_removal_is_kept() {
    let (_d, c) = fresh();
    let list = dependencies(&c).unwrap();
    assert_eq!(list.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Grid power", "Pharmacy", "Groceries", "Fuel delivery", "Internet", "Employer", "Neighbors"]);
    let grid = &list[0];
    save_dependency(&c, Some(&grid.id), &DependencyInput { name: grid.name.clone(), risk: Some("high".into()), ..Default::default() }).unwrap();
    let r = readiness::compute(&c, TODAY).unwrap();
    assert!(actions(&c, &r, &[], TODAY).unwrap().iter().any(|a| a.title == "Grid power: high risk, no backup"));
    // Removing it (via negativa) keeps it on record, listed last, and clears the action.
    save_dependency(&c, Some(&grid.id), &DependencyInput { name: grid.name.clone(), risk: Some("high".into()), removed_on: Some(TODAY.into()), ..Default::default() }).unwrap();
    let list = dependencies(&c).unwrap();
    assert_eq!(list.last().unwrap().removed_on.as_deref(), Some(TODAY));
    assert!(!actions(&c, &r, &[], TODAY).unwrap().iter().any(|a| a.title.starts_with("Grid power")));
}

#[test]
fn actions_rank_by_leverage_and_the_dashboard_shows_seven() {
    let (_d, c) = fresh();
    person(&c, "No details yet");
    let d = dashboard(&c, TODAY).unwrap();
    assert!(d.actions.len() <= 7);
    assert!(d.actions.windows(2).all(|w| w[0].leverage >= w[1].leverage));
    // An empty profile is the first thing to fix: nothing can be scored without it.
    assert_eq!(d.actions[0].title, "Finish household profiles");
    // Then the six needs with no pathway: exactly seven, none left over.
    assert_eq!(d.actions.iter().filter(|a| a.title.ends_with(": no pathway")).count(), 6);
    assert_eq!(d.more_actions, 0);
}

#[test]
fn settings_accept_only_ladder_rungs() {
    let (_d, c) = fresh();
    assert_eq!(settings(&c).unwrap().target_rung_days, 14);
    save_settings(&c, &Settings { purpose: Some("Keep our family fed, warm and generous.".into()), target_rung_days: 90, checkin_days: 0 }).unwrap();
    let s = settings(&c).unwrap();
    assert_eq!((s.purpose.as_deref(), s.target_rung_days), (Some("Keep our family fed, warm and generous."), 90));
    assert!(save_settings(&c, &Settings { purpose: None, target_rung_days: 30, checkin_days: 0 }).is_err());
}

#[test]
fn item_actions_name_the_products_to_open() {
    use crate::inventory::{self, LotInput, ProductInput};
    const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";
    let (_d, c) = fresh();
    let mk = |name: &str, critical: bool| {
        let p = inventory::create_product(&c, &ProductInput { name: name.into(), category_id: MEDICINE.into(), critical, ..Default::default() }).unwrap();
        inventory::add_lots(&c, &p, &LotInput { quantity: 1.0, acquired_on: TODAY.into(), ..Default::default() }, &[]).unwrap();
        p
    };
    // Nothing critical yet: the action offers the lifeline's items, to mark critical.
    let bandages = mk("Bandages", false);
    let health = |c: &Connection| {
        let d = dashboard(c, TODAY).unwrap();
        actions(c, &d.readiness, &d.needs, TODAY).unwrap().into_iter().filter(|a| a.title.starts_with("Health and Medical:")).collect::<Vec<_>>()
    };
    let a = health(&c);
    let mark = a.iter().find(|a| a.title.ends_with("mark what's critical")).expect("mark-critical action");
    assert_eq!(mark.focus.as_deref(), Some("critical"));
    assert_eq!(mark.products.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [bandages.as_str()]);

    // A critical item without a use rate: the action opens it at the use rate.
    let insulin = mk("Insulin", true);
    let a = health(&c);
    let rate = a.iter().find(|a| a.title.ends_with("set use per week for critical items")).expect("use-rate action");
    assert_eq!(rate.focus.as_deref(), Some("use_rate"));
    assert_eq!(rate.products.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect::<Vec<_>>(), [(insulin.as_str(), "Insulin")]);

    // A critical item with a single unit: "No spare" opens that product.
    let d = dashboard(&c, TODAY).unwrap();
    let all = actions(&c, &d.readiness, &d.needs, TODAY).unwrap();
    let spare = all.iter().find(|a| a.title == "No spare: Insulin").unwrap();
    assert_eq!(spare.products[0].id, insulin);
}

#[test]
fn a_goal_can_belong_to_several_people() {
    let (_d, c) = fresh();
    let a = person(&c, "Adult");
    let b = person(&c, "Teen");
    let g = GoalInput { title: "CPR for both".into(), target_date: "2027-03-01".into(), person_ids: vec![a.clone(), b.clone()], ..Default::default() };
    let id = save_goal(&c, None, &g, TODAY).unwrap();
    let got = goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == id).unwrap();
    assert_eq!(got.person_ids, [a.clone(), b]);
    assert_eq!(got.people, ["Adult", "Teen"]);

    // None chosen: the whole household.
    let id2 = save_goal(&c, None, &GoalInput { title: "Water".into(), target_date: "2027-03-01".into(), ..Default::default() }, TODAY).unwrap();
    assert!(goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == id2).unwrap().people.is_empty());

    // An unknown person is refused.
    let bad = GoalInput { person_ids: vec!["nobody".into()], ..g };
    assert!(save_goal(&c, None, &bad, TODAY).is_err());
}

#[test]
fn goal_check_ins_follow_one_household_rhythm_from_each_start_date() {
    // Every two weeks from Jan 31: Feb 14, Feb 28, ... Monthly: Feb 28 (shorter month), Mar 31.
    assert_eq!(checkin_schedule(date!(2026 - 01 - 31), date!(2026 - 02 - 13), 14), (None, date!(2026 - 02 - 14)));
    assert_eq!(checkin_schedule(date!(2026 - 01 - 31), date!(2026 - 03 - 01), 14), (Some(date!(2026 - 02 - 28)), date!(2026 - 03 - 14)));
    assert_eq!(checkin_schedule(date!(2026 - 01 - 31), date!(2026 - 03 - 01), 30), (Some(date!(2026 - 02 - 28)), date!(2026 - 03 - 31)));

    let (_d, c) = fresh();
    assert_eq!(settings(&c).unwrap().checkin_days, 14, "every two weeks unless the household chooses monthly");
    let g = GoalInput { title: "Two weeks of water".into(), maslow_tier: Some(1), start_date: Some("2026-11-01".into()), target_date: "2027-02-01".into(), ..Default::default() };
    let id = save_goal(&c, None, &g, "2026-11-01").unwrap();
    let get = |today: &str| goals(&c, today).unwrap().into_iter().find(|x| x.id == id).unwrap();
    // Nov 1 + 14 = Nov 15: not due on Nov 14, due on Nov 15.
    assert_eq!((get("2026-11-14").checkin_due, get("2026-11-14").next_checkin.as_deref()), (false, Some("2026-11-15")));
    assert!(get("2026-11-15").checkin_due);
    check_in(&c, &id, "2026-11-16").unwrap();
    let after = get("2026-11-16");
    assert_eq!((after.checkin_due, after.last_checkin.as_deref(), after.next_checkin.as_deref()), (false, Some("2026-11-16"), Some("2026-11-29")));
    assert!(get("2026-11-29").checkin_due, "the next date brings the next check-in");

    // Monthly instead: Dec 1 is the first date.
    save_settings(&c, &Settings { target_rung_days: 14, checkin_days: 30, ..Default::default() }).unwrap();
    assert_eq!(get("2026-11-29").next_checkin.as_deref(), Some("2026-12-01"));
    assert!(!get("2026-11-29").checkin_due, "checked in since the last monthly date (none yet)");
    // Any other rhythm is refused; 0 (not sent) keeps the saved one.
    assert!(save_settings(&c, &Settings { target_rung_days: 14, checkin_days: 7, ..Default::default() }).is_err());
    save_settings(&c, &Settings { target_rung_days: 14, ..Default::default() }).unwrap();
    assert_eq!(settings(&c).unwrap().checkin_days, 30);
}

#[test]
fn a_stock_goal_counts_its_progress_from_inventory() {
    let (_d, c) = fresh();
    let p = crate::inventory::create_product(
        &c,
        &crate::inventory::ProductInput { name: "Water jug".into(), category_id: "ca000000-0000-4000-8000-000000000003".into(), unit: Some("jug".into()), ..Default::default() },
    )
    .unwrap();
    let l = crate::inventory::LotInput { quantity: 5.0, acquired_on: "2026-11-01".into(), ..Default::default() };
    crate::inventory::add_lots(&c, &p, &l, &[]).unwrap();
    let g = GoalInput {
        title: "Twenty jugs of water".into(),
        kind: Some("stock".into()),
        target_date: "2027-03-01".into(),
        target_amount: Some(20.0),
        target_unit: Some("jug".into()),
        measure: Some(format!("product:{p}")),
        progress_pct: Some(90.0),
        why: Some("  ".into()),
        anti_vision: Some("Thirst by day 3.".into()),
        ..Default::default()
    };
    let id = save_goal(&c, None, &g, TODAY).unwrap();
    let got = goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == id).unwrap();
    assert!(got.auto_progress);
    assert_eq!((got.progress_pct, got.on_hand, got.measure_unit.as_deref()), (25.0, Some(5.0), Some("jug")), "5 of 20 on hand, not the 90% typed");
    assert_eq!((got.why, got.anti_vision.as_deref()), (None, Some("Thirst by day 3.")), "a blank why is saved as none");
    // Any other kind of goal keeps the progress typed in.
    let id2 = save_goal(&c, None, &GoalInput { kind: Some("skill".into()), title: "Water jugs, by hand".into(), ..g.clone() }, TODAY).unwrap();
    let got2 = goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == id2).unwrap();
    assert_eq!((got2.auto_progress, got2.progress_pct), (false, 90.0));
    // A bad measure is refused.
    assert!(save_goal(&c, None, &GoalInput { measure: Some("shelf".into()), ..g }, TODAY).is_err());
    // Measure choices list the stock targets first, then items.
    let ch = measure_choices(&c, TODAY).unwrap();
    assert!(ch.iter().any(|m| m.key == format!("product:{p}") && m.on_hand == 5.0));
}

#[test]
fn smart_is_advisory_and_capacity_flags_stretch_goals() {
    let (_d, c) = fresh();
    let money = |n: f64| vec![Resource { resource: "money".into(), amount: n, unit: "$".into(), spent: None }];
    // $1,200 over about 4 months: roughly $300 a month.
    let g = GoalInput { title: "Rain barrel and gutter diverter".into(), start_date: Some(TODAY.into()), target_date: "2027-03-17".into(), resources: money(1200.0), lifeline: Some("water".into()), ..Default::default() };
    let id = save_goal(&c, None, &g, TODAY).unwrap();
    let vague = save_goal(&c, None, &GoalInput { title: "Water".into(), target_date: "2027-03-17".into(), ..Default::default() }, TODAY).unwrap();
    let get = |id: &str| goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == id).unwrap();
    let letters = |g: &Goal| g.smart.iter().map(|s| (s.letter.clone(), s.ok)).collect::<Vec<_>>();
    // No capacity yet: Achievable can't be checked; no target amount: not Measurable. It saved anyway.
    assert_eq!(letters(&get(&id)), vec![("S".into(), true), ("M".into(), false), ("A".into(), false), ("R".into(), true), ("T".into(), true)]);
    assert!(!get(&vague).smart[0].ok, "one word is not specific");
    assert!(!get(&id).stretch);

    save_capacity(&c, Some(500.0), Some(10.0)).unwrap();
    let cap = capacity(&c, TODAY).unwrap();
    assert_eq!(cap.money, Some(500.0));
    assert!(cap.ask_money > 250.0 && cap.ask_money < 350.0, "{}", cap.ask_money);
    assert!(get(&id).smart[2].ok && !get(&id).stretch, "fits $500 a month");

    save_capacity(&c, Some(100.0), None).unwrap();
    assert!(get(&id).stretch && !get(&id).smart[2].ok, "more than $100 a month: stretch");
    assert!(!get(&vague).stretch, "a goal asking no money isn't the stretch");
    assert_eq!(capacity(&c, TODAY).unwrap().hours, None, "a blank clears the line");
    assert!(save_capacity(&c, Some(-1.0), None).is_err());
}

#[test]
fn goals_underway_earn_credit_only_on_pace() {
    let (_d, c) = fresh();
    // Started today with a year to go: on pace at any progress. Started long ago and due soon at 10%: behind.
    let on = GoalInput { title: "Hand-crank radio".into(), lifeline: Some("communications".into()), target_date: "2027-12-01".into(), progress_pct: Some(40.0), ..Default::default() };
    let late = GoalInput { title: "Rain barrel".into(), lifeline: Some("food_water_shelter".into()), start_date: Some("2025-01-01".into()), target_date: "2027-01-01".into(), progress_pct: Some(10.0), ..Default::default() };
    save_goal(&c, None, &on, TODAY).unwrap();
    save_goal(&c, None, &late, TODAY).unwrap();
    let list = underway(&c, TODAY).unwrap();
    let radio = find_underway(&list, "hand-crank RADIO", None).unwrap();
    assert_eq!((radio.state.as_str(), radio.credit), ("on_pace", 0.4));
    assert!(radio.label.starts_with("Goal underway: 40% done, entered "));
    let barrel = find_underway(&list, "Rain barrel", None).unwrap();
    assert_eq!((barrel.state.as_str(), barrel.credit), ("behind", 0.0));
    let by = underway_by_lifeline(&list);
    assert_eq!(by["communications"].title, "Hand-crank radio");
}

/// Readiness › Who goes? (author, 2026-12-01): the starting errands, a goer and a different backup,
/// and the Focal points report names the errands with no one to go.
#[test]
fn who_goes_names_a_goer_and_a_different_backup_and_the_report_flags_the_rest() {
    let (_d, c) = fresh();
    let list = errands(&c).unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0].name, "Report the outage (power, water or gas) to the utility");
    assert!(list.iter().all(|e| e.goer.is_none()));
    let f = crate::reports::build::build(&c, "focal", TODAY).unwrap();
    assert!(f.exceptions.iter().any(|e| e.starts_with("No one is named to go for 5 of 5 errands")), "{:?}", f.exceptions);
    assert!(f.sources.iter().any(|s| s.contains("volunteer's dilemma")));

    let first = &list[0];
    let same = ErrandInput { name: first.name.clone(), goer: Some("John".into()), backup: Some(" john ".into()), ..Default::default() };
    assert!(save_errand(&c, Some(&first.id), &same).is_err(), "the backup is someone else");
    save_errand(&c, Some(&first.id), &ErrandInput { name: first.name.clone(), goer: Some(" John ".into()), backup: Some("Mary".into()), ..Default::default() }).unwrap();
    let e = &errands(&c).unwrap()[0];
    assert_eq!((e.goer.as_deref(), e.backup.as_deref()), (Some("John"), Some("Mary")));

    // A new errand goes last; an empty name is refused; a removed one is gone.
    assert!(save_errand(&c, None, &ErrandInput { name: "  ".into(), ..Default::default() }).is_err());
    let id = save_errand(&c, None, &ErrandInput { name: "Shut the street's gas main if it leaks".into(), goer: Some("Tom Jones".into()), ..Default::default() }).unwrap();
    assert_eq!(errands(&c).unwrap().last().unwrap().id, id);
    delete_errand(&c, &list[1].id).unwrap();
    assert_eq!(errands(&c).unwrap().len(), 5);
    let f = crate::reports::build::build(&c, "focal", TODAY).unwrap();
    assert!(f.exceptions.iter().any(|e| e.starts_with("No one is named to go for 3 of 5 errands")), "{:?}", f.exceptions);
    let who = f.sections.iter().find(|s| s.title == "Who goes?").unwrap().table.as_ref().unwrap();
    assert_eq!(who.rows[0], ["Report the outage (power, water or gas) to the utility", "John", "Mary"]);
}
