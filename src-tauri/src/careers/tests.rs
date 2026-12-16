use super::*;
use crate::crypto::DbKey;

const TODAY: &str = "2026-11-23";

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn member(c: &Connection, name: &str, birth: &str) -> String {
    crate::household::save(c, None, &crate::household::PersonInput { name: name.into(), birth_date: Some(birth.into()), ..Default::default() }, TODAY).unwrap()
}

fn code_of(title: &str) -> String {
    occupations().iter().find(|o| o.title == title).unwrap_or_else(|| panic!("no {title}")).code.clone()
}

#[test]
fn the_onet_data_and_roles_load_and_search_finds_titles_and_alternates() {
    assert!(occupations().len() > 1000);
    assert_eq!(book().rungs.len(), 6);
    assert!(book().roles.len() >= 25);
    let nurse = search("registered nurse");
    assert_eq!(nurse[0].title, "Registered Nurses");
    assert!(nurse[0].interests.starts_with('S'), "{}", nurse[0].interests);
    // An alternate title finds its occupation.
    let line = search("lineman");
    assert!(line.iter().any(|h| h.matched.as_deref().is_some_and(|m| m.to_lowercase().contains("lineman"))), "{line:?}");
    // The app's own careers are found too.
    assert_eq!(search("homemaker")[0].code, "x-homemaker");
    assert!(search("x").is_empty());
}

#[test]
fn careers_lead_to_the_roles_they_transfer_to() {
    let (_d, c) = db();
    let cases = [
        ("Registered Nurses", "medic"),
        ("Electricians", "power"),
        ("Accountants and Auditors", "quartermaster"),
        ("Cooks, Restaurant", "cook"),
        ("Police and Sheriff's Patrol Officers", "watch"),
        ("Elementary School Teachers, Except Special Education", "teacher"),
        ("Automotive Service Technicians and Mechanics", "mechanic"),
        ("Carpenters", "builder"),
    ];
    for (title, want) in cases {
        let p = member(&c, title, "1985-01-01");
        save_career(&c, None, &CareerInput { person_id: p.clone(), kind: "current".into(), code: Some(code_of(title)), title: title.into(), employer_id: None }).unwrap();
        let b = what_they_bring(&c, &p, TODAY).unwrap();
        let top: Vec<&str> = b.roles.iter().take(3).map(|r| r.key.as_str()).collect();
        assert!(top.contains(&want), "{title}: top roles {top:?} (scores {:?})", b.roles.iter().take(5).map(|r| (r.key.as_str(), r.score)).collect::<Vec<_>>());
        assert!(b.roles.iter().find(|r| r.key == want).unwrap().why.iter().any(|w| w.starts_with("From ")));
        assert!(!b.interests.is_empty());
        assert!(!b.skills.is_empty(), "{title}: transferable skills");
    }
}

