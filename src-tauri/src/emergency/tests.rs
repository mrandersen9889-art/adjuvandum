use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{create_entry, LotInput, ProductInput};
use serde_json::json;

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn adult(name: &str, sex: &str, lb: f64) -> PersonInput {
    PersonInput {
        name: name.into(),
        birth_date: Some("1990-03-01".into()),
        sex: Some(sex.into()),
        height_feet: Some(5.0),
        height_inches: Some(8.0),
        weight_lb: Some(lb),
        activity_level: Some("low_active".into()),
        ..Default::default()
    }
}

fn food(c: &Connection, name: &str, servings: f64, kcal: f64, qty: f64) -> String {
    let p = ProductInput {
        name: name.into(),
        category_id: "ca000000-0000-4000-8000-000000000001".into(),
        subcategory_id: Some(crate::templates::subcategory_id(1, "Dry goods")),
        attributes: Some(json!({ "servings_per_container": servings, "calories": kcal })),
        ..Default::default()
    };
    let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    create_entry(c, &p, Some(&lot), &[]).unwrap()
}

const TODAY: &str = "2026-11-20";

#[test]
fn starting_plans_come_from_ready_gov_with_a_drill_each() {
    let (_d, c) = db();
    let p = plans(&c, TODAY).unwrap();
    let events: Vec<&str> = p.iter().map(|p| p.input.event.as_str()).collect();
    assert_eq!(events, ["tornado", "fire", "evacuation", "shelter_in_place", "winter_storm", "power_outage"]);
    assert!(p.iter().all(|p| !p.input.steps.is_empty()));
    // Opening again does not duplicate them.
    assert_eq!(plans(&c, TODAY).unwrap().len(), 6);
    let d = drills(&c, TODAY).unwrap();
    assert_eq!(d.len(), 6);
    // Fire: Ready.gov "twice each year"; the first drill is a month out.
    assert!(d.iter().all(|d| d.input.every_days == 182 && d.input.next_due == "2026-12-20" && !d.overdue));
    // A deleted plan stays deleted: defaults are written only once.
    delete_plan(&c, &p[0].id).unwrap();
    assert_eq!(plans(&c, TODAY).unwrap().len(), 5);
    assert_eq!(sources().len(), 7);
    // Each starting plan has both phases: when it hits, and afterward.
    assert!(plans(&c, TODAY).unwrap().iter().all(|p| !p.input.steps.is_empty() && !p.input.after_steps.is_empty()));
}

#[test]
fn plans_roles_comms_pickup_and_shutoffs_save() {
    let (_d, c) = db();
    let jacob = household::save(&c, None, &adult("Jacob", "male", 180.0), TODAY).unwrap();
    let kate = household::save(&c, None, &adult("Kaia", "female", 140.0), TODAY).unwrap();
    let id = save_plan(&c, None, &PlanInput { title: "Ice storm".into(), steps: vec![" Fill the bathtub ".into(), "".into()], ..Default::default() }).unwrap();
    let p = plans(&c, TODAY).unwrap().into_iter().find(|p| p.id == id).unwrap();
    assert_eq!(p.input.event, "ice_storm");
    assert_eq!(p.input.steps, ["Fill the bathtub"]);
    assert!(save_plan(&c, None, &PlanInput::default()).is_err());

    save_role(&c, None, &RoleInput { plan_id: None, person_id: kate.clone(), duty: "children".into(), detail: None, lead: true }).unwrap();
    save_role(&c, None, &RoleInput { plan_id: Some(id.clone()), person_id: jacob.clone(), duty: "shutoffs".into(), detail: Some("Gas first".into()), lead: true }).unwrap();
    assert!(save_role(&c, None, &RoleInput { person_id: jacob.clone(), duty: "juggling".into(), ..Default::default() }).is_err());
    let r = roles(&c).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].duty_label, "Gets the children");

    let aunt = crate::people::save(&c, None, &crate::people::ContactInput { name: "Aunt Mary".into(), circle_id: "c0000000-0000-4000-8000-000000000002".into(), consent: true, ..Default::default() }).unwrap();
    save_comms(&c, &Comms { radio_channels: Some(" GMRS 20 ".into()), out_of_town_id: Some(aunt.clone()), calling_order: vec![aunt.clone(), jacob.clone(), aunt.clone()], ..Default::default() }).unwrap();
    let v = comms(&c).unwrap();
    assert_eq!(v.plan.radio_channels.as_deref(), Some("GMRS 20"));
    assert_eq!(v.out_of_town.unwrap().name, "Aunt Mary");
    // Jacob is in the household: the household has its own order, so he is left off this one.
    assert_eq!(v.calling_order.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Aunt Mary"]);

    save_pickup(&c, None, &PickupInput { child_id: jacob.clone(), place: "St. Cecilia School".into(), authorized: vec![kate.clone(), aunt], ..Default::default() }).unwrap();
    let k = pickups(&c).unwrap();
    assert_eq!(k[0].authorized_names, ["Kaia", "Aunt Mary"]);
    assert!(save_pickup(&c, None, &PickupInput { child_id: jacob, place: " ".into(), ..Default::default() }).is_err());

    // A shutoff tool linked to inventory with none on hand is flagged.
    let wrench = create_entry(
        &c,
        &ProductInput { name: "Gas shutoff wrench".into(), category_id: "ca000000-0000-4000-8000-000000000005".into(), ..Default::default() },
        None,
        &[],
    )
    .unwrap();
    save_shutoff(&c, None, &ShutoffInput { utility: "gas".into(), where_text: Some("Meter, east wall".into()), tool_product_id: Some(wrench), ..Default::default() }).unwrap();
    let s = shutoffs(&c).unwrap();
    assert_eq!(s[0].input.name, "Gas shutoff");
    assert_eq!(s[0].tool.as_deref(), Some("Gas shutoff wrench"));
    assert!(s[0].tool_missing);
    assert!(save_shutoff(&c, None, &ShutoffInput { utility: "steam".into(), ..Default::default() }).is_err());
}

