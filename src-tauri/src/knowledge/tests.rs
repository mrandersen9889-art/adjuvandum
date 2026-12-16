//! Phase 4 tests. The two "done when" checks are
//! `a_herb_page_shows_both_evidence_tiers_and_its_links` and
//! `a_fungus_find_cannot_be_saved_until_the_checklist_is_complete`.

use super::finds::{save_find, FindInput};
use super::safety::{MushroomChecks, SafetyAck};
use super::*;
use crate::crypto::DbKey;
use crate::household::{self, PersonInput};
use crate::inventory::{self, LotInput, ProductInput};

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::catalog::sync(&c).unwrap();
    crate::templates::sync(&c).unwrap();
    sync(&c).unwrap();
    (dir, c)
}

fn item(c: &Connection, name: &str) -> String {
    c.query_row("SELECT id FROM catalog_item WHERE name = ?1 AND deleted = 0", [name], |r| r.get(0)).unwrap_or_else(|_| panic!("no catalog item {name}"))
}

fn full_checks(color: &str) -> MushroomChecks {
    MushroomChecks { spore_print: true, spore_print_color: Some(color.into()), base_cup: true, cross_section: true, habitat: true }
}

const MEDICINE: &str = "ca000000-0000-4000-8000-000000000002";

/// Skill families that have no guide or manual yet. Keep this empty; add a family
/// here only with a note on why no public-domain manual exists for it.
const KNOWN_GAPS: &[&str] = &[];

#[test]
fn a_herb_page_shows_both_evidence_tiers_and_its_links() {
    let (_d, c) = fresh();
    let p = herb_page(&c, &item(&c, "Calendula"), None).unwrap();
    let t1: Vec<&str> = p.tier1.iter().map(|x| x.label.as_str()).collect();
    let t2: Vec<&str> = p.tier2.iter().map(|x| x.label.as_str()).collect();
    assert_eq!(t1[0], "Combined clinical rating", "the combined rating leads Tier 1");
    assert!(t1.contains(&"U.S. evidence") && t1.contains(&"WHO monograph") && t1.contains(&"Independent review"));
    assert!(t2.contains(&"EU traditional use") && t2.contains(&"Survival-medicine literature") && t2.contains(&"Field preparation"));
    // Tier 2 is never blended into Tier 1.
    assert!(p.tier1.iter().all(|x| !x.text.starts_with("Traditional use")));
    assert!(p.tier2.iter().any(|x| x.text.starts_with("Traditional use")));
    assert!(p.tier1.iter().all(|x| !x.origin.is_empty()), "every claim names its origin");
    // Its links: substitutes and works-with from the catalog, both ways.
    assert!(p.links.iter().any(|l| l.other_name.starts_with("Plantain")), "{:?}", p.links);
    assert_eq!(p.scientific, vec!["Calendula officinalis"]);

    // A row with both EU kinds splits: well-established to Tier 1, traditional to Tier 2.
    let (w, t) = split_eu("Well-established use: X; Traditional use: Y");
    assert_eq!((w.as_deref(), t.as_deref()), (Some("Well-established use: X"), Some("Traditional use: Y")));

    // Look-alikes appear side by side, with the danger flagged.
    let morel = herb_page(&c, &item(&c, "Morel"), None).unwrap();
    let la = morel.look_alikes.iter().find(|l| l.name == "False morels").expect("false morels linked");
    assert!(la.dangerous);
    assert!(morel.gates.fungus && morel.gates.look_alike.is_some());
}

#[test]
fn look_alike_warnings_become_two_way_links_without_false_matches() {
    let (_d, c) = fresh();
    let linked = |a: &str, b: &str| {
        links::for_entity(&c, "catalog_item", &item(&c, a)).unwrap().iter().any(|l| l.link_type == "look_alike_of" && l.other_name == b)
    };
    for (a, b) in [
        ("Morel", "False morels"),
        ("False morels", "Morel"),
        ("Wild onion, garlic and ramps", "Death camas"),
        ("Chanterelle", "Jack-o'-lantern"),
        ("Pine and spruce needles", "Yew"),
        ("Giant puffball", "Death cap and destroying angels"),
        ("Staghorn sumac", "Poison ivy and poison sumac"),
    ] {
        assert!(linked(a, b), "{a} should be a look-alike of {b}");
    }
    assert!(!linked("Wild onion, garlic and ramps", "Garlic"));
    assert!(!linked("Bee balm (wild bergamot)", "Oregano"));
    assert!(!linked("Deadly Galerina", "Honey (raw)"));
    assert!(crate::catalog::link_check(&c).unwrap().broken.is_empty());
}

