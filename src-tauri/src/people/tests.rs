//! Phase 5 "done when": searching a skill lists every person who has it, and
//! availability changes by scenario. Also: relationships read from both
//! sides, and outside contacts never count in the household's own figures.

use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::planning::{self, PersonSkillInput};

const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
const PARISH: &str = "c0000000-0000-4000-8000-000000000004";
const FAMILY: &str = "c0000000-0000-4000-8000-000000000002";

struct T {
    _dir: tempfile::TempDir,
    c: Connection,
    jacob: String,
    kaia: String,
    felix: String,
}

fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    let p = |name: &str, sex: &str, born: &str| {
        household::save(
            &c,
            None,
            &PersonInput { name: name.into(), sex: Some(sex.into()), birth_date: Some(born.into()), ..Default::default() },
            "2026-11-19",
        )
        .unwrap()
    };
    let jacob = p("Jacob", "male", "1988-03-01");
    let kaia = p("Kaia", "female", "1990-06-01");
    let felix = p("Felix", "male", "2024-01-15");
    T { _dir: dir, c, jacob, kaia, felix }
}

fn contact(c: &Connection, name: &str, circle: &str, sex: Option<&str>) -> String {
    save(c, None, &ContactInput { name: name.into(), circle_id: circle.into(), sex: sex.map(Into::into), ..Default::default() }).unwrap()
}

fn skill(c: &Connection, person: &str, name: &str, level: i64) {
    planning::save_person_skill(c, &PersonSkillInput { person_id: person.into(), skill: name.into(), level, ..Default::default() }).unwrap();
}

#[test]
fn searching_a_skill_lists_every_person_who_has_it() {
    let t = setup();
    let ruth = contact(&t.c, "Ruth", NEIGHBORS, Some("female"));
    let tom = contact(&t.c, "Tom", PARISH, Some("male"));
    skill(&t.c, &t.kaia, "First aid", 2);
    skill(&t.c, &ruth, "First aid", 4);
    skill(&t.c, &tom, "Welding", 3);

    let hits = search(&t.c, "first aid").unwrap();
    let names: Vec<&str> = hits.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Ruth", "Kaia"], "household and contacts, best level first");
    assert_eq!(hits[0].why, ["Skill: First aid (Can teach)"]);
    assert_eq!((hits[0].circle.as_str(), hits[1].circle.as_str()), ("Neighbors", "Household"));
    assert!(search(&t.c, "first aid").unwrap().iter().all(|m| m.name != "Tom"));

    // A need finds skills that serve it (library) and resources that serve it.
    skill(&t.c, &tom, "Water purification", 3);
    save_resource(&t.c, None, &ResourceInput { person_id: ruth.clone(), name: "Hand-pump well".into(), serves: vec!["water".into()], notes: None }).unwrap();
    let water = search(&t.c, "water").unwrap();
    let tom_hit = water.iter().find(|m| m.name == "Tom").expect("skill serving water");
    assert_eq!(tom_hit.why, ["Skill: Water purification (Proficient)"]);
    let ruth_hit = water.iter().find(|m| m.name == "Ruth").expect("resource serving water");
    assert_eq!(ruth_hit.why, ["Has: Hand-pump well"]);
    // By tool name and by trade.
    save(&t.c, Some(&tom), &ContactInput { name: "Tom".into(), circle_id: PARISH.into(), trade: Some("Electrician".into()), ..Default::default() }).unwrap();
    assert_eq!(search(&t.c, "electric").unwrap()[0].why, ["Trade: Electrician"]);
    assert_eq!(search(&t.c, "pump").unwrap()[0].name, "Ruth");
    assert!(search(&t.c, "  ").unwrap().is_empty());
}