#[test]
fn a_logged_drill_comes_due_again_and_overdue_drills_remind() {
    let (_d, c) = db();
    let d = drills(&c, TODAY).unwrap();
    let fire = d.iter().find(|d| d.input.name == "Home fire drill").unwrap();
    // Not yet due: no reminder.
    assert!(drill_reminders(&c, TODAY).unwrap().is_empty());
    // Two months on, every drill is overdue and in the digest.
    let later = "2027-01-20";
    let r = drill_reminders(&c, later).unwrap();
    assert_eq!(r.len(), 6);
    assert!(r.iter().all(|r| r.tier == "warning" && r.screen == "plans"));
    log_drill(&c, &DrillLogInput { drill_id: fire.id.clone(), minutes: Some(3.5), went_wrong: Some("Window screen stuck".into()), what_changes: Some("Free the screen".into()), ..Default::default() }, later).unwrap();
    let d = drills(&c, later).unwrap();
    let fire = d.iter().find(|d| d.input.name == "Home fire drill").unwrap();
    assert_eq!(fire.input.next_due, "2027-07-21");
    assert!(!fire.overdue);
    assert_eq!(fire.logs.len(), 1);
    assert!(fire.logs[0].done_at.contains('T'), "done_at keeps the time");
    assert_eq!(drill_reminders(&c, later).unwrap().len(), 5);
    assert!(log_drill(&c, &DrillLogInput { drill_id: fire.id.clone(), minutes: Some(-1.0), ..Default::default() }, later).is_err());
}