#[test]
fn a_fungus_find_cannot_be_saved_until_the_checklist_is_complete() {
    let (_d, c) = fresh();
    let chanterelle = item(&c, "Chanterelle");
    let spore = safety::gates(&c, &chanterelle).unwrap().unwrap().spore_print.expect("chanterelle has a spore print");
    let base = FindInput {
        catalog_item_id: Some(chanterelle.clone()),
        kind: "plant".into(), // a catalog fungus is a fungus whatever the screen says
        found_on: "2026-07-20".into(),
        place: Some("Oak woods by the creek".into()),
        harvested: true,
        safety: SafetyAck { look_alike_seen: true, mushroom: full_checks(&spore), not_foraged: false },
        ..Default::default()
    };
    // Each missing step on its own is refused.
    let mut missing = vec![];
    for i in 0..5 {
        let mut f = base.clone();
        let m = &mut f.safety.mushroom;
        match i {
            0 => m.spore_print = false,
            1 => m.base_cup = false,
            2 => m.cross_section = false,
            3 => m.habitat = false,
            _ => m.spore_print_color = Some("  ".into()),
        }
        missing.push(save_find(&c, &f).is_err());
    }
    assert_eq!(missing, [true; 5]);
    // So is skipping the look-alike warning.
    let mut f = base.clone();
    f.safety.look_alike_seen = false;
    assert!(save_find(&c, &f).is_err());
    // An unidentified mushroom needs the checklist too, and can't be harvested.
    let unknown = FindInput { catalog_item_id: None, kind: "fungus".into(), harvested: false, safety: SafetyAck::default(), ..base.clone() };
    assert!(save_find(&c, &unknown).is_err());
    let unknown = FindInput { harvested: true, safety: SafetyAck { mushroom: full_checks("white"), ..Default::default() }, ..unknown };
    assert!(save_find(&c, &unknown).is_err());

    // Complete: saved, as a fungus.
    let id = save_find(&c, &base).unwrap();
    assert_eq!(finds::find(&c, &id).unwrap().unwrap().kind, "fungus");
    // A spore print that doesn't match can only be a sighting.
    let mut wrong = base.clone();
    wrong.safety.mushroom.spore_print_color = Some("Green".into());
    assert!(save_find(&c, &wrong).is_err());
    wrong.harvested = false;
    assert!(save_find(&c, &wrong).is_ok());

    // The schema itself refuses a fungus row without the checklist, whatever code tries.
    let raw = c.execute(
        "INSERT INTO forage_find (id, catalog_item_id, kind, found_on, created_at, modified_at) VALUES ('x', ?1, 'fungus', '2026-07-20', 'x', 'x')",
        [&chanterelle],
    );
    assert!(raw.is_err(), "the database must refuse a mushroom find without the checklist");
}

#[test]
fn carrot_family_and_dangerous_plants_are_never_foraged() {
    let (_d, c) = fresh();
    for name in ["Fennel seed", "Caraway", "Coriander and cilantro", "Water hemlock", "Poison hemlock"] {
        assert!(safety::gates(&c, &item(&c, name)).unwrap().unwrap().carrot_family, "{name} is carrot family");
    }
    assert!(!safety::gates(&c, &item(&c, "Yarrow")).unwrap().unwrap().carrot_family, "a look-alike's family is not its own");

    let fennel = item(&c, "Fennel seed");
    let harvested = FindInput { catalog_item_id: Some(fennel.clone()), kind: "plant".into(), found_on: "2026-08-01".into(), harvested: true, ..Default::default() };
    let mut f = harvested.clone();
    f.safety.look_alike_seen = true;
    assert!(save_find(&c, &f).unwrap_err().to_string().contains("never foraged"));
    f.harvested = false; // a sighting is fine: knowing where hemlock grows matters
    save_find(&c, &f).unwrap();
    // From the household's own garden (planted, not wild), it can be harvested.
    f.harvested = true;
    f.safety.not_foraged = true;
    let id = save_find(&c, &f).unwrap();
    assert!(finds::find(&c, &id).unwrap().unwrap().garden_grown);

    // Dangerous plants are never harvested, garden or not.
    let hemlock = FindInput {
        catalog_item_id: Some(item(&c, "Poison hemlock")),
        harvested: true,
        safety: SafetyAck { look_alike_seen: true, not_foraged: true, ..Default::default() },
        ..harvested
    };
    assert!(save_find(&c, &hemlock).is_err());
}