#[test]
fn availability_changes_by_scenario() {
    let t = setup();
    let nurse = contact(&t.c, "Ann", FAMILY, Some("female"));
    set_availability(&t.c, &nurse, "default", Some("likely"), None).unwrap();
    set_availability(&t.c, &nurse, "pandemic", Some("no"), Some("on hospital duty")).unwrap();
    let guard = contact(&t.c, "Sgt. Dale", NEIGHBORS, Some("male"));
    set_availability(&t.c, &guard, "default", Some("likely"), None).unwrap();
    set_availability(&t.c, &guard, "unrest_2", Some("no"), Some("called up with the Guard")).unwrap();
    set_availability(&t.c, &t.jacob, "default", Some("likely"), None).unwrap();

    let row = |scn: &str, id: &str| availability(&t.c, scn).unwrap().into_iter().find(|r| r.person_id == id).unwrap();
    let a = row("tornado", &nurse);
    assert_eq!((a.rating.as_str(), a.from_default, a.counted), ("likely", true, true));
    let a = row("pandemic", &nurse);
    assert_eq!((a.rating.as_str(), a.reason.as_deref(), a.counted), ("no", Some("on hospital duty"), false));
    assert!(row("pandemic", &guard).counted);
    assert!(!row("unrest_2", &guard).counted);
    assert!(row("unrest_2", &t.jacob).counted, "household members have availability too");
    // Not rated: not counted on.
    let k = row("tornado", &t.kaia);
    assert_eq!((k.rating.as_str(), k.counted), ("not rated", false));
    // "Maybe" is not counted on either.
    set_availability(&t.c, &nurse, "flood", Some("unsure"), None).unwrap();
    assert!(!row("flood", &nurse).counted);
    // Clearing a scenario falls back to the default; bad input is refused.
    set_availability(&t.c, &nurse, "pandemic", None, None).unwrap();
    assert!(row("pandemic", &nurse).from_default);
    assert!(set_availability(&t.c, &nurse, "zombies", Some("likely"), None).is_err());
    assert!(set_availability(&t.c, &nurse, "tornado", Some("perhaps"), None).is_err());
    // The household comes first in the list.
    assert!(availability(&t.c, "tornado").unwrap()[0].household);
}

#[test]
fn relationships_read_from_both_sides() {
    let t = setup();
    let ruth = contact(&t.c, "Ruth", NEIGHBORS, Some("female"));
    let bob = contact(&t.c, "Bob", FAMILY, Some("male"));
    let fr_paul = contact(&t.c, "Fr. Paul", PARISH, Some("male"));

    // A neighbor to everyone in the household.
    set_relation(&t.c, &ruth, None, Some("neighbor")).unwrap();
    let r = get(&t.c, &ruth).unwrap();
    assert_eq!(r.relations.len(), 3);
    assert!(r.relations.iter().all(|x| x.label == "Neighbor"));
    // Uncle to Felix only: Felix reads as his nephew, worded by Felix's sex.
    set_relation(&t.c, &bob, Some(&t.felix), Some("uncle")).unwrap();
    let felix = get(&t.c, &t.felix).unwrap();
    let back = felix.relations.iter().find(|x| x.member_id == bob).unwrap();
    assert_eq!(back.label, "Nephew");
    // A family role can't go to everyone at once.
    assert!(set_relation(&t.c, &bob, None, Some("uncle")).is_err());
    // Priest to everyone; each of us reads as parishioner.
    set_relation(&t.c, &fr_paul, None, Some("priest")).unwrap();
    let k = get(&t.c, &t.kaia).unwrap();
    assert_eq!(k.relations.iter().find(|x| x.member_id == fr_paul).unwrap().label, "Parishioner");
    // Changing replaces; clearing removes both sides.
    set_relation(&t.c, &ruth, Some(&t.jacob), Some("friend")).unwrap();
    let r = get(&t.c, &ruth).unwrap();
    assert_eq!(r.relations.iter().find(|x| x.member_id == t.jacob).unwrap().label, "Friend");
    set_relation(&t.c, &ruth, None, None).unwrap();
    assert!(get(&t.c, &ruth).unwrap().relations.is_empty());
    assert!(get(&t.c, &t.jacob).unwrap().relations.iter().all(|x| x.member_id != ruth));

    // Household relationships stay household-only, both ways.
    crate::household::relations::set(&t.c, &t.jacob, &t.kaia, Some("husband"), None, false).unwrap();
    let hh = crate::household::relations::list(&t.c).unwrap();
    assert!(hh.iter().all(|x| x.other_id != bob && x.person_id != bob));
    assert!(crate::household::relations::set(&t.c, &t.jacob, &bob, Some("sibling"), None, false).is_err());
    // Contacts can't take household roles, and the household isn't a contact.
    assert!(set_relation(&t.c, &bob, Some(&t.jacob), Some("husband")).is_err());
    assert!(set_relation(&t.c, &t.jacob, Some(&t.kaia), Some("friend")).is_err());
}