#[test]
fn age_ability_interest_pick_roles_taken_and_sharing_a_specialty() {
    let (c_dir, c) = db();
    let _keep = c_dir;
    let dad = member(&c, "Jacob", "1985-01-01");
    let girl = member(&c, "Clara", "2018-05-01"); // 8: helper roles
    let boy = member(&c, "Felix", "2021-06-01"); // 5: chores only
    let baby = member(&c, "Baby", "2025-01-01"); // under 4
    assert_eq!(what_they_bring(&c, &baby, TODAY).unwrap().stage, "none");
    let felix = what_they_bring(&c, &boy, TODAY).unwrap();
    assert_eq!((felix.stage.as_str(), felix.roles.len()), ("chores", 0));
    assert!(!felix.chores.is_empty());
    let a = what_they_bring(&c, &girl, TODAY).unwrap();
    assert_eq!(a.stage, "helper");
    assert!(a.roles.iter().all(|r| role(&r.key).unwrap().min_age <= 6), "only helper roles at 8");
    // Her own pick of interests steers the suggestions.
    set_work(&c, &girl, Some("student"), Some("sa")).unwrap();
    let a = what_they_bring(&c, &girl, TODAY).unwrap();
    assert_eq!((a.interests.as_str(), a.interests_from.as_str()), ("SA", "pick"));
    assert!(set_work(&c, &girl, None, Some("RIAS")).is_err());
    assert!(set_work(&c, &girl, Some("astronaut"), None).is_err());
    // Carrying ability "can't" keeps heavy roles away.
    c.execute("UPDATE person SET carry_ability = 'none' WHERE id = ?1", [&dad]).unwrap();
    let j = what_they_bring(&c, &dad, TODAY).unwrap();
    assert!(j.roles.iter().all(|r| physical_rank(&role(&r.key).unwrap().physical) <= 1));
    // Taking up a role; only household members can.
    take_role(&c, &dad, "steward", true).unwrap();
    assert!(what_they_bring(&c, &dad, TODAY).unwrap().roles[0].taken);
    let friend = crate::people::save(&c, None, &crate::people::ContactInput { name: "Craig".into(), circle_id: "c0000000-0000-4000-8000-000000000007".into(), ..Default::default() }).unwrap();
    assert!(take_role(&c, &friend, "medic", true).is_err());
    assert!(take_role(&c, &dad, "astronaut", true).is_err());
    // The employer must be an organization.
    assert!(save_career(&c, None, &CareerInput { person_id: dad.clone(), kind: "current".into(), title: "Welder".into(), employer_id: Some(friend.clone()), ..Default::default() }).is_err());
    let shop = crate::people::save(&c, None, &crate::people::ContactInput { name: "Acme Fab".into(), circle_id: "c0000000-0000-4000-8000-000000000004".into(), contact_kind: Some("organization".into()), ..Default::default() }).unwrap();
    let w = save_career(&c, None, &CareerInput { person_id: dad.clone(), kind: "current".into(), title: "Welder".into(), employer_id: Some(shop), ..Default::default() }).unwrap();
    assert_eq!(careers(&c, &dad).unwrap()[0].employer.as_deref(), Some("Acme Fab"));
    assert!(save_career(&c, None, &CareerInput { person_id: dad.clone(), kind: "current".into(), code: Some("99-9999.99".into()), title: "Nothing".into(), ..Default::default() }).is_err());
    delete_career(&c, &w).unwrap();
    assert!(careers(&c, &dad).unwrap().is_empty());

    // Share your specialty: 5 in the inner network (4 members + Craig) → 2 others wanted.
    assert_eq!(share_want(&c).unwrap(), 2);
    let skill = |p: &str, level: i64| crate::planning::save_person_skill(&c, &crate::planning::PersonSkillInput { person_id: p.into(), skill: "Water purification".into(), level, need: None, maslow_tier: None, last_practiced: None, notes: None }).unwrap();
    skill(&dad, 3);
    skill(&girl, 1); // Novice is not a working knowledge
    let s = &what_they_bring(&c, &dad, TODAY).unwrap().specialties[0];
    assert_eq!((s.skill.as_str(), s.others.len(), s.want), ("Water purification", 0, 2));
    // The goal counts itself as others reach Practiced.
    let g = crate::planning::save_goal(
        &c,
        None,
        &crate::planning::GoalInput { title: "Share water purification".into(), target_date: "2027-02-21".into(), target_amount: Some(2.0), target_unit: Some("people".into()), measure: Some(s.measure.clone()), ..Default::default() },
        TODAY,
    )
    .unwrap();
    skill(&friend, 2);
    let goal = crate::planning::goals(&c, TODAY).unwrap().into_iter().find(|x| x.id == g).unwrap();
    assert_eq!(goal.progress_pct.round(), 50.0, "one of two");

    // The report: idleness from 6, vital roles, the specialty, chores as encouragement.
    let r = crate::reports::build::build(&c, "orientation", TODAY).unwrap();
    let ex = r.exceptions.join(" | ");
    assert!(ex.contains("Clara has no role taken up yet"), "{ex}");
    assert!(!ex.contains("Felix has no role") && !ex.contains("Baby has no role"), "no flag under 6");
    assert!(!ex.contains("Jacob has no role"), "the steward serves in every setting: {ex}");
    assert!(ex.contains("No one in the household has taken up the role of medic"), "{ex}");
    assert!(!ex.contains("role of steward and coordinator"), "Jacob holds it");
    assert!(ex.contains("Jacob's water purification is known by 1 of the 2 others wanted"), "{ex}");
    let share = r.recommendations.iter().find(|x| x.measure.is_some()).unwrap();
    assert_eq!((share.target_amount, share.target_unit.as_deref()), (Some(2.0), Some("people")));
    assert!(r.sections.iter().any(|s| s.title == "Ages 4 and 5: chores to encourage" && s.note.as_deref().unwrap().contains("Felix")));
    assert!(r.sources[0].contains("O*NET 30.3"));
}

/// Walk-through F3 (author, 2026-12-08): a 75-year-old who needs care was offered Runner and helper and Water steward.
#[test]
fn someone_who_needs_care_is_not_offered_running_or_hauling() {
    let (c_dir, c) = db();
    let _keep = c_dir;
    let gran = member(&c, "Ruth", "1951-03-01");
    let before: Vec<String> = what_they_bring(&c, &gran, TODAY).unwrap().roles.into_iter().map(|r| r.key).collect();
    assert!(before.contains(&"water".to_string()) && before.contains(&"runner".to_string()), "{before:?}");
    c.execute("UPDATE person SET needs_care = 1 WHERE id = ?1", [&gran]).unwrap();
    let after: Vec<String> = what_they_bring(&c, &gran, TODAY).unwrap().roles.into_iter().map(|r| r.key).collect();
    assert!(!after.iter().any(|k| matches!(k.as_str(), "water" | "runner" | "caregiver" | "builder")), "{after:?}");
    assert!(after.contains(&"steward".to_string()) && after.contains(&"teacher".to_string()), "{after:?}");
}