#[test]
fn an_emergency_escalates_warnings_and_ends_with_a_review() {
    let (_d, c) = db();
    drills(&c, TODAY).unwrap();
    let later = "2027-01-20";
    let before = crate::rhythm::all_reminders(&c, later).unwrap().0;
    assert!(before.iter().filter(|r| r.kind == "drill").all(|r| r.tier == "warning"));

    let st = start(&c, Some("power_outage"), "likely", later).unwrap();
    assert!(st.active && st.expected_days == 3 && st.rations == "normal");
    assert!(start(&c, None, "likely", later).is_err(), "only one at a time");
    let during = crate::rhythm::all_reminders(&c, later).unwrap().0;
    let drill = during.iter().find(|r| r.kind == "drill").unwrap();
    assert_eq!(drill.tier, "critical");
    assert_eq!(drill.max_snooze_days, 3);

    let ev = end(&c, &EndInput { what_happened: Some("Out 2 days".into()), why: None, what_changes: Some("More lamp oil".into()), ..Default::default() }, "2027-01-22").unwrap();
    let (kind, ended, changes): (String, String, String) =
        c.query_row("SELECT kind, ended_on, what_changes FROM stress_event WHERE id = ?1", [&ev], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!((kind.as_str(), ended.as_str(), changes.as_str()), ("outage", "2027-01-22", "More lamp oil"));
    assert!(!state(&c).unwrap().active);
    let after = crate::rhythm::all_reminders(&c, later).unwrap().0;
    assert!(after.iter().filter(|r| r.kind == "drill").all(|r| r.tier == "warning"));
    assert!(end(&c, &EndInput::default(), later).is_err());
}

#[test]
fn rations_are_suggested_from_food_days_and_pace_and_confirmed_by_the_household() {
    let (_d, c) = db();
    household::save(&c, None, &adult("Jacob", "male", 180.0), TODAY).unwrap();
    household::save(&c, None, &adult("Kaia", "female", 140.0), TODAY).unwrap();
    // Rice: 2 bags × 50 servings × 160 kcal = 16,000 kcal.
    let rice = food(&c, "Rice", 50.0, 160.0, 2.0);

    // Not in an emergency: figures, no suggestion.
    let r = rations(&c, TODAY).unwrap();
    assert!(r.suggestion.is_none());
    assert_eq!(r.people.len(), 2);
    let need = r.need_kcal_day;
    assert!(need > 3500.0 && need < 6000.0, "two adults: {need}");
    let normal = r.food_days.unwrap();
    assert!((normal - (16000.0 / need * 10.0).round() / 10.0).abs() < 0.11);
    assert!(set_rations(&c, "reduced").is_err(), "needs an emergency");

    // A two-week outage: rice lasts about 3-4 days, so reduced rations are suggested.
    start(&c, Some("power_outage"), "long", TODAY).unwrap();
    let r = rations(&c, TODAY).unwrap();
    assert!(r.shelf_stable_only);
    assert_eq!((r.day, r.expected_days, r.remaining_days), (1, 14, 14));
    let s = r.suggestion.unwrap();
    assert_eq!(s.to, "reduced");
    assert!(s.why.contains("2/3 rations"));
    assert!(r.notes[0].contains("never rationed"));
    // Each person's portion at 2/3.
    for p in &r.people {
        assert!((p.reduced_kcal - p.normal_kcal * REDUCED_RATION).abs() <= 1.0);
    }

    // The household confirms; the suggestion is gone and the plan is 2/3.
    set_rations(&c, "reduced").unwrap();
    let r = rations(&c, TODAY).unwrap();
    assert_eq!(r.level, "reduced");
    assert!(r.suggestion.is_none());
    assert_eq!(r.plan_kcal_day, (need * REDUCED_RATION).round());

    // Eating a whole bag on day 1 (8,000 kcal) is faster than plan: the pace is named.
    crate::inventory::reduce(&c, &rice, 1.0, "used", TODAY, None, None).unwrap();
    let r = rations(&c, TODAY).unwrap();
    assert_eq!(r.actual_kcal_day, Some(8000.0));
    assert!(r.pace_days.is_some());
    assert!(r.notes.iter().any(|n| n.contains("faster than plan")));
}

#[test]
fn the_test_run_walks_through_the_plan_and_names_its_gaps() {
    let (_d, c) = db();
    let w = walk(&c, "tornado", TODAY).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].title, "Tornado");
    assert!(w[0].gaps.iter().any(|g| g.contains("shelter spot")));
    assert!(w[0].gaps.iter().any(|g| g.contains("No roles")));
    assert!(w[0].gaps.iter().any(|g| g.contains("out-of-town")));
    // Hazmat is answered by two plans.
    assert_eq!(walk(&c, "hazmat", TODAY).unwrap().len(), 2);
    // Filling the shelter spot clears that gap.
    let p = plans(&c, TODAY).unwrap().into_iter().find(|p| p.input.event == "tornado").unwrap();
    save_plan(&c, Some(&p.id), &PlanInput { shelter_spot: Some("Basement, under the stairs".into()), ..p.input.clone() }).unwrap();
    let w = walk(&c, "tornado", TODAY).unwrap();
    assert!(!w[0].gaps.iter().any(|g| g.contains("shelter spot")));
}