#[test]
fn contacts_never_count_in_household_figures() {
    let t = setup();
    let ruth = contact(&t.c, "Ruth", NEIGHBORS, Some("female"));
    skill(&t.c, &ruth, "Water purification", 4);
    // Not a household member, not on the Skills screen, not a pathway.
    assert!(household::list(&t.c, "2026-11-19").unwrap().iter().all(|p| p.name != "Ruth"));
    assert!(planning::person_skills(&t.c).unwrap().iter().all(|s| s.person != "Ruth"));
    let water = |c: &Connection| {
        let r = crate::readiness::compute(c, "2026-11-19").unwrap();
        planning::pathways(c, &r).unwrap().into_iter().find(|n| n.need == "water").unwrap().pathways
    };
    let p = water(&t.c);
    assert!(p.iter().all(|x| !x.name.contains("Ruth")), "{p:?}");
    // Kaia's skill does count.
    skill(&t.c, &t.kaia, "Water purification", 2);
    assert!(water(&t.c).iter().any(|x| x.name.contains("Kaia")));
}

#[test]
fn contact_details_help_log_and_removal() {
    let t = setup();
    let id = save(
        &t.c,
        None,
        &ContactInput {
            name: "  Ruth  ".into(),
            circle_id: NEIGHBORS.into(),
            address: Some("412 Elm".into()),
            radio: Some("GMRS 17".into()),
            distance_miles: Some(1.5),
            drive_minutes: Some(4),
            may_need: Some("Insulin kept cold".into()),
            consent: true,
            ..Default::default()
        },
    )
    .unwrap();
    let r = get(&t.c, &id).unwrap();
    assert_eq!(r.name, "Ruth");
    assert_eq!((r.walk_estimate, r.drive_estimate, r.drive_minutes), (Some(38), None, Some(4)), "estimate only what wasn't entered");
    assert!(r.consent && !r.household);
    assert_eq!(estimate_minutes(10.0), (250, 20));

    log_help(&t.c, &HelpInput { person_id: id.clone(), direction: "given".into(), on_date: "2026-11-10".into(), what: "Firewood".into(), hours: Some(2.0), notes: None }).unwrap();
    log_help(&t.c, &HelpInput { person_id: id.clone(), direction: "received".into(), on_date: "2026-11-15".into(), what: "Jump start".into(), ..Default::default() })
        .unwrap();
    let h = get(&t.c, &id).unwrap().help;
    assert_eq!(h.iter().map(|x| x.what.as_str()).collect::<Vec<_>>(), ["Jump start", "Firewood"], "newest first");
    assert!(log_help(&t.c, &HelpInput { person_id: id.clone(), direction: "lent".into(), on_date: "2026-11-15".into(), what: "x".into(), ..Default::default() }).is_err());
    assert!(log_help(&t.c, &HelpInput { person_id: id.clone(), direction: "given".into(), on_date: "soon".into(), what: "x".into(), ..Default::default() }).is_err());

    assert!(save(&t.c, None, &ContactInput { name: "X".into(), circle_id: HOUSEHOLD.into(), ..Default::default() }).is_err(), "contacts can't join the household here");
    assert!(save(&t.c, None, &ContactInput { name: " ".into(), circle_id: NEIGHBORS.into(), ..Default::default() }).is_err());
    assert!(save_resource(&t.c, None, &ResourceInput { person_id: id.clone(), name: "Truck".into(), serves: vec!["teleport".into()], notes: None }).is_err());

    assert_eq!(list(&t.c).unwrap().len(), 1);
    set_relation(&t.c, &id, None, Some("neighbor")).unwrap();
    remove(&t.c, &id).unwrap();
    assert!(list(&t.c).unwrap().is_empty());
    assert!(get(&t.c, &t.jacob).unwrap().relations.is_empty());
    assert!(remove(&t.c, &t.jacob).is_err(), "household members are removed on the Household screen");
}

