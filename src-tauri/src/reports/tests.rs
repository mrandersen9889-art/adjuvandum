//! Reports: the template, the CSV and the PDF (Phase 8 "done when": every report
//! exports to all three formats; PDFs print correctly on light paper in grayscale).

use super::*;
use crate::crypto::DbKey;

fn db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    (dir, c)
}

/// Every object the cross-reference table points at starts where it says.
fn check_pdf(b: &[u8]) -> usize {
    assert!(b.starts_with(b"%PDF-1.4"));
    assert!(b.ends_with(b"%%EOF
"));
    // One char per byte, so string positions are byte offsets.
    let s: String = b.iter().map(|&x| if x < 128 { x as char } else { '~' }).collect();
    let start: usize = s.rsplit("startxref
").next().unwrap().lines().next().unwrap().parse().unwrap();
    assert!(s[start..].starts_with("xref
"));
    let lines: Vec<&str> = s[start..].lines().collect();
    let count: usize = lines[1].split(' ').nth(1).unwrap().parse().unwrap();
    for (i, l) in lines[3..2 + count].iter().enumerate() {
        let off: usize = l[..10].parse().unwrap();
        assert!(s[off..].starts_with(&format!("{} 0 obj", i + 1)), "object {} at {off}", i + 1);
    }
    // Grayscale only: no color operators (rg, RG, k, K) anywhere in the page content.
    for op in [" rg
", " RG
", " rg ", " RG ", " k
", " K
"] {
        assert!(!s.contains(op), "color operator {op:?} found");
    }
    s.matches("/Type /Page ").count()
}

#[test]
fn every_report_builds_and_exports_to_csv_pdf_and_html() {
    let (_d, c) = db();
    for info in list() {
        let r = build::build(&c, &info.key, "2026-11-21").unwrap();
        assert_eq!(r.title, info.title);
        let csv = csv::bytes(&r).unwrap();
        assert!(csv.starts_with(b"\xEF\xBB\xBF"), "UTF-8 with a byte order mark");
        assert!(String::from_utf8(csv[3..].to_vec()).unwrap().contains("Needs action"), "exceptions first");
        assert!(check_pdf(&pdf::bytes(&r)) >= 1, "{}", info.key);
        assert!(html(&[r]).contains("<h2>Needs action</h2>"));
    }
    assert_eq!(list().len(), 58); // 55 + Risk (2026-12-07) + Meals and rations, Bug-Out Test runs (2026-12-15)
    // Every report says how to read it.
    for info in list() {
        assert!(!build::how_to_read_of(&c, &info.key).is_empty(), "{} has no How to read this", info.key);
    }
    assert_eq!(list().iter().filter(|r| r.binder).map(|r| r.key.as_str()).collect::<Vec<_>>(), ["readiness", "locations", "medical", "plans", "core", "focal"]);
}

#[test]
fn a_long_table_runs_onto_more_pages_with_wrapped_cells_and_odd_characters() {
    let mut t = Table::new(&["Item", "Note", "Qty"], &[false, false, true]);
    for i in 0..120 {
        t.row(vec![format!("Item {i} (crème fraîche) \u{2014} \u{201C}quoted\u{201D}"), "A long note that has to wrap across several lines of the cell because it is long. ".repeat(2), i.to_string()]);
    }
    let r = Report {
        key: "x".into(),
        title: r"Test (with parentheses) \ and backslash".into(),
        group: "Readiness".into(),
        made_on: "2026-11-21".into(),
        purpose: "Testing.".into(),
        exceptions: vec!["One thing needs action.".into()],
        recommendations: vec![rec("Fix the one thing (crème fraîche \u{2014} \u{201C}quoted\u{201D}).", "inventory", Some("Fix it".into()))],
        sections: vec![Section { title: "Big table".into(), table: Some(t), ..Default::default() }],
        trend: Some(Trend {
            title: "Days".into(),
            unit: "days".into(),
            series: vec![Series { label: "Food".into(), points: vec![("2026-09-01".into(), 10.0), ("2026-10-01".into(), 14.0), ("2026-11-01".into(), 12.5)] }],
            since_last: vec![("Food".into(), -1.5)],
        }),
        sources: vec!["FEMA".into()],
        how_to_read: vec!["Read it top down.".into()],
    };
    let pages = check_pdf(&pdf::bytes(&r));
    assert!(pages >= 4, "120 wrapped rows need several pages: {pages}");
}

#[test]
fn snapshots_are_taken_once_a_month_and_daily_during_an_emergency_and_make_a_trend() {
    let (_d, c) = db();
    assert_eq!(take_due(&c, "2026-10-05").unwrap(), 1);
    assert_eq!(take_due(&c, "2026-10-20").unwrap(), 0, "one a month");
    assert_eq!(take_due(&c, "2026-11-02").unwrap(), 1);
    crate::emergency::start(&c, Some("power_outage"), "likely", "2026-11-03").unwrap();
    assert_eq!(take_due(&c, "2026-11-03").unwrap(), 1, "a daily one during the emergency");
    assert_eq!(take_due(&c, "2026-11-03").unwrap(), 0);
    assert_eq!(take_due(&c, "2026-11-04").unwrap(), 1);
    assert_eq!(snapshots(&c, "monthly", 24).unwrap().len(), 2);
    assert_eq!(snapshots(&c, "daily", 24).unwrap().iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["2026-11-03", "2026-11-04"]);
    let t = trend(&c, "Goals", "goals", &[("Active", &|s: &Snapshot| Some(s.goals_active as f64))]).unwrap().unwrap();
    assert_eq!(t.series[0].points.len(), 2);
    assert_eq!(t.since_last, [("Active".to_string(), 0.0)]);
    // With no household yet there are no figures, so the readiness report draws no line.
    assert!(build::build(&c, "readiness", "2026-11-04").unwrap().trend.is_none());
}


#[test]
fn reports_on_a_real_household_put_what_needs_action_first() {
    use crate::inventory::{create_entry, reduce, LotInput, ProductInput};
    let (_d, c) = db();
    const TODAY: &str = "2026-11-21";
    let kaia = crate::household::save(
        &c,
        None,
        &crate::household::PersonInput { name: "Kaia".into(), sex: Some("female".into()), birth_date: Some("1990-06-01".into()), allergies: Some("Penicillin".into()), ..Default::default() },
        TODAY,
    )
    .unwrap();
    let food = ProductInput {
        name: "Rice".into(),
        category_id: "ca000000-0000-4000-8000-000000000001".into(),
        subcategory_id: Some(crate::templates::subcategory_id(1, "Dry goods")),
        critical: true,
        attributes: Some(serde_json::json!({ "servings_per_container": 20, "calories": 160 })),
        ..Default::default()
    };
    let rice = create_entry(&c, &food, Some(&LotInput { quantity: 3.0, acquired_on: "2026-01-01".into(), expires_on: Some("2026-12-01".into()), date_type: Some("best_by".into()), ..Default::default() }), &[]).unwrap();
    reduce(&c, &rice, 1.0, "spoiled", "2026-11-10", None, None).unwrap();
    let med = ProductInput { name: "Ibuprofen".into(), category_id: "ca000000-0000-4000-8000-000000000002".into(), ..Default::default() };
    create_entry(&c, &med, Some(&LotInput { quantity: 1.0, acquired_on: "2026-01-01".into(), expires_on: Some("2026-12-10".into()), date_type: Some("use_by".into()), ..Default::default() }), &[]).unwrap();
    crate::planning::save_cert(&c, None, &crate::planning::CertInput { person_id: kaia.clone(), kind: "cpr".into(), expires_on: Some("2026-12-15".into()), ..Default::default() }).unwrap();
    crate::planning::save_goal(
        &c,
        None,
        &crate::planning::GoalInput { title: "Two weeks of water".into(), start_date: Some("2026-01-01".into()), target_date: "2026-12-31".into(), progress_pct: Some(10.0), ..Default::default() },
        TODAY,
    )
    .unwrap();

    let ex = |k: &str| build::build(&c, k, TODAY).unwrap().exceptions.join(" | ");
    assert!(ex("expiry").contains("Rice: 2 each, expires 2026-12-01"), "{}", ex("expiry"));
    assert!(build::build(&c, "expiry", TODAY).unwrap().sections.iter().any(|s| s.title == "Waste log, the last year" && s.table.as_ref().is_some_and(|t| t.rows[0][3] == "spoiled")));
    assert!(ex("medical").contains("Ibuprofen: expires 2026-12-10"));
    let med_r = build::build(&c, "medical", TODAY).unwrap();
    assert_eq!(med_r.sections[0].table.as_ref().unwrap().rows[0][1], "Penicillin");
    assert!(ex("skills").contains("Kaia: CPR expiring soon (2026-12-15)"), "{}", ex("skills"));
    assert!(ex("goals").contains("Two weeks of water: Behind"), "{}", ex("goals"));
    assert!(ex("shopping").contains("Two weeks") || build::build(&c, "shopping", TODAY).unwrap().sections[1].lines[0].starts_with("Two weeks of water"));
    assert!(ex("locations").contains("Rice (critical) is all in one place"), "{}", ex("locations"));
    assert!(ex("plans").contains("No out-of-town contact is named"));
    assert_eq!(ex("readiness"), "Finish Kaia's profile (needs height, weight): needs are estimated until then. | This month's check-in (morale, health, relationships, faith) isn't done yet.");
    // Every report still makes a valid PDF and CSV with real data.
    for info in list() {
        let r = build::build(&c, &info.key, TODAY).unwrap();
        if let Ok(dir) = std::env::var("ADJ_SAMPLE_DIR") { std::fs::write(format!("{dir}/{}.pdf", info.key), pdf::bytes(&r)).unwrap(); }
        check_pdf(&pdf::bytes(&r));
        csv::bytes(&r).unwrap();
    }

    // Batch R: every report with something to act on recommends what to do,
    // where it's done, and (for most) the goal it can become.
    for info in list() {
        let r = build::build(&c, &info.key, TODAY).unwrap();
        if r.exceptions.is_empty() {
            assert!(r.recommendations.is_empty(), "{}", info.key);
            assert!(html(&[r]).contains(ALL_WELL));
            continue;
        }
        assert!(!r.recommendations.is_empty(), "{} has needs but no recommendation", info.key);
        for x in &r.recommendations {
            let s = x.screen.as_deref().unwrap();
            assert!(!screen_name(s).is_empty(), "{}: unknown screen {s}", info.key);
            assert_eq!(x.place.as_deref(), Some(screen_name(s)));
            assert!(!x.because.is_empty() || x.goal.is_none(), "{}: a goal needs its reason", info.key);
        }
        let text = String::from_utf8(csv::bytes(&r).unwrap()[3..].to_vec()).unwrap();
        assert!(text.contains("Recommendations"), "{}", info.key);
        assert!(html(&[r]).contains("<h2>Recommendations</h2>"));
    }
    let loc = build::build(&c, "locations", TODAY).unwrap();
    let x = loc.recommendations.iter().find(|x| x.text.starts_with("Move part of Rice")).expect("a recommendation for Rice in one place");
    assert_eq!((x.screen.as_deref(), x.goal.as_deref()), (Some("inventory"), Some("Rice: kept in two places")));
    assert!(x.because.contains("all in one place"));
    // The same action for several exceptions is listed once.
    let rd = build::build(&c, "readiness", TODAY).unwrap();
    assert_eq!(rd.recommendations.iter().filter(|x| x.screen.as_deref() == Some("household")).count(), 1);
    // Kinds of situation: each "The household has" cell links to its source.
    let dm = build::build(&c, "domains", TODAY).unwrap();
    let t = dm.sections[0].table.as_ref().unwrap();
    assert_eq!(t.links.iter().map(|l| (l.row, l.col, l.screen.as_str())).collect::<Vec<_>>(), [(0, 3, "plans"), (1, 3, "skills"), (2, 3, "readiness"), (3, 3, "plans")]);
}

#[test]
fn monthly_check_ins_trap_alerts_and_the_binder_reports() {
    use super::matters::*;
    let (_d, c) = db();
    let today = crate::db::now_iso()[..10].to_string();
    // Check-ins: one a month, notes and 1-5 ratings; shown beside the readiness numbers.
    assert!(checkins(&c, &today).unwrap().due);
    assert!(save_checkin(&c, &Checkin { month: today[..7].into(), ..Default::default() }).is_err(), "something must be said");
    assert!(save_checkin(&c, &Checkin { month: today[..7].into(), morale: Some(6), ..Default::default() }).is_err());
    save_checkin(&c, &Checkin { month: today[..7].into(), morale: Some(4), faith_note: Some("Rosary nightly".into()), ..Default::default() }).unwrap();
    save_checkin(&c, &Checkin { month: today[..7].into(), morale: Some(3), faith_note: Some("Rosary nightly".into()), ..Default::default() }).unwrap();
    let ck = checkins(&c, &today).unwrap();
    assert!(!ck.due && ck.recent.len() == 1 && ck.this_month.unwrap().morale == Some(3), "saving again replaces the month");
    let r = build::build(&c, "readiness", &today).unwrap();
    let s = r.sections.iter().find(|s| s.title == "Monthly check-ins").unwrap();
    assert_eq!(s.table.as_ref().unwrap().rows[0][1], "3/5");
    assert_eq!(s.table.as_ref().unwrap().rows[0][4], "Rosary nightly");

    // Traps: none at first; rule beating after a repeated snooze; drift after a lowered target.
    assert!(traps(&c, &today).unwrap().is_empty());
    for (i, why) in ["payday", "still waiting"].iter().enumerate() {
        c.execute(
            "INSERT INTO reminder_ack (id, reminder_key, title, tier, action, on_date, until, reason, created_at, modified_at)
             VALUES (?1, 'reorder:x', 'Restock: Rice', 'warning', 'snooze', ?2, ?2, ?3, ?4, ?4)",
            rusqlite::params![format!("ack{i}"), today, why, crate::db::now_iso()],
        )
        .unwrap();
    }
    crate::planning::save_settings(&c, &crate::planning::Settings { purpose: None, target_rung_days: 90, checkin_days: 14 }).unwrap();
    crate::planning::save_settings(&c, &crate::planning::Settings { purpose: None, target_rung_days: 14, checkin_days: 14 }).unwrap();
    let keys: Vec<String> = traps(&c, &today).unwrap().into_iter().map(|t| t.key).collect();
    assert_eq!(keys, ["drift", "rule_beating"], "{keys:?}");
    // Shifting the burden: ten things bought, no skill practiced, nothing produced.
    for i in 0..10 {
        let p = crate::inventory::ProductInput { name: format!("Thing {i}"), category_id: "ca000000-0000-4000-8000-000000000008".into(), ..Default::default() };
        crate::inventory::create_entry(&c, &p, Some(&crate::inventory::LotInput { quantity: 1.0, acquired_on: today.clone(), date_type: Some("none".into()), ..Default::default() }), &[]).unwrap();
    }
    assert!(traps(&c, &today).unwrap().iter().any(|t| t.key == "shifting_burden"));
    assert!(build::build(&c, "honesty", &today).unwrap().exceptions.iter().any(|e| e.starts_with("Trap: Shifting the burden")));

    // The binder carries the four household reports, and a plan change asks for a reprint.
    let html = crate::knowledge::binder::html(&c, None, &today).unwrap();
    for t in ["Emergency plans and drills", "Readiness dashboard", "Inventory by location", "Medicines and medical safety"] {
        assert!(html.contains(&format!("<h1>{t}</h1>")), "{t}");
    }
    crate::knowledge::binder::mark_printed(&c).unwrap();
    // Times are kept to the second: start from a clean log and a print in the past.
    c.execute("DELETE FROM change_log", []).unwrap();
    c.execute("UPDATE app_meta SET value = '2000-01-01T00:00:00Z' WHERE key = 'binder_printed_at'", []).unwrap();
    assert!(!crate::knowledge::binder::status(&c).unwrap().reports_changed);
    crate::emergency::network::save_route(&c, None, &crate::emergency::network::RouteInput { name: "North".into(), goes_to: "meet_far".into(), ..Default::default() }).unwrap();
    assert!(crate::knowledge::binder::status(&c).unwrap().reports_changed);
    assert!(crate::knowledge::binder::reminder(&c).unwrap().unwrap().detail.contains("plans, people or places"));
}

#[test]
fn redundancies_chiefs_and_thresholds_batch_a() {
    use crate::emergency::{save_role, RoleInput};
    let (_d, c) = db();
    let today = "2026-11-22";
    let mk = |n: &str, head: bool| crate::household::save(&c, None, &crate::household::PersonInput { name: n.into(), birth_date: Some("1990-01-01".into()), head_of_household: head, ..Default::default() }, today).unwrap();
    let jacob = mk("Jacob", true);
    let kate = mk("Kaia", true);
    let role = |p: &str, duty: &str, lead: bool| save_role(&c, None, &RoleInput { plan_id: None, person_id: p.into(), duty: duty.into(), detail: None, lead }).unwrap();
    role(&jacob, "children", true);
    role(&kate, "children", false);
    role(&jacob, "shutoffs", true);
    role(&kate, "shutoffs", true);
    let r = build::build(&c, "redundancies", today).unwrap();
    // Children is vital: 1 backup of 2 wanted. Shutoffs: 1 backup of 1, fine.
    assert!(r.exceptions.iter().any(|e| e.starts_with("Gets the children (Every plan): 1 backup of 2")), "{:?}", r.exceptions);
    assert!(r.exceptions.iter().any(|e| e.starts_with("Gets the medicine (Every plan): nobody")), "{:?}", r.exceptions);
    assert!(!r.exceptions.iter().any(|e| e.contains("shutoff")), "{:?}", r.exceptions);
    // With 1 backup wanted for vital duties, children is fine.
    thresholds::set(&c, "vital_backups", Some(1.0)).unwrap();
    assert!(!build::build(&c, "redundancies", today).unwrap().exceptions.iter().any(|e| e.contains("children (Every plan)")));
    assert!(thresholds::set(&c, "vital_backups", Some(9.0)).is_err(), "out of range");
    assert!(thresholds::set(&c, "reduced_rations", Some(50.0)).is_err(), "fixed");
    // Too many chiefs: two leads for the shutoffs; two people in charge of a household of two is fine (1 per 3, rounded up = 1? no: ceil(2/3) = 1).
    let ch = build::build(&c, "chiefs", today).unwrap();
    assert!(ch.exceptions.iter().any(|e| e.contains("has 2 leads: Jacob, Kaia")), "{:?}", ch.exceptions);
    assert!(ch.exceptions.iter().any(|e| e.starts_with("2 people lead duties in a household of 2")), "{:?}", ch.exceptions);
    // Judgments: the changed value is listed.
    let j = build::build(&c, "judgments", today).unwrap();
    assert!(j.exceptions.iter().any(|e| e.starts_with("Backups for a vital duty or need is set to 1 backups")), "{:?}", j.exceptions);
    thresholds::set(&c, "vital_backups", None).unwrap();
    assert!(build::build(&c, "judgments", today).unwrap().exceptions.is_empty());
    // In memory: a death leaves an open duty, listed until handed over.
    let left = crate::household::stages::record_death(&c, &jacob, "2026-11-01", None, today).unwrap();
    let m = build::build(&c, "memory", today).unwrap();
    assert!(m.sections.iter().any(|s| s.title == "In memory of Jacob"));
    assert!(!m.exceptions.is_empty());
    for l in left.iter().filter(|l| l.ref_id.is_some()) {
        crate::household::stages::take_over(&c, &l.kind, l.ref_id.as_ref().unwrap(), &kate).unwrap();
    }
    assert!(build::build(&c, "memory", today).unwrap().exceptions.is_empty());
}

#[test]
fn the_calling_lists_report_names_gaps_and_who_children_stay_with() {
    let (_d, c) = db();
    let r = build::build(&c, "calling", "2026-11-24").unwrap();
    assert!(r.exceptions.iter().any(|e| e.contains("Add the household first")), "{:?}", r.exceptions);
    assert!(r.exceptions.iter().any(|e| e.contains("No out-of-town contact")));
    assert!(r.sections.iter().any(|s| s.title == "1. The household, in calling order"));
    assert!(r.sections.iter().any(|s| s.title == "Channels and times"));
}

// ------------------------------------------------------------- batch E

#[test]
fn batch_e_reports_read_the_household_as_it_is() {
    let (_d, c) = db();
    const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
    let today = "2026-11-24";
    // A neighbor who has helped twice and never been helped back.
    let ruth = crate::people::save(&c, None, &crate::people::ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("yes".into()), ..Default::default() }).unwrap();
    for d in ["2026-10-01", "2026-11-01"] {
        crate::people::log_help(&c, &crate::people::HelpInput { person_id: ruth.clone(), direction: "received".into(), on_date: d.into(), what: "Lent a generator".into(), hours: None, notes: None }).unwrap();
    }
    // One meeting point only.
    crate::emergency::save_plan(&c, None, &crate::emergency::PlanInput { title: "Ice storm".into(), meet_near: Some("The oak by the mailbox".into()), steps: vec!["Fill the bathtub".into()], ..Default::default() }).unwrap();

    let r = build::build(&c, "reciprocity", today).unwrap();
    assert!(r.exceptions.iter().any(|e| e.contains("Ruth has helped 2 times")), "{:?}", r.exceptions);
    assert!(r.sources.iter().any(|s| s.contains("q. 106")), "gratitude, from St Thomas");

    let f = build::build(&c, "focal", today).unwrap();
    assert_eq!(f.exceptions.iter().filter(|e| e.starts_with("No meeting point")).count(), 2);
    assert!(f.exceptions.iter().any(|e| e.contains("not been practiced")));

    let core = build::build(&c, "core", today).unwrap();
    let t = core.sections[0].table.as_ref().unwrap();
    assert_eq!(t.rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), ["Shelter, clothing and fire", "Water", "Basic first aid", "Communication and a plan", "Power and light"]);
    assert!(core.exceptions.iter().any(|e| e.starts_with("Core need: Basic first aid")));
    assert!(core.sections[1].title.contains("supporting 80%"));

    // Eight principles, each scored and described; Game Theory is the eighth, with Gratitude.
    let p = build::build(&c, "principles", today).unwrap();
    let glance = p.sections[0].table.as_ref().unwrap();
    assert_eq!(glance.rows.len(), 8);
    assert_eq!(glance.rows[7][0..2], ["Game Theory".to_string(), "Gratitude".to_string()]);
    assert_eq!(p.sections.len(), 9, "the glance, then one section per principle");
    assert!(p.sections[8].lines.iter().any(|l| l.starts_with("Score:")), "a score and a description");
    let one = build::build(&c, "p_gametheory", today).unwrap();
    assert!(one.sections[0].title.starts_with("Game Theory (Gratitude)"));

    let a = build::build(&c, "after", today).unwrap();
    assert_eq!(a.sections[0].title, "No emergency yet");
    let b = build::build(&c, "barter", today).unwrap();
    assert!(b.sections.iter().any(|s| s.title == "Settling a quarrel" && s.lines[0].contains("Matthew 18:15")));
    assert!(b.sources.iter().any(|s| s.contains("q. 77")), "the just price");
}

#[test]
fn the_longevity_report_ranks_items_and_names_the_weakest_with_a_lower_tech_way() {
    let (_d, c) = db();
    let sub: String = c.query_row("SELECT id FROM subcategory WHERE name = 'Cooking'", [], |r| r.get(0)).unwrap();
    for n in ["Nonstick frying pan", "Cast iron skillet"] {
        let p = crate::inventory::ProductInput { name: n.into(), category_id: "ca000000-0000-4000-8000-000000000003".into(), subcategory_id: Some(sub.clone()), ..Default::default() };
        crate::inventory::create_entry(&c, &p, None, &[]).unwrap();
    }
    let r = build::build(&c, "longevity", "2026-11-24").unwrap();
    let by = r.sections.iter().find(|s| s.title == "Longevity by subcategory").unwrap().table.as_ref().unwrap();
    assert_eq!(by.rows[0][1], "Cast iron skillet", "longest-lasting first");
    assert!(r.sections.iter().any(|s| s.title == "The Adjuvandum Longevity Standard"));
    assert!(!r.sections.iter().any(|s| s.note.as_deref().is_some_and(|n| n.contains("not built yet"))));
    assert!(r.sources.iter().any(|s| s.contains("FoodKeeper")));
}

#[test]
fn favorite_reports_keep_their_order_and_drop_unknown_keys() {
    let (_d, c) = db();
    assert!(favorites(&c).unwrap().is_empty());
    set_favorite(&c, "readiness", true).unwrap();
    set_favorite(&c, "honesty", true).unwrap();
    assert_eq!(set_favorite(&c, "readiness", true).unwrap(), ["honesty", "readiness"], "starring again moves it last");
    assert_eq!(set_favorite(&c, "honesty", false).unwrap(), ["readiness"]);
    assert!(set_favorite(&c, "no-such-report", true).is_err());
    // A report removed in a later version simply drops out.
    c.execute("UPDATE household_setting SET value = '[\"gone\",\"readiness\"]' WHERE key = 'report_favorites'", []).unwrap();
    assert_eq!(favorites(&c).unwrap(), ["readiness"]);
}

#[test]
fn every_defense_skill_is_in_the_skills_library() {
    for (area, skills, _) in super::build5::DEFENSE_AREAS {
        for s in *skills {
            assert!(crate::library::find(s).is_some(), "{area}: \"{s}\" is not in data/reference/skills.json");
        }
    }
}

#[test]
fn every_defense_book_link_opens_a_library_manual() {
    let m: serde_json::Value = serde_json::from_str(include_str!("../../../data/manuals/manifest.json")).unwrap();
    let keys: Vec<&str> = m["guides"].as_array().unwrap().iter().filter_map(|g| g["key"].as_str()).collect();
    for (area, _, _) in super::build5::DEFENSE_AREAS {
        let books = super::build5::DEFENSE_BOOKS.iter().find(|(a, _)| a == area).unwrap_or_else(|| panic!("{area} has no books")).1;
        assert!(!books.is_empty());
        for (key, title) in books {
            assert!(keys.contains(key), "{area}: {title} ({key}) is not in the manuals manifest");
        }
    }
    let t = super::build5::where_to_learn();
    assert_eq!(t.links.len(), t.rows.len(), "every book row links");
    assert!(t.links.iter().all(|l| l.screen == "library" && l.guide.is_some() && l.col == 1));
}

#[test]
fn defense_readiness_counts_two_people_as_covered_and_lists_trusted_help() {
    let (_d, c) = db();
    const NEIGHBORS: &str = "c0000000-0000-4000-8000-000000000003";
    let today = "2026-11-25";
    let mk = |n: &str| crate::household::save(&c, None, &crate::household::PersonInput { name: n.into(), birth_date: Some("1990-01-01".into()), ..Default::default() }, today).unwrap();
    let (jacob, kate) = (mk("Jacob"), mk("Kaia"));
    let skill = |p: &str, s: &str, level: i64| {
        crate::planning::save_person_skill(&c, &crate::planning::PersonSkillInput { person_id: p.into(), skill: s.into(), level, ..Default::default() }).unwrap();
    };
    skill(&jacob, "Firearm safety", 4);
    skill(&kate, "Marksmanship", 3);
    skill(&jacob, "Logistics and supply lines", 3);
    skill(&kate, "Self-defense", 2);
    let ruth = crate::people::save(&c, None, &crate::people::ContactInput { name: "Ruth".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("yes".into()), ..Default::default() }).unwrap();
    skill(&ruth, "Rescue and personnel recovery", 4);
    let stranger = crate::people::save(&c, None, &crate::people::ContactInput { name: "Vic".into(), circle_id: NEIGHBORS.into(), consent: true, trust: Some("no".into()), ..Default::default() }).unwrap();
    skill(&stranger, "Building search and clearing", 4);

    let r = super::build::build(&c, "defense", today).unwrap();
    let t = r.sections[0].table.as_ref().unwrap();
    let row = |area: &str| t.rows.iter().find(|x| x[0] == area).unwrap().clone();
    assert_eq!(row("Safe arms handling")[3], "Covered");
    assert_eq!(row("Logistics and supply lines")[3], "One person");
    assert_eq!(row("Defense of persons")[3], "Practiced only");
    let rescue = row("Tactics and rescue");
    assert_eq!((rescue[2].as_str(), rescue[3].as_str()), ("Ruth (Rescue and personnel recovery)", "Nobody"), "only trusted help is listed");
    assert!(r.sections[0].note.as_deref().unwrap().starts_with("2 of 8 areas"));
    let needs: Vec<&str> = r.exceptions.iter().map(|e| e.as_str()).collect();
    assert!(needs.contains(&"Logistics and supply lines: only Jacob is proficient."));
    assert!(needs.contains(&"Tactics and rescue: nobody in the household is proficient; there is trusted help outside it."));
    assert!(!needs.iter().any(|n| n.starts_with("Safe arms handling")));
}