#[test]
fn stocking_a_plant_or_fungus_passes_the_same_gates_in_the_backend() {
    let (_d, c) = fresh();
    let lot = LotInput { quantity: 1.0, acquired_on: "2026-11-18".into(), ..Default::default() };
    let fennel = ProductInput { name: "Fennel seed".into(), category_id: MEDICINE.into(), catalog_item_id: Some(item(&c, "Fennel seed")), ..Default::default() };
    let e = inventory::create_entry(&c, &fennel, Some(&lot), &[]).unwrap_err().to_string();
    assert!(e.contains("never foraged") && e.contains("look-alike"), "{e}");
    let ok = ProductInput { safety: Some(SafetyAck { look_alike_seen: true, not_foraged: true, ..Default::default() }), ..fennel };
    let pid = inventory::create_entry(&c, &ok, Some(&lot), &[]).unwrap();
    // Adding stock later meets the gates again.
    assert!(inventory::add_lots(&c, &pid, &lot, &[]).is_err());
    let ack = LotInput { safety: ok.safety.clone(), ..lot.clone() };
    inventory::add_lots(&c, &pid, &ack, &[]).unwrap();

    // A mushroom typed in as a new product, with no catalog link, is still recognized.
    let morel = ProductInput { name: "morels".into(), category_id: MEDICINE.into(), ..Default::default() };
    assert!(inventory::create_entry(&c, &morel, Some(&lot), &[]).unwrap_err().to_string().contains("checklist"));
    // Dangerous rows can't be stocked at all.
    let yew = ProductInput {
        name: "Yew".into(),
        category_id: MEDICINE.into(),
        catalog_item_id: Some(item(&c, "Yew")),
        safety: Some(SafetyAck { look_alike_seen: true, not_foraged: true, mushroom: full_checks("x") }),
        ..Default::default()
    };
    assert!(inventory::create_entry(&c, &yew, Some(&lot), &[]).unwrap_err().to_string().contains("identification only"));
    // Ordinary products are untouched.
    let tape = ProductInput { name: "Duct tape".into(), category_id: MEDICINE.into(), ..Default::default() };
    inventory::create_entry(&c, &tape, Some(&lot), &[]).unwrap();
}

#[test]
fn search_finds_guides_herbs_and_finds_and_is_safe_with_any_input() {
    let (_d, c) = fresh();
    let h = search(&c, "hemlock", 20).unwrap();
    let top = h.iter().find(|x| x.title == "Water hemlock").expect("water hemlock found");
    assert!(top.dangerous && top.label.contains("dangerous"));
    let w = search(&c, "boil bleach", 10).unwrap();
    let titles: Vec<&str> = w.iter().take(2).map(|x| x.title.as_str()).collect();
    assert!(titles.contains(&"Make water safe in an emergency") && titles.contains(&"Water: boil or bleach"), "{w:?}");
    assert!(w[0].snippet.contains('\u{1}'), "matched words are marked");
    assert!(search(&c, "carbon monox", 10).unwrap().iter().any(|x| x.title == "Carbon monoxide safety"), "word starts match");
    // FTS5 syntax typed by accident never errors.
    for q in ["\"", "hemlock\" OR", "NEAR(", "*", "-", "a AND", "'"] {
        search(&c, q, 5).unwrap();
    }
    // Household guides are searchable as soon as they're saved.
    let id = save_guide(&c, None, &GuideInput { kind: "recipe".into(), title: "Grandma's pemmican".into(), body: Some("Tallow and dried venison, Aunt Marta's way".into()), ..Default::default() }).unwrap();
    // A word no seed guide uses (the seed pemmican guide mentions venison too).
    assert_eq!(search(&c, "Marta", 5).unwrap()[0].id, id);
    delete_guide(&c, &id).unwrap();
    assert!(search(&c, "Marta", 5).unwrap().is_empty());
}