#[test]
fn role_wording() {
    assert_eq!(inverse("aunt", Some("male")), "nephew");
    assert_eq!(inverse("nephew", Some("female")), "aunt");
    assert_eq!(inverse("godmother", None), "godchild");
    assert_eq!(inverse("father_in_law", Some("female")), "daughter_in_law");
    assert_eq!(inverse("employer", None), "employee");
    assert_eq!(inverse("neighbor", Some("male")), "neighbor");
    assert_eq!(inverse("father", Some("female")), "daughter");
    assert_eq!(role_label("niece_nephew"), "Niece or nephew");
    // Every role and its reverse is allowed by the database.
    let sql = include_str!("../../migrations/0014_tiers_roles.sql");
    for (k, _, _) in CONTACT_ROLES {
        for s in [Some("male"), Some("female"), None] {
            assert!(sql.contains(&format!("'{}'", inverse(k, s))), "{k} -> {}", inverse(k, s));
        }
        assert!(sql.contains(&format!("'{k}'")), "{k}");
    }
    assert_eq!(scenarios().len(), 15);
    assert_eq!(scenarios()[0].id, "winter_storm", "Omaha order: most likely first");
}

#[test]
fn tiers_and_new_roles_from_the_hand_test() {
    let t = setup();
    // Six tiers, closest first; Parish, town and civic is one tier.
    let names: Vec<&str> = CIRCLES.iter().map(|(_, n)| *n).collect();
    assert_eq!(names, ["Extended family", "Close friends", "Friends", "Neighbors", "Parish, town and civic"]);
    let ranks: Vec<(String, i64)> = t
        .c
        .prepare("SELECT name, rank FROM circle WHERE deleted = 0 ORDER BY rank")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(ranks.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Household", "Extended family", "Close friends", "Friends", "Neighbors", "Parish, town and civic"]);
    // The retired town circle is refused for new contacts.
    let town = ContactInput { name: "Mayor".into(), circle_id: "c0000000-0000-4000-8000-000000000005".into(), ..Default::default() };
    assert!(save(&t.c, None, &town).is_err());

    // Doctor and patient, teacher and student, engineer and client.
    let doc = contact(&t.c, "Dr. Hale", PARISH, Some("female"));
    set_relation(&t.c, &doc, None, Some("doctor")).unwrap();
    assert_eq!(get(&t.c, &doc).unwrap().relations[0].label, "Doctor");
    let jacob = get(&t.c, &t.jacob).unwrap();
    assert_eq!(jacob.relations.iter().find(|x| x.member_id == doc).unwrap().label, "Patient");
    let teacher = contact(&t.c, "Mrs. Lane", NEIGHBORS, Some("female"));
    set_relation(&t.c, &teacher, Some(&t.felix), Some("teacher")).unwrap();
    assert_eq!(get(&t.c, &t.felix).unwrap().relations.iter().find(|x| x.member_id == teacher).unwrap().label, "Student");
    let eng = contact(&t.c, "Sam", FAMILY, Some("male"));
    set_relation(&t.c, &eng, Some(&t.jacob), Some("engineer")).unwrap();
    assert_eq!(get(&t.c, &t.jacob).unwrap().relations.iter().find(|x| x.member_id == eng).unwrap().label, "Client");
    assert_eq!(role_label("priest"), "Priest/Pastor");
}

#[test]
fn boarders_are_not_family_and_stays_are_logged() {
    let t = setup();
    crate::household::relations::set(&t.c, &t.jacob, &t.kaia, Some("husband"), None, false).unwrap();
    crate::household::relations::set(&t.c, &t.jacob, &t.felix, Some("father"), None, false).unwrap();
    let tier_of = |id: &str| household::list(&t.c, "2026-11-19").unwrap().into_iter().find(|p| p.id == id).map(|p| p.tier);
    assert_eq!(tier_of(&t.felix).as_deref(), Some("Family"));

    // A parishioner displaced by a tornado comes to board with us.
    let ann = contact(&t.c, "Ann", PARISH, Some("female"));
    stay::take_in(&t.c, &stay::TakeIn { person_id: ann.clone(), arrived_on: "2026-11-01".into(), member_kind: "boarder".into(), ..Default::default() }).unwrap();
    assert_eq!(tier_of(&ann).as_deref(), Some("Parish, town and civic"), "a boarder lives here but is not family");
    let ann_p = household::list(&t.c, "2026-11-19").unwrap().into_iter().find(|p| p.id == ann).unwrap();
    assert_eq!(ann_p.living_since.as_deref(), Some("2026-11-01"));
    // The household relationship reaches the whole family.
    assert_eq!(crate::household::relations::list(&t.c).unwrap().iter().filter(|r| r.person_id == ann).count(), 3);
    assert!(stay::take_in(&t.c, &stay::TakeIn { person_id: ann.clone(), arrived_on: "2026-11-02".into(), member_kind: "boarder".into(), ..Default::default() }).is_err());

    // She leaves: back to Parish, town and civic, the stay closed, the household tie gone.
    assert!(stay::depart(&t.c, &ann, "2026-10-01").is_err(), "can't leave before arriving");
    assert_eq!(stay::depart(&t.c, &ann, "2026-11-18").unwrap(), "Parish, town and civic");
    let a = get(&t.c, &ann).unwrap();
    assert_eq!(a.circle, "Parish, town and civic");
    assert!(!a.household && a.relations.is_empty());
    assert_eq!((a.stays[0].arrived_on.as_deref(), a.stays[0].departed_on.as_deref(), a.stays[0].kind_label.as_str()), (Some("2026-11-01"), Some("2026-11-18"), "boarder"));
    assert!(household::list(&t.c, "2026-11-19").unwrap().iter().all(|p| p.id != ann), "the household figures follow who is here");

    // A grown son moves out to Extended family; his tie to his father stays.
    assert_eq!(stay::depart(&t.c, &t.felix, "2026-11-19").unwrap(), "Extended family");
    let felix = get(&t.c, &t.felix).unwrap();
    assert_eq!(felix.circle, "Extended family");
    assert!(felix.relations.iter().any(|r| r.member_id == t.jacob));
    // Family can come home; someone unrelated can't be taken in as family.
    stay::take_in(&t.c, &stay::TakeIn { person_id: t.felix.clone(), arrived_on: "2026-12-01".into(), member_kind: "family".into(), ..Default::default() }).unwrap();
    assert_eq!(tier_of(&t.felix).as_deref(), Some("Family"));
    let bob = contact(&t.c, "Bob", NEIGHBORS, Some("male"));
    assert!(stay::take_in(&t.c, &stay::TakeIn { person_id: bob.clone(), arrived_on: "2026-12-01".into(), member_kind: "family".into(), ..Default::default() }).is_err());
    assert_eq!(get(&t.c, &bob).unwrap().circle, "Neighbors", "a refused take-in changes nothing");
}

#[test]
fn consent_records_its_date() {
    let t = setup();
    let id = save(&t.c, None, &ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: true, ..Default::default() }).unwrap();
    let first = get(&t.c, &id).unwrap().consent_on;
    assert!(first.is_some());
    save(&t.c, Some(&id), &ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: true, notes: Some("x".into()), ..Default::default() }).unwrap();
    assert_eq!(get(&t.c, &id).unwrap().consent_on, first, "kept, not reset on each save");
    save(&t.c, Some(&id), &ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: false, ..Default::default() }).unwrap();
    assert_eq!(get(&t.c, &id).unwrap().consent_on, None);
}