#[test]
fn a_tornado_hits_first_and_the_day_count_starts_when_it_has_passed() {
    let (_d, c) = db();
    household::save(&c, None, &adult("Jacob", "male", 180.0), TODAY).unwrap();
    food(&c, "Rice", 50.0, 160.0, 2.0);
    // A tornado: minutes, then the aftermath. Its lengths count only the aftermath.
    let st = start(&c, Some("tornado"), "likely", TODAY).unwrap();
    assert_eq!(st.phase, "hits");
    assert!(st.impact.as_deref().unwrap().contains("Under 10 minutes"));
    assert!(st.aftermath_on.is_none());
    let r = rations(&c, TODAY).unwrap();
    assert_eq!((r.day, r.remaining_days), (0, 7));
    // It has passed the next day: day 1 of 7 is that day.
    let st = passed(&c, "2026-11-21").unwrap();
    assert_eq!((st.phase.as_str(), st.aftermath_on.as_deref()), ("aftermath", Some("2026-11-21")));
    assert!(passed(&c, "2026-11-21").is_err(), "only once");
    let r = rations(&c, "2026-11-22").unwrap();
    assert_eq!((r.day, r.remaining_days), (2, 6));
    end(&c, &EndInput::default(), "2026-11-22").unwrap();

    // A slow-building event starts in the aftermath.
    let st = start(&c, Some("power_outage"), "likely", TODAY).unwrap();
    assert_eq!((st.phase.as_str(), st.aftermath_on.as_deref()), ("aftermath", Some(TODAY)));
    assert!(passed(&c, TODAY).is_err());
}

#[test]
fn plans_made_before_afterward_steps_get_them_once() {
    let (_d, c) = db();
    plans(&c, TODAY).unwrap();
    // As if made before 2026-11-20: no after steps, and not yet filled.
    c.execute("UPDATE emergency_plan SET after_steps = '[]'", []).unwrap();
    c.execute("DELETE FROM household_setting WHERE key = 'plan_after_steps_filled'", []).unwrap();
    let p = plans(&c, TODAY).unwrap();
    assert!(p.iter().all(|p| !p.input.after_steps.is_empty()));
    // A household that empties one on purpose keeps it empty.
    let t = p.iter().find(|p| p.input.event == "tornado").unwrap();
    save_plan(&c, Some(&t.id), &PlanInput { after_steps: vec![], ..t.input.clone() }).unwrap();
    let t = plans(&c, TODAY).unwrap().into_iter().find(|p| p.input.event == "tornado").unwrap();
    assert!(t.input.after_steps.is_empty());
    assert!(walk(&c, "tornado", TODAY).unwrap()[0].gaps.iter().any(|g| g.contains("Afterward")));
}

#[test]
fn an_evacuation_is_declared_with_its_own_lengths_and_starts_with_leaving() {
    let (_d, c) = db();
    let st = start(&c, Some(BUG_OUT), "7", TODAY).unwrap();
    assert_eq!((st.scenario_name.as_str(), st.expected_days, st.phase.as_str()), ("Evacuation (bug out)", 7, "hits"));
    assert!(st.impact.as_deref().unwrap().contains("grab list"));
    end(&c, &EndInput::default(), TODAY).unwrap();
    // An unknown length falls back to 3 days.
    assert_eq!(start(&c, Some(BUG_OUT), "likely", TODAY).unwrap().expected_days, 3);
}