#[test]
fn the_usda_scaling_card_is_bundled_and_states_the_apps_arithmetic() {
    // Author, 2026-12-05: the arithmetic lives in a Library card, linked from the entry form.
    let (_d, c) = fresh();
    let (id, title) = seed_refs().remove("usda-scaling-card").expect("bundled by key");
    assert_eq!(title, "How USDA figures are scaled to your serving");
    let body = guide(&c, &id).unwrap().body.unwrap();
    assert!(body.contains("USDA figure per 100 g × your serving in grams ÷ 100"));
    assert!(body.contains("200 × 150 ÷ 100 = about 300 calories"));
    // The same arithmetic as usda::nutrition: per 100 g × serving grams ÷ 100, label first.
    let hit = crate::usda::search("black beans canned", 1).into_iter().next().expect("a USDA food");
    let attrs = serde_json::json!({ "reference_fdc_id": hit.fdc_id, "serving_size_g": 150 });
    let n = crate::usda::nutrition(&attrs);
    let kcal = n.per_serving.iter().find(|v| v.key == "calories").unwrap();
    let per100 = crate::usda::nutrition(&serde_json::json!({ "reference_fdc_id": hit.fdc_id, "serving_size_g": 100 }))
        .per_serving.into_iter().find(|v| v.key == "calories").unwrap().amount.unwrap();
    assert!((kcal.amount.unwrap() - per100 * 150.0 / 100.0).abs() < 1e-9);
    assert_eq!(kcal.from, "usda");
}

#[test]
fn seed_guides_link_to_what_they_need_and_cannot_be_edited() {
    let (_d, c) = fresh();
    assert!(unmatched(&c).unwrap().is_empty(), "every 'needs' names a catalog item: {:?}", unmatched(&c).unwrap());
    let g = guide(&c, &seed_id("water-make-safe")).unwrap();
    assert!(g.row.source.as_deref().unwrap().starts_with("CDC"));
    assert!(g.links.iter().any(|l| l.label == "Needs" && l.other_name == "Unscented household bleach"));
    // Backlink: the bleach shows it is used by the guide.
    let back = links::for_entity(&c, "catalog_item", &item(&c, "Unscented household bleach")).unwrap();
    assert!(back.iter().any(|l| l.label == "Used by" && l.other_name == g.row.title));
    assert!(save_guide(&c, Some(&g.row.id), &GuideInput { kind: "guide".into(), title: "x".into(), ..Default::default() }).is_err());
    assert!(delete_guide(&c, &g.row.id).is_err());
    // Re-syncing (a new catalog) keeps guides and their links.
    c.execute("UPDATE app_meta SET value = 'old' WHERE key = 'knowledge_version'", []).unwrap();
    sync(&c).unwrap();
    assert_eq!(guide(&c, &g.row.id).unwrap().links.len(), g.links.len());
    assert!(crate::catalog::link_check(&c).unwrap().broken.is_empty());
}

#[test]
fn every_skill_family_has_a_guide_or_manual_and_names_are_real() {
    let (_d, c) = fresh();
    let cov = coverage(&c).unwrap();
    let lib = crate::library::library();
    let families: Vec<&str> = lib.entries.iter().map(|e| e.family.as_str()).collect();
    // Every family named by a guide or manual must exist in the skills library.
    for g in seed_guides() {
        for f in &g.families {
            assert!(families.iter().any(|x| x.eq_ignore_ascii_case(f)), "{}: unknown skill family {f}", g.title);
        }
    }
    let gaps: Vec<&str> = cov.iter().filter(|f| f.guides.is_empty()).map(|f| f.family.as_str()).collect();
    // Known gaps, listed so a new one can't slip in unnoticed. Remove a family here once it has a manual.
    let allowed: &[&str] = KNOWN_GAPS;
    let unexpected: Vec<&&str> = gaps.iter().filter(|g| !allowed.contains(g)).collect();
    assert!(unexpected.is_empty(), "skill families with no guide or manual: {unexpected:?}");
}

