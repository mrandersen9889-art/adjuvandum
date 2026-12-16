use super::*;

/// The ten choices match the source's Table 2 (Bellemare and Shearer 2006), difference column included.
#[test]
fn the_ten_choices_match_the_source_table() {
    let c = choices();
    assert_eq!(c.len(), 10);
    assert_eq!(c[1].a, "2/10 of $20.00, 8/10 of $16.00");
    assert_eq!(c[1].b, "2/10 of $38.50, 8/10 of $1.00");
    assert_eq!(c[9].a, "10/10 of $20.00");
    let diffs: Vec<f64> = c.iter().map(|x| x.difference).collect();
    assert_eq!(diffs, vec![11.70, 8.30, 5.00, 1.60, -1.80, -5.10, -8.50, -11.80, -15.20, -18.50]);
}

#[test]
fn severity_and_bands_follow_the_written_rule() {
    assert_eq!(severity(None, 14), 1);
    assert_eq!(severity(Some((10, 2)), 14), 2);
    assert_eq!(severity(Some((5, 2)), 14), 3);
    assert_eq!(severity(Some((10, 1)), 14), 3);
    assert_eq!(severity(Some((5, 1)), 14), 4);
    assert_eq!(severity(Some((3, 1)), 14), 5);
    assert_eq!(band(3), "low");
    assert_eq!(band(6), "moderate");
    assert_eq!(band(9), "high");
    assert_eq!(band(10), "very high");
}

/// Parameters to assessment: the tolerance sets the case and length, the register ranks the
/// scenarios, a response above the tolerance is flagged, and an adult's check reads as the source says.
#[test]
fn the_register_flows_from_the_tolerance() {
    let c = crate::practice::open("2026-12-07").unwrap();
    let t = save_tolerance(&c, &Tolerance { tolerance: Some("cautious".into()), case: "best".into(), length: "short".into() }).unwrap();
    assert_eq!((t.case.as_str(), t.length.as_str()), ("worst", "long"), "a new tolerance sets its preset");
    let t = save_tolerance(&c, &Tolerance { tolerance: Some("cautious".into()), case: "likely".into(), length: "long".into() }).unwrap();
    assert_eq!(t.case, "likely", "then each can be changed");

    let r = register(&c, "2026-12-07").unwrap();
    assert!(r.entries.len() >= 12);
    assert_eq!(r.accepts, "low");
    // Unrated scenarios are not "all well" in the Risk report (author, 2026-12-07).
    let rep = crate::reports::build8::risk(&c, "2026-12-07").unwrap();
    assert!(rep.exceptions.iter().any(|e| e.contains("no likelihood rated")), "{:?}", rep.exceptions);
    let id = r.entries.iter().find(|e| e.severity >= 2).expect("something fails in the practice household").scenario.clone();
    save_entry(&c, &EntryInput { scenario: id.clone(), likelihood: Some("highly_likely".into()), response: Some("accept".into()), ..Default::default() }).unwrap();
    let r = register(&c, "2026-12-07").unwrap();
    assert_eq!(r.entries[0].scenario, id, "the only rated risk ranks first");
    assert_eq!(r.entries[0].within_tolerance, Some(false));
    assert!(r.entries[0].warning.as_deref().unwrap().starts_with("Accepted, but"));
    assert!(save_entry(&c, &EntryInput { scenario: id, likelihood: Some("often".into()), ..Default::default() }).is_err());

    let adult = r.attitudes[0].person_id.clone();
    save_attitude(&c, &adult, "AAAAABBBBB", "2026-12-07").unwrap();
    let a = attitudes(&c, "2026-12-07").unwrap().into_iter().find(|a| a.person_id == adult).unwrap();
    assert_eq!((a.safe, a.consistent, a.lean.as_deref(), a.r_range.as_deref()), (Some(5), Some(true), Some("risk averse"), Some("0.15 < r < 0.41")));
    save_attitude(&c, &adult, "ABABABABAB", "2026-12-07").unwrap();
    assert_eq!(attitudes(&c, "2026-12-07").unwrap().into_iter().find(|a| a.person_id == adult).unwrap().consistent, Some(false));
    assert!(save_attitude(&c, &adult, "AAAA", "2026-12-07").is_err());
    assert!(r.attitudes.iter().all(|a| !a.name.starts_with("Riley")), "the check is for adults");
}