#[test]
fn routes_succession_and_tiered_calling_with_a_tie_audit() {
    let (_d, c) = db();
    let jacob = household::save(&c, None, &adult("Jacob", "male", 170.0), TODAY).unwrap();
    let kaia = household::save(&c, None, &adult("Kaia", "female", 140.0), TODAY).unwrap();
    let contact = |name: &str, trust: Option<&str>| {
        crate::people::save(&c, None, &crate::people::ContactInput { name: name.into(), circle_id: "c0000000-0000-4000-8000-000000000003".into(), trust: trust.map(Into::into), ..Default::default() }).unwrap()
    };
    let aunt = contact("Aunt Rose", Some("yes"));
    let ruth = contact("Ruth", Some("likely"));
    let carl = contact("Carl", Some("no"));

    // Routes.
    let r = network::save_route(&c, None, &network::RouteInput { name: "North on 72nd".into(), goes_to: "meet_far".into(), mode: Some("foot".into()), miles: Some(1.5), ..Default::default() }).unwrap();
    assert!(network::save_route(&c, None, &network::RouteInput { name: "X".into(), goes_to: "moon".into(), ..Default::default() }).is_err());
    assert_eq!(network::routes(&c).unwrap()[0].goes_to_label, "Meeting point outside the neighborhood");
    network::delete_route(&c, &r).unwrap();
    assert!(network::routes(&c).unwrap().is_empty());

    // Succession: in order, each once; a contact may be in it.
    network::save_succession(&c, &[jacob.clone(), kaia.clone(), jacob.clone(), aunt.clone()]).unwrap();
    let s = network::succession(&c).unwrap();
    assert_eq!(s.iter().map(|x| (x.name.as_str(), x.household)).collect::<Vec<_>>(), [("Jacob", true), ("Kaia", true), ("Aunt Rose", false)]);

    // Tiered calling: on by default; household, then bridges, then the wider circles ("no" left out).
    save_comms(&c, &Comms { calling_order: vec![aunt.clone()], ..Default::default() }).unwrap();
    let k = network::calling(&c, TODAY).unwrap();
    assert!(k.on && k.warning.is_none(), "no warning when no emergency is on");
    let names = |t: usize| k.tiers[t].people.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(0), ["Jacob", "Kaia"]);
    assert_eq!(names(1), ["Aunt Rose"]);
    assert_eq!(names(2), ["Ruth"], "Carl ('no') is left out");
    assert!(network::set_reached(&c, &aunt, true, TODAY).is_err(), "only during an emergency");
    start(&c, Some("power_outage"), "likely", TODAY).unwrap();
    assert!(network::calling(&c, TODAY).unwrap().warning.is_some());
    network::set_reached(&c, &kaia, true, TODAY).unwrap();
    assert!(network::calling(&c, TODAY).unwrap().warning.is_some(), "reaching the household isn't an outside connection");
    let k = network::set_reached(&c, &aunt, true, TODAY).unwrap();
    assert!(k.outside_reached && k.warning.is_none());
    network::set_tiered_calling(&c, false).unwrap();
    network::set_reached(&c, &aunt, false, TODAY).unwrap();
    assert!(network::calling(&c, TODAY).unwrap().warning.is_none(), "off: no warning");

    // The review records which ties held, broke and are new.
    let ties = network::TieAudit { ties_held: vec![aunt.clone(), "gone".into()], ties_broke: vec![carl.clone(), aunt.clone()], ties_new: vec![ruth.clone()] };
    let ev = end(&c, &EndInput { what_happened: Some("Out 2 days".into()), ties, ..Default::default() }, TODAY).unwrap();
    let (held, broke, new): (String, String, String) =
        c.query_row("SELECT ties_held, ties_broke, ties_new FROM stress_event WHERE id = ?1", [&ev], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!(new, format!("[\"{ruth}\"]"));
    assert_eq!(broke, format!("[\"{carl}\",\"{aunt}\"]"), "an answer of 'broke' wins over 'held'");
    assert_eq!(held, "[]", "unknown ids dropped");
}

#[test]
fn the_app_reopens_in_the_mode_it_was_left_in() {
    let (_d, c) = db();
    assert!(!mode_on(&c).unwrap(), "off until switched on");
    start(&c, Some("power_outage"), "likely", "2026-11-23").unwrap();
    assert!(mode_on(&c).unwrap(), "declaring turns the mode on");
    set_mode(&c, false).unwrap();
    assert!(!mode_on(&c).unwrap(), "left off: reopens off, though the emergency is still declared");
    assert!(is_active(&c));
    // Ending it leaves the mode too.
    set_mode(&c, true).unwrap();
    end(&c, &EndInput { what_happened: Some("Power back".into()), ..Default::default() }, "2026-11-24").unwrap();
    assert!(!mode_on(&c).unwrap());
}