#[test]
fn household_documents_stay_in_the_database() {
    let (_d, c) = fresh();
    let pdf = b"%PDF-1.4 generator manual".to_vec();
    let id = save_guide(
        &c,
        None,
        &GuideInput {
            kind: "document".into(),
            title: "Generator owner's manual".into(),
            file_name: Some("gen.pdf".into()),
            file_mime: Some("application/pdf".into()),
            file_base64: Some(data_encoding::BASE64.encode(&pdf)),
            ..Default::default()
        },
    )
    .unwrap();
    let (mime, b64) = guide_file(&c, &id).unwrap();
    assert_eq!(mime, "application/pdf");
    assert_eq!(data_encoding::BASE64.decode(b64.as_bytes()).unwrap(), pdf);
    assert_eq!(guide(&c, &id).unwrap().file_size, Some(pdf.len() as i64));
}

#[test]
fn a_can_teach_sign_off_moves_the_learner_up_a_level() {
    let (_d, c) = fresh();
    let jacob = household::save(&c, None, &PersonInput { name: "Jacob".into(), ..Default::default() }, "2026-11-18").unwrap();
    let kate = household::save(&c, None, &PersonInput { name: "Kaia".into(), ..Default::default() }, "2026-11-18").unwrap();
    let ann = household::save(&c, None, &PersonInput { name: "Ann".into(), ..Default::default() }, "2026-11-18").unwrap();
    crate::planning::save_person_skill(&c, &crate::planning::PersonSkillInput { person_id: jacob.clone(), skill: "Water purification".into(), level: 4, ..Default::default() }).unwrap();
    crate::planning::save_person_skill(&c, &crate::planning::PersonSkillInput { person_id: ann.clone(), skill: "Water purification".into(), level: 2, ..Default::default() }).unwrap();
    let g = guide(&c, &seed_id("water-make-safe")).unwrap();
    let level = |p: &str| {
        crate::planning::person_skills(&c).unwrap().into_iter().find(|s| s.person_id == p && s.skill == "Water purification").map(|s| s.level)
    };

    // Kaia practices: she's added at Novice, with only some steps done.
    let half = practice::PracticeInput {
        person_id: kate.clone(),
        skill: "water purification".into(),
        guide_id: Some(g.row.id.clone()),
        practiced_on: "2026-11-18".into(),
        minutes: Some(40),
        steps_done: g.practice_checklist[..2].to_vec(),
        ..Default::default()
    };
    let log = practice::log_practice(&c, &half).unwrap();
    assert_eq!(level(&kate), Some(1));
    assert!(practice::sign_off(&c, &log, &jacob, "2026-11-18").unwrap_err().to_string().contains("Not every practice step"));

    let full = practice::PracticeInput { steps_done: g.practice_checklist.clone(), ..half };
    let log = practice::log_practice(&c, &full).unwrap();
    assert!(practice::sign_off(&c, &log, &kate, "2026-11-18").is_err(), "no one signs off their own practice");
    assert!(practice::sign_off(&c, &log, &ann, "2026-11-18").unwrap_err().to_string().contains("Can teach"), "Ann is only Practiced");
    assert_eq!(practice::sign_off(&c, &log, &jacob, "2026-11-18").unwrap(), 2);
    // The guide lists who knows its skill, from Skills alone: no link added by hand.
    let people: Vec<(String, String)> = guide(&c, &g.row.id).unwrap().people.into_iter().map(|p| (p.person, p.level_name)).collect();
    assert_eq!(people[0], ("Jacob".to_string(), "Can teach".to_string()));
    assert!(people.contains(&("Kaia".to_string(), "Practiced".to_string())));
    assert_eq!(level(&kate), Some(2), "Novice → Practiced");
    assert!(practice::sign_off(&c, &log, &jacob, "2026-11-18").is_err(), "once only");
    let row = practice::logs(&c).unwrap().into_iter().find(|r| r.id == log).unwrap();
    assert_eq!((row.signed_off_by.as_deref(), row.level_before, row.level_after), (Some("Jacob"), Some(1), Some(2)));
    assert!(practice::delete_log(&c, &log).is_err(), "signed-off sessions stay in the record");
}

