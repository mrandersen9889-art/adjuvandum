use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::rhythm::tasks::{save_task, TaskInput};

const TODAY: &str = "2026-12-02";

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

fn member(c: &Connection, name: &str, birth: &str) -> String {
    household::save(c, None, &PersonInput { name: name.into(), birth_date: Some(birth.into()), ..Default::default() }, TODAY).unwrap()
}

fn chore(c: &Connection, name: &str, people: &[&str], every: Option<i64>) -> String {
    save_task(
        c,
        None,
        &TaskInput { name: name.into(), kind: "routine".into(), every_days: every, next_due: every.map(|_| "2026-12-01".into()), person_ids: people.iter().map(|s| s.to_string()).collect(), ..Default::default() },
        TODAY,
    )
    .unwrap()
}

fn practice(c: &Connection, person: &str, skill: &str) {
    practice::log_practice(c, &PracticeInput { person_id: person.into(), skill: skill.into(), practiced_on: "2026-11-20".into(), ..Default::default() }).unwrap();
}

#[test]
fn only_children_under_fourteen() {
    let (_d, c) = db();
    let kid = member(&c, "Felix", "2023-12-20");
    let teen = member(&c, "Teen", "2012-11-30");
    let dad = member(&c, "Dad", "1985-01-01");
    assert_eq!(check_child(&c, &kid, TODAY).unwrap(), ("Felix".into(), 2));
    assert!(check_child(&c, &teen, TODAY).unwrap_err().to_string().contains("under 14. Teen is 14"));
    assert!(check_child(&c, &dad, TODAY).is_err());
    let nobirth = household::save(&c, None, &PersonInput { name: "Baby".into(), ..Default::default() }, TODAY).unwrap();
    assert!(check_child(&c, &nobirth, TODAY).unwrap_err().to_string().contains("birth date"));
    // Kids' corner: every child under 14, oldest first; nobody else.
    let anna = member(&c, "Anna", "2019-05-01");
    assert_eq!(children(&c, TODAY).unwrap(), vec![anna.clone(), kid.clone()]);
    let p = pages(&c, TODAY).unwrap();
    assert_eq!(p.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["Anna", "Felix"]);
    // One child cannot mark another's chore.
    let jp_chore = chore(&c, "Feed the cat", &[&kid], Some(1));
    assert!(chore_done(&c, &anna, &jp_chore, TODAY).unwrap_err().to_string().contains("not on this page"));
    assert!(chore_done(&c, &teen, &jp_chore, TODAY).is_err());
    chore_done(&c, &kid, &jp_chore, TODAY).unwrap();
}

#[test]
fn the_page_shows_only_their_own_chores_late_first() {
    let (_d, c) = db();
    let kid = member(&c, "Anna", "2017-05-01");
    let other = member(&c, "Ben", "2018-05-01");
    chore(&c, "Feed the chickens", &[&kid], Some(1)); // due 12-01: late
    chore(&c, "Water the garden", &[&kid], None);
    chore(&c, "Ben's job", &[&other], Some(1));
    chore(&c, "Nobody's", &[], Some(1));
    let p = page(&c, &kid, TODAY).unwrap();
    let names: Vec<&str> = p.chores.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Feed the chickens", "Water the garden"]);
    assert!(p.chores[0].overdue);
}

#[test]
fn marking_a_chore_done_runs_it_once_a_day() {
    let (_d, c) = db();
    let kid = member(&c, "Anna", "2017-05-01");
    let other = member(&c, "Ben", "2018-05-01");
    let feed = chore(&c, "Feed the chickens", &[&kid], Some(1));
    let bens = chore(&c, "Ben's job", &[&other], Some(1));
    chore_done(&c, &kid, &feed, TODAY).unwrap();
    let p = page(&c, &kid, TODAY).unwrap();
    assert!(p.chores[0].done_today && !p.chores[0].overdue);
    assert_eq!(p.chores[0].next_due.as_deref(), Some("2026-12-03"));
    assert!(chore_done(&c, &kid, &feed, TODAY).unwrap_err().to_string().contains("Already done today"));
    assert!(chore_done(&c, &kid, &bens, TODAY).unwrap_err().to_string().contains("not on this page"));
    let note: String = c.query_row("SELECT notes FROM task_run WHERE task_id = ?1", [&feed], |r| r.get(0)).unwrap();
    assert_eq!(note, "Done by Anna (kids' mode)");
}

#[test]
fn skills_show_with_a_first_step_and_weapons_never_show() {
    let (_d, c) = db();
    let kid = member(&c, "Anna", "2017-05-01");
    practice(&c, &kid, "Knot tying");
    practice(&c, &kid, "Firearm safety");
    let p = page(&c, &kid, TODAY).unwrap();
    let names: Vec<&str> = p.skills.iter().map(|s| s.skill.as_str()).collect();
    assert!(!names.iter().any(|n| n.to_lowercase().contains("firearm")), "{names:?}");
    assert!(practiced(&c, &kid, "Firearm safety", TODAY).is_err());
    assert!(hidden_skill("Anything", Some("Security and Protection")));
    assert!(!hidden_skill("Knot tying", Some("Navigation and Outdoor Skills")));
}

#[test]
fn saying_they_practiced_moves_the_date() {
    let (_d, c) = db();
    let kid = member(&c, "Anna", "2017-05-01");
    practice(&c, &kid, "Knot tying");
    let skill = page(&c, &kid, TODAY).unwrap().skills[0].skill.clone();
    practiced(&c, &kid, &skill, TODAY).unwrap();
    let s = &page(&c, &kid, TODAY).unwrap().skills[0];
    assert!(s.practiced_today);
    assert_eq!(s.level_name, "Novice");
    assert!(practiced(&c, &kid, "Blacksmithing", TODAY).unwrap_err().to_string().contains("not on this page"));
}

#[test]
fn a_chore_must_name_household_members_that_exist() {
    let (_d, c) = db();
    let r = save_task(&c, None, &TaskInput { name: "x".into(), kind: "routine".into(), person_ids: vec!["nobody".into()], ..Default::default() }, TODAY);
    assert!(r.unwrap_err().to_string().contains("no longer in the household"));
}