/// Walk-through F22, F23 (author, 2026-12-08): a household that already had its plans gets the winter storm and
/// power outage plans once; the two new duties are offered, and their gaps named.
#[test]
fn later_starting_plans_join_once_and_the_new_duties_have_gaps() {
    let (_d, c) = db();
    plans(&c, TODAY).unwrap();
    // As a household from before: the two new plans were never written.
    c.execute_batch("DELETE FROM drill WHERE plan_id IN (SELECT id FROM emergency_plan WHERE event IN ('winter_storm', 'power_outage'));
                     DELETE FROM emergency_plan WHERE event IN ('winter_storm', 'power_outage');
                     DELETE FROM household_setting WHERE key = 'plan_starters_2026_12';").unwrap();
    assert_eq!(plans(&c, TODAY).unwrap().len(), 6);
    let winter = plans(&c, TODAY).unwrap().into_iter().find(|p| p.input.event == "winter_storm").unwrap();
    delete_plan(&c, &winter.id).unwrap();
    c.execute("DELETE FROM household_setting WHERE key = 'plan_starters_2026_12'", []).unwrap();
    assert_eq!(plans(&c, TODAY).unwrap().len(), 5, "a plan deleted on purpose is not brought back");

    let gran = crate::household::save(&c, None, &PersonInput { name: "Ruth".into(), needs_care: true, ..adult("Ruth", "female", 140.0) }, TODAY).unwrap();
    let gaps = |c: &Connection| walk(c, "power_outage", TODAY).unwrap().into_iter().find(|w| w.title == "Extended power outage").unwrap().gaps;
    let g = gaps(&c);
    assert!(g.contains(&"No one keeps the heat and fuel.".to_string()) && g.contains(&"No one cares for the household member who needs care.".to_string()), "{g:?}");
    save_role(&c, None, &RoleInput { plan_id: None, person_id: gran.clone(), duty: "heat".into(), detail: None, lead: true }).unwrap();
    assert_eq!(roles(&c).unwrap()[0].duty_label, "Keeps the heat and fuel");
    assert!(!gaps(&c).iter().any(|x| x.contains("heat")));
}

/// "Protect the fuel for leaving" (author, 2026-12-10): on for leaving and for more than 3 days, off for short
/// hunker-downs, and the plan's own choice wins.
#[test]
fn protect_the_fuel_for_leaving() {
    use crate::emergency::{protect_default, protect_leaving_for};
    assert!(protect_default("evacuation", &[]).on);
    assert!(!protect_default("tornado", &[]).on);
    let (_d, c) = db();
    let p = protect_leaving_for(&c, "storm_x", 2, "2026-12-10").unwrap();
    assert!(!p.on && !p.own);
    assert!(protect_leaving_for(&c, "storm_x", 14, "2026-12-10").unwrap().on);
    // A plan that answers the scenario and switches it off: its choice wins, even at 30 days.
    save_plan(&c, None, &PlanInput { title: "Long storm".into(), scenarios: vec!["storm_x".into()], protect_leaving: Some(false), ..Default::default() }).unwrap();
    let p = protect_leaving_for(&c, "storm_x", 30, "2026-12-10").unwrap();
    assert!(!p.on && p.own && p.why.starts_with("Long storm"), "{p:?}");
    let plan = plans(&c, "2026-12-10").unwrap().into_iter().find(|p| p.input.title == "Long storm").unwrap();
    assert_eq!(plan.input.protect_leaving, Some(false));
}

/// Author, 2026-12-10: duties a plan needs that nobody holds yet have a home in Household; never forced.
#[test]
fn undesignated_roles_name_the_duty_and_the_plans() {
    let (_d, c) = db();
    let kid = household::save(&c, None, &PersonInput { name: "Felix".into(), birth_date: Some("2023-01-01".into()), sex: Some("male".into()), ..Default::default() }, TODAY).unwrap();
    let dad = household::save(&c, None, &adult("Jacob", "male", 180.0), TODAY).unwrap();
    let u = crate::emergency::undesignated(&c, "2026-12-10").unwrap();
    let children = u.iter().find(|x| x.duty == "children").expect("children needed");
    assert!(!children.plans.is_empty() && children.why.contains("children"));
    assert!(u.iter().any(|x| x.duty == "communications"));
    // Designated for every plan: no longer undesignated.
    save_role(&c, None, &RoleInput { plan_id: None, person_id: dad.clone(), duty: "children".into(), detail: None, lead: true }).unwrap();
    let u = crate::emergency::undesignated(&c, "2026-12-10").unwrap();
    assert!(!u.iter().any(|x| x.duty == "children"));
    let _ = kid;
}

/// Author, 2026-12-10: "gets the computer and backup energy sources" is a duty every plan needs, tied to the Terms
/// understanding that the household keeps a robust way to charge the computer.
#[test]
fn every_plan_needs_someone_for_the_computer_and_backup_energy() {
    let (_d, c) = db();
    let mom = household::save(&c, None, &adult("Anna", "female", 165.0), TODAY).unwrap();
    let all = plans(&c, TODAY).unwrap().len();
    let u = crate::emergency::undesignated(&c, TODAY).unwrap();
    let power = u.iter().find(|x| x.duty == "power").expect("power needed");
    assert_eq!(power.duty_label, "Gets the computer and backup energy sources");
    assert_eq!(power.plans.len(), all, "every plan needs it");
    assert!(walk(&c, "tornado", TODAY).unwrap().iter().all(|w| w.gaps.iter().any(|g| g.contains("computer and backup energy"))));
    save_role(&c, None, &RoleInput { plan_id: None, person_id: mom, duty: "power".into(), detail: None, lead: true }).unwrap();
    assert!(!crate::emergency::undesignated(&c, TODAY).unwrap().iter().any(|x| x.duty == "power"));
    assert!(!walk(&c, "tornado", TODAY).unwrap().iter().any(|w| w.gaps.iter().any(|g| g.contains("computer and backup energy"))));
}