#[test]
fn herb_cautions_are_checked_against_the_household() {
    let (_d, c) = fresh();
    household::save(&c, None, &PersonInput { name: "Kaia".into(), allergies: Some("Ragweed, peanuts".into()), ..Default::default() }, "2026-11-18").unwrap();
    let p = herb_page(&c, &item(&c, "Calendula"), None).unwrap();
    assert!(p.household_warnings.iter().any(|w| w.contains("Kaia") && w.contains("Ragweed")), "{:?}", p.household_warnings);
}

#[test]
fn the_binder_numbers_sections_and_asks_for_a_reprint_after_changes() {
    let (_d, c) = fresh();
    let html = binder::html(&c, None, "2026-11-18").unwrap();
    assert!(html.contains("§1") && html.contains("Water: boil or bleach") && html.contains("Know on sight"));
    assert!(html.contains("(see §"), "cross-references become section numbers");
    assert!(html.contains(photos::NEVER_PROOF));
    assert!(binder::reminder(&c).unwrap().is_none(), "never printed: no reprint prompt");
    binder::mark_printed(&c).unwrap();
    assert!(binder::reminder(&c).unwrap().is_none());
    // A change after printing brings the prompt (timestamps are to the second).
    c.execute("UPDATE app_meta SET value = '2000-01-01T00:00:00Z' WHERE key = 'binder_printed_at'", []).unwrap();
    c.execute("UPDATE guide SET modified_at = '1999-01-01T00:00:00Z'", []).unwrap();
    save_guide(&c, None, &GuideInput { kind: "note".into(), title: "Where the shutoff valve is".into(), ..Default::default() }).unwrap();
    let r = binder::reminder(&c).unwrap().expect("reprint prompt");
    assert!(r.detail.contains("Where the shutoff valve is"));
    // One quick card on its own.
    let card = binder::html(&c, Some(&[seed_id("co-card")]), "2026-11-18").unwrap();
    assert!(card.contains("Carbon monoxide: never indoors") && !card.contains("Know on sight"));
}

#[test]
fn household_photos_are_stored_encrypted_and_credited() {
    let (_d, c) = fresh();
    let morel = item(&c, "Morel");
    let png = data_encoding::BASE64.encode(b"\x89PNG fake");
    assert!(photos::add_photo(&c, &photos::PhotoInput { catalog_item_id: Some(morel.clone()), mime: "text/html".into(), base64: png.clone(), ..Default::default() }).is_err());
    let id = photos::add_photo(
        &c,
        &photos::PhotoInput { catalog_item_id: Some(morel.clone()), mime: "image/png".into(), base64: png, taken_on: Some("2026-05-02".into()), place: Some("North ridge".into()), ..Default::default() },
    )
    .unwrap();
    let list = photos::for_item(&c, &morel, None).unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].credit.contains("North ridge"));
    assert!(photos::photo_data(&c, &format!("household:{id}"), None).unwrap().starts_with("data:image/png;base64,"));
    assert!(photos::photo_data(&c, "bundled:../../keys.json", None).is_err(), "only manifest names");
    photos::delete_photo(&c, &id).unwrap();
    assert!(photos::for_item(&c, &morel, None).unwrap().is_empty());
}