#[test]
fn contacts_carry_trust_kind_groups_and_who_they_know() {
    let t = setup();
    let ruth = contact(&t.c, "Ruth", NEIGHBORS, Some("female"));
    let tom = contact(&t.c, "Tom", PARISH, Some("male"));
    let org = save(
        &t.c,
        None,
        &ContactInput { name: "Douglas County Emergency Management".into(), circle_id: PARISH.into(), contact_kind: Some("organization".into()), org_kind: Some("emergency_services".into()), trust: Some("likely".into()), ..Default::default() },
    )
    .unwrap();
    let o = get(&t.c, &org).unwrap();
    assert_eq!((o.contact_kind.as_str(), o.org_label.as_deref(), o.trust_label.as_str()), ("organization", Some("Emergency services (fire, police, EMS, emergency management)"), "Likely"));
    assert_eq!(get(&t.c, &ruth).unwrap().trust_label, "Not rated");
    let bad = |c: ContactInput| save(&t.c, None, &c).is_err();
    assert!(bad(ContactInput { name: "X".into(), circle_id: PARISH.into(), trust: Some("maybe".into()), ..Default::default() }));
    assert!(bad(ContactInput { name: "X".into(), circle_id: PARISH.into(), contact_kind: Some("robot".into()), ..Default::default() }));
    // A person never keeps an organization kind.
    let p = save(&t.c, None, &ContactInput { name: "Ann".into(), circle_id: PARISH.into(), org_kind: Some("school".into()), ..Default::default() }).unwrap();
    assert_eq!(get(&t.c, &p).unwrap().org_kind, None);

    // Groups: the household can be in them too; membership can be undone and redone.
    let g = network::save_group(&t.c, None, "St. Mary's parish", None).unwrap();
    assert!(network::save_group(&t.c, None, "st. mary's PARISH", None).is_err(), "names are unique, ignoring case");
    for id in [&tom, &t.jacob, &ruth] {
        network::set_member(&t.c, &g, id, true).unwrap();
    }
    network::set_member(&t.c, &g, &ruth, false).unwrap();
    network::set_member(&t.c, &g, &ruth, true).unwrap();
    network::set_member(&t.c, &g, &ruth, false).unwrap();
    let gs = network::groups(&t.c).unwrap();
    assert_eq!(gs[0].members.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Jacob", "Tom"]);
    assert_eq!(get(&t.c, &tom).unwrap().groups[0].name, "St. Mary's parish");

    // Knows: one link per pair, read from either side.
    network::set_knows(&t.c, &ruth, &tom, true).unwrap();
    network::set_knows(&t.c, &tom, &ruth, true).unwrap();
    assert!(network::set_knows(&t.c, &tom, &tom, true).is_err());
    assert_eq!(get(&t.c, &ruth).unwrap().knows[0].name, "Tom");
    assert_eq!(get(&t.c, &tom).unwrap().knows[0].name, "Ruth");
    // Every link: the knows-link plus each pair in a group.
    let links = network::all_links(&t.c).unwrap();
    assert_eq!(links.len(), 2, "Ruth-Tom and Jacob-Tom: {links:?}");
    network::set_knows(&t.c, &ruth, &tom, false).unwrap();
    assert!(get(&t.c, &ruth).unwrap().knows.is_empty());
    network::delete_group(&t.c, &g).unwrap();
    assert!(network::all_links(&t.c).unwrap().is_empty());
    let _ = (&t.kaia, &t.felix, FAMILY);
}
