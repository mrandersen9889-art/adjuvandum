//! The Network assessment, checked by hand on a small household.

use super::*;
use crate::crypto::DbKey;
use crate::emergency::{self as em, RoleInput};
use crate::household::{self, PersonInput};
use crate::people::{self, ContactInput, HelpInput, ResourceInput};
use crate::planning::{self, PersonSkillInput};

const TODAY: &str = "2026-11-21";
const FAMILY: &str = "c0000000-0000-4000-8000-000000000002";
const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
const PARISH: &str = "c0000000-0000-4000-8000-000000000004";

#[test]
fn the_network_names_single_points_bridges_ties_balance_and_times() {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let member = |name: &str, sex: &str| household::save(&c, None, &PersonInput { name: name.into(), sex: Some(sex.into()), birth_date: Some("1990-01-01".into()), ..Default::default() }, TODAY).unwrap();
    let jacob = member("Jacob", "male");
    let kaia = member("Kaia", "female");
    let contact = |name: &str, circle: &str, trust: Option<&str>| {
        people::save(&c, None, &ContactInput { name: name.into(), circle_id: circle.into(), trust: trust.map(Into::into), ..Default::default() }).unwrap()
    };
    let aunt = contact("Aunt Rose", FAMILY, Some("yes"));
    let ruth = contact("Ruth", NEIGHBORS, Some("likely"));
    let tom = contact("Tom", PARISH, Some("unsure"));
    let em_org = people::save(
        &c,
        None,
        &ContactInput { name: "County Emergency Management".into(), circle_id: PARISH.into(), contact_kind: Some("organization".into()), org_kind: Some("emergency_services".into()), ..Default::default() },
    )
    .unwrap();
    let skill = |p: &str, s: &str, l: i64| planning::save_person_skill(&c, &PersonSkillInput { person_id: p.into(), skill: s.into(), level: l, ..Default::default() }).unwrap();
    skill(&kaia, "First aid", 3);
    skill(&jacob, "Carpentry", 2);
    skill(&ruth, "Welding", 3);
    people::save_resource(&c, None, &ResourceInput { person_id: ruth.clone(), name: "Generator".into(), serves: vec!["heat".into(), "light".into()], notes: None }).unwrap();
    people::log_help(&c, &HelpInput { person_id: aunt.clone(), direction: "given".into(), on_date: "2026-10-01".into(), what: "Meals".into(), ..Default::default() }).unwrap();
    people::log_help(&c, &HelpInput { person_id: tom.clone(), direction: "received".into(), on_date: "2026-09-01".into(), what: "Rides".into(), ..Default::default() }).unwrap();
    people::network::set_knows(&c, &ruth, &tom, true).unwrap();
    for duty in ["children", "medicine", "documents"] {
        em::save_role(&c, None, &RoleInput { plan_id: None, person_id: jacob.clone(), duty: duty.into(), detail: None, lead: true }).unwrap();
    }
    em::save_role(&c, None, &RoleInput { plan_id: None, person_id: kaia.clone(), duty: "go_bags".into(), detail: None, lead: true }).unwrap();

    let n = assess(&c, TODAY).unwrap();
    let texts: Vec<&str> = n.single_points.iter().map(|f| f.text.as_str()).collect();
    // 1. Single points of failure.
    assert!(texts.contains(&"Only Kaia has first aid at Proficient or higher."), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("carpentry")), "Practiced isn't covered yet, so it is not a single point");
    assert!(texts.contains(&"Jacob holds 3 of the 4 duties: the plan leans on one person."));
    assert!(texts.iter().any(|t| t.starts_with("Gets the medicine: only Jacob")));
    assert!(texts.iter().any(|t| t.starts_with("No routes are recorded")));
    assert!(texts.iter().any(|t| t.starts_with("Nobody is named to take charge")));
    assert!(texts.iter().any(|t| t.contains("hangs on one pathway") || t.contains("no independent pathway")), "needs with one pathway");
    let first_aid = n.single_points.iter().find(|f| f.kind == "skill").unwrap();
    assert_eq!((first_aid.action.as_str(), first_aid.goal_kind.as_str()), ("Cross-train a second person in first aid", "skill"));

    // 2. Bridges: Ruth (a skill the household lacks, a generator, likely, knows Tom) first.
    assert_eq!(n.bridges[0].name, "Ruth");
    assert!(n.bridges[0].why.iter().any(|w| w == "Has: Generator"));
    assert!(n.bridges.iter().any(|b| b.name == "County Emergency Management" && b.why.iter().any(|w| w.starts_with("Linking:"))));
    let w = n.without_top.as_ref().unwrap();
    assert_eq!(w.removed.len(), 3);
    assert!(w.removed.contains(&"Ruth".to_string()));
    assert_eq!(w.skills_lost, ["Welding"]);
    assert_eq!(w.resources_lost, ["heat", "light"]);

    // 3. Tie quality: Ruth is trusted but untested; Tom is unsure yet has helped; Aunt Rose tested.
    let tie = |name: &str| n.ties.iter().find(|t| t.name == name).unwrap();
    assert!(tie("Ruth").flag && tie("Ruth").note.starts_with("Trusted, but never tested"));
    assert!(tie("Tom").note.starts_with("Rated unsure, yet help has been exchanged") && tie("Tom").note.ends_with("We have only received."));
    assert!(!tie("Aunt Rose").flag && tie("Aunt Rose").note.starts_with("Tested and trusted") && tie("Aunt Rose").given == 1);

    // 4. Balance: 1 bonding (Aunt Rose), 2 bridging (Ruth, Tom), 1 linking (the county): E-I = (3-1)/4 = 0.5.
    assert_eq!((n.balance.bonding.len(), n.balance.bridging.len(), n.balance.linking.len()), (1, 2, 1));
    assert_eq!(n.balance.ei_index, Some(0.5));
    assert!(n.balance.warnings.iter().any(|w| w.starts_with("Few close ties")));

    // 5. Succession named: the gap closes.
    em::network::save_succession(&c, &[jacob.clone(), kaia.clone()]).unwrap();
    let n = assess(&c, TODAY).unwrap();
    assert_eq!(n.succession.order, ["Jacob", "Kaia"]);
    assert!(n.succession.warning.is_none() && !n.single_points.iter().any(|f| f.kind == "succession"));

    // 7. Repair times (MTTR, MTBF) and drill times.
    let gen = crate::inventory::create_entry(
        &c,
        &crate::inventory::ProductInput { name: "Generator".into(), category_id: "ca000000-0000-4000-8000-000000000003".into(), ..Default::default() },
        Some(&crate::inventory::LotInput { quantity: 1.0, acquired_on: "2026-01-01".into(), date_type: Some("none".into()), ..Default::default() }),
        &[],
    )
    .unwrap();
    let r1 = crate::inventory::repairs::set_aside(&c, &gen, 1.0, Some("Won't start"), "2026-03-01").unwrap();
    crate::inventory::repairs::fix(&c, &r1, "2026-03-05", None, &[]).unwrap();
    crate::inventory::repairs::set_aside(&c, &gen, 1.0, Some("Carburetor"), "2026-09-01").unwrap();
    let d = em::drills(&c, TODAY).unwrap()[0].id.clone();
    for (at, m) in [("2026-05-01T12:00:00Z", 12.0), ("2026-11-01T12:00:00Z", 7.0)] {
        em::log_drill(&c, &em::DrillLogInput { drill_id: d.clone(), done_at: Some(at.into()), minutes: Some(m), ..Default::default() }, TODAY).unwrap();
    }
    let n = assess(&c, TODAY).unwrap();
    let g = &n.repairs[0];
    assert_eq!((g.repairs, g.open, g.mean_days_to_fix, g.mean_days_between), (2, 1, Some(4.0), Some(184.0)));
    let dr = n.drills.iter().find(|x| x.times == 2).unwrap();
    assert_eq!((dr.first_minutes, dr.last_minutes, dr.best_minutes, dr.trend.as_str()), (Some(12.0), Some(7.0), Some(7.0), "Faster"));

    // 8. The arc: preparedness, then event, acute, recovery, and adaptation when it ends.
    assert_eq!(n.current_stage, "preparedness");
    assert_eq!(n.stages.len(), 6);
    em::start(&c, Some("tornado"), "likely", TODAY).unwrap();
    assert!(em::set_stage(&c, "recovery").is_err(), "first it has to pass");
    em::passed(&c, TODAY).unwrap();
    em::set_stage(&c, "recovery").unwrap();
    assert!(em::set_stage(&c, "adaptation").is_err(), "ending the emergency is adaptation");
    assert_eq!(assess(&c, TODAY).unwrap().current_stage, "recovery");
    em::end(&c, &em::EndInput { what_changes: Some("Second route".into()), ..Default::default() }, TODAY).unwrap();
    let n = assess(&c, TODAY).unwrap();
    assert_eq!(n.current_stage, "preparedness");
    let arc = &n.arcs[0];
    assert_eq!(arc.stages.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["Event", "Acute", "Recovery", "Adaptation"]);
    assert_eq!(arc.what_changes.as_deref(), Some("Second route"));
    let _ = (&em_org,);
}