#[test]
fn a_goal_or_task_lists_what_to_read_for_its_skill_families() {
    let (_d, c) = fresh();
    // Families are suggested from the name, saved with the goal, and checked.
    let title = "Practice pressure canning";
    let fams = crate::library::suggest_families(title);
    assert_eq!(fams[0], "Food Preservation");
    let g = crate::planning::GoalInput { title: title.into(), target_date: "2027-06-01".into(), families: vec!["food preservation".into()], ..Default::default() };
    crate::planning::save_goal(&c, None, &g, "2026-11-21").unwrap();
    assert_eq!(crate::planning::goals(&c, "2026-11-21").unwrap()[0].families, ["Food Preservation"], "the library's spelling");
    let bad = crate::planning::GoalInput { families: vec!["Juggling".into()], ..g };
    assert!(crate::planning::save_goal(&c, None, &bad, "2026-11-21").is_err());

    // Every recommendation serves one of the families; a title naming canning ranks first.
    let r = reads(&c, &["Food Preservation".into()], title).unwrap();
    assert!(!r.is_empty());
    assert!(r.iter().all(|x| x.families == ["Food Preservation"]));
    assert!(r[0].row.title.to_lowercase().contains("can"), "first: {}", r[0].row.title);
    // Serving two of the families outranks serving one.
    let two = reads(&c, &["Carpentry".into(), "General Workshop".into()], "Build a shed").unwrap();
    let n = |x: &Read| x.families.len();
    assert!(two.windows(2).all(|w| n(&w[0]) >= n(&w[1])));
    assert!(reads(&c, &[], title).unwrap().is_empty());

    // Tasks keep their families too.
    let t = crate::rhythm::tasks::TaskInput { name: "Monthly generator test".into(), kind: "maintenance".into(), families: vec!["Power and Energy".into()], ..Default::default() };
    crate::rhythm::tasks::save_task(&c, None, &t, "2026-11-21").unwrap();
    assert_eq!(crate::rhythm::tasks::tasks(&c, "2026-11-21").unwrap()[0].families, ["Power and Energy"]);
}

#[test]
fn every_manual_sits_on_one_shelf_of_the_order_of_knowledge() {
    let (_d, c) = fresh();
    let b = branches();
    assert_eq!(b.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), [
        "Sacred Theology", "The Arts of Learning", "Theoretical Knowledge", "Practical Knowledge", "Productive Knowledge"
    ]);
    assert!(b.iter().all(|b| !b.definition.is_empty() && !b.basis.is_empty()));
    // Every manual's topic names a branch, one of its subjects, and (if any) one of its sections.
    let topics: Vec<String> = c.prepare("SELECT topic FROM guide WHERE kind = 'manual' AND deleted = 0").unwrap()
        .query_map([], |r| r.get::<_, Option<String>>(0)).unwrap().map(|t| t.unwrap().expect("every manual has a shelf")).collect();
    assert!(topics.len() > 300);
    for t in &topics {
        let parts: Vec<&str> = t.split(" › ").collect();
        let br = b.iter().find(|x| x.name == parts[0]).unwrap_or_else(|| panic!("{t}: no branch"));
        let sub = br.subjects.iter().find(|s| s.name == parts[1]).unwrap_or_else(|| panic!("{t}: no subject"));
        match parts.get(2) {
            Some(sec) => assert!(sub.sections.iter().any(|s| s == sec), "{t}: no section"),
            // A subject may have a cross-list section beside its own unsectioned books.
            None => assert!(sub.sections.iter().all(|s| sub.also.iter().any(|a| &a.section == s)), "{t}: a subject with sections needs one"),
        }
    }
    // The seven liberal arts stay whole, under the Arts of Learning.
    let quad = &b[1].subjects.iter().find(|s| s.name == "The Quadrivium").unwrap().sections;
    assert_eq!(quad, &["Arithmetic", "Geometry", "Music", "Astronomy"]);
}

#[test]
fn cross_listed_books_point_to_real_manuals_on_another_shelf() {
    let (_d, c) = fresh();
    let b = branches();
    let lit = b[1].subjects.iter().find(|s| s.name == "Literature and poetry").unwrap();
    let canon: Vec<_> = lit.also.iter().filter(|a| a.section.starts_with("The Western canon")).collect();
    assert!(canon.len() >= 25, "the ancient and medieval canon is cross-listed");
    assert!(lit.sections.iter().any(|s| s.starts_with("The Western canon")));
    for a in b.iter().flat_map(|b| &b.subjects).flat_map(|s| &s.also) {
        let g = guide(&c, &a.id).unwrap_or_else(|_| panic!("{} is not in the Library", a.key));
        assert!(g.row.topic.is_some(), "{} sits on a shelf of its own", a.key);
    }
    let summa = canon.iter().find(|a| a.key == "manual-summa-17611").expect("the Summa is in the canon list");
    assert_eq!(guide(&c, &summa.id).unwrap().row.topic.as_deref(), Some("Sacred Theology › Doctrine and the catechism"), "listed, not moved");
}

#[test]
fn a_reader_note_opens_the_encyclical_it_cites_in_this_library() {
    let (_d, c) = fresh();
    let note = reader_note_for(&seed_id("manual-mutual-aid")).expect("Kropotkin has a note");
    let hg = note.sources.iter().find(|s| s.title.starts_with("Humani Generis")).unwrap();
    assert_eq!(hg.book_id.as_deref(), Some(seed_id("manual-cotter-humani-generis").as_str()));
    assert!(guide(&c, hg.book_id.as_ref().unwrap()).unwrap().row.title.contains("Humani Generis"));
    let moreno = reader_note_for(&seed_id("manual-moreno-who-shall-survive")).unwrap();
    let cc = moreno.sources.iter().find(|s| s.title.starts_with("Casti Connubii")).unwrap();
    assert!(guide(&c, cc.book_id.as_ref().unwrap()).unwrap().row.title.contains("Casti Connubii"));
}

#[test]
fn an_old_method_carries_its_evidence_note() {
    let (_d, c) = fresh();
    let soil = guide(&c, &seed_id("manual-king-soil")).unwrap();
    let e = soil.evidence.expect("composting and rotation have an evidence note");
    assert_eq!(e.verdict, "supported");
    assert!(e.sources.iter().any(|s| s.country != "United States"), "verified beyond American research");
    let culpeper = guide(&c, &seed_id("manual-culpeper-herbal")).unwrap().evidence.unwrap();
    assert_eq!(culpeper.verdict, "none");
    assert!(culpeper.text.contains("never as a dosing guide"));
    // A book kept for its history, read with care: the Catholic note on evolutionary worldviews.
    let mutual = guide(&c, &seed_id("manual-mutual-aid")).unwrap().reader_note.expect("a reader's note");
    assert!(mutual.text.contains("souls are immediately created by God"));
    assert!(mutual.sources[0].url.contains("humani-generis"));
    // A manual with no old method to check has no note.
    assert!(guide(&c, &seed_id("manual-fema-are-you-ready")).unwrap().evidence.is_none());
}

#[test]
fn search_filters_by_kind_and_by_branch() {
    let (_d, c) = fresh();
    let all = search(&c, "water", 40).unwrap();
    assert!(all.iter().any(|h| h.group == "guides") && all.iter().any(|h| h.group == "manuals"));
    let manuals = search_filtered(&c, "water", Some("manuals"), None, 40).unwrap();
    assert!(!manuals.is_empty() && manuals.iter().all(|h| h.group == "manuals" && h.branch.is_some()));
    let made = search_filtered(&c, "water", Some("manuals"), Some("Productive Knowledge"), 40).unwrap();
    assert!(!made.is_empty() && made.iter().all(|h| h.branch.as_deref() == Some("Productive Knowledge")));
    // Water works sit together under Armament.
    let wells = guide(&c, &seed_id("manual-pc-wells")).unwrap();
    let purify = guide(&c, &seed_id("manual-pc-water-purification")).unwrap();
    assert_eq!(wells.row.topic, purify.row.topic);
    assert!(wells.row.topic.unwrap().starts_with("Productive Knowledge › Armament: building, tools and machines › Water works"));
    assert!(search_filtered(&c, "hemlock", Some("herbs"), None, 10).unwrap().iter().all(|h| h.group == "herbs"));
}

/// Quadragesimo Anno is NOT in the Library (author, 2026-12-04: "just remove Quadragesimo Anno from
/// the app in all its entries"): its English text is the Holy See's, and the Latin is under U.S.
/// copyright until 2027-01-01. Notes may still cite it by name (a citation, not a copy), but none
/// may open it as a book.
#[test]
fn quadragesimo_anno_is_not_in_the_library() {
    let (_d, c) = fresh();
    for key in ["manual-quadragesimo-anno-en", "manual-quadragesimo-anno-aas-1931"] {
        assert!(guide(&c, &seed_id(key)).is_err(), "{key}");
    }
    assert!(!MANUALS_JSON.contains("\"book\": \"manual-quadragesimo"));
    assert!(!MANUALS_JSON.contains("quadragesimo-anno-vatican-en.txt"));
}
