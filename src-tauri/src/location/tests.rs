use super::*;
use crate::crypto::DbKey;
use crate::db;

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    (dir, c)
}

#[test]
fn a_town_and_state_find_a_zip_even_for_a_small_town() {
    // Bennington, NE (about 2,000 people) is under the 2,500 of "Towns in reach", and still found.
    let hits = find_town("bennington", Some("ne"));
    assert_eq!(hits[0].town, "Bennington");
    assert_eq!(hits[0].state, "Nebraska, United States");
    assert!(hits[0].zip.starts_with("680"), "a ZIP near Omaha: {}", hits[0].zip);
    assert!(hits[0].miles < 5.0);
    // Without a state, every state's Springfield; a whole-name match comes before a name that starts with it.
    let s = find_town("Springfield", None);
    assert!(s.len() > 3 && s.iter().all(|h| h.town == "Springfield"));
    assert!(find_town("Oma", Some("NE")).iter().any(|h| h.town == "Omaha"));
    assert!(find_town("x", None).is_empty(), "two letters at least");
    assert!(find_town("Nowhereville", Some("NE")).is_empty());
}

#[test]
fn a_zip_says_which_town_it_is_near() {
    let z = zip_place("68102").unwrap();
    // Bennington's own ZIP is Bennington, not the big city next door.
    assert_eq!(zip_place("68007").unwrap().town, "Bennington");
    assert_eq!((z.town.as_str(), z.state.as_str()), ("Omaha", "NE"));
    assert!(zip_place("00000").is_err());
    assert!(zip_place("abc").is_err());
}

#[test]
fn a_temporary_zip_overrides_home_until_cleared() {
    let (_d, c) = fresh();
    assert_eq!(whereabouts(&c).unwrap().working_zip, None);
    set_home(&c, "68102").unwrap();
    assert_eq!(whereabouts(&c).unwrap().working_zip.as_deref(), Some("68102"));
    set_current(&c, Some("80202")).unwrap();
    let w = whereabouts(&c).unwrap();
    assert_eq!(w.working_zip.as_deref(), Some("80202"));
    assert!(w.current.unwrap().state.starts_with("Colorado"));
    assert!(w.current_since.is_some());
    assert!(set_current(&c, Some("99999")).is_err(), "a ZIP not in the list is refused");
    set_current(&c, None).unwrap();
    let w = whereabouts(&c).unwrap();
    assert_eq!(w.working_zip.as_deref(), Some("68102"));
    assert!(w.current.is_none());
}

// ------------------------------------------------------------- batch W

use super::grid::{from_usng, parse_coords, to_dms, to_usng};
use super::here;

#[test]
fn the_national_grid_matches_the_reference_library_both_ways() {
    // (lat, lon, grid) from the proj4js "mgrs" library, to the meter.
    let cases = [
        (38.8895, -77.0353, "18S UJ 23478 06483"), // the Washington Monument, the USNG example
        (41.2627, -96.0535, "14T QL 46833 72107"),
        (61.2181, -149.9003, "6V UN 44247 90536"),
        (19.4326, -99.1332, "14Q MG 86017 48700"),
        (64.1835, -51.7216, "22W DS 64937 17661"),
        (21.3069, -157.8583, "4Q FJ 18417 56542"),
        (8.9824, -79.5199, "17P PK 62708 93234"),
        (49.2827, -123.1207, "10U DV 91221 58889"),
        (45.5017, -73.5673, "18T XR 11928 39683"),
    ];
    for (lat, lon, g) in cases {
        assert_eq!(to_usng(lat, lon).as_deref(), Some(g), "{lat}, {lon}");
        let (la, lo) = from_usng(g).unwrap();
        assert!((la - lat).abs() < 0.0001 && (lo - lon).abs() < 0.0001, "{g} → {la}, {lo}");
    }
    // Fewer digits: the center of the square.
    let (la, lo) = from_usng("18S UJ 2348 0648").unwrap();
    assert!((la - 38.8895).abs() < 0.001 && (lo + 77.0353).abs() < 0.001);
    assert!(from_usng("18S UJ 123").is_none(), "an odd number of digits");
    assert!(from_usng("Omaha").is_none());
}

#[test]
fn coordinates_are_read_as_people_write_them() {
    let near = |a: Option<(f64, f64)>, b: (f64, f64)| a.is_some_and(|a| (a.0 - b.0).abs() < 0.0002 && (a.1 - b.1).abs() < 0.0002);
    assert!(near(parse_coords("41.2627, -96.0535"), (41.2627, -96.0535)));
    assert!(near(parse_coords("41.2627 N 96.0535 W"), (41.2627, -96.0535)));
    assert!(near(parse_coords("41° 15′ 46″ N, 96° 3′ 13″ W"), (41.26278, -96.05361)));
    assert!(near(parse_coords("41 15 46 N 96 3 13 W"), (41.26278, -96.05361)));
    // In North America an unsigned longitude is west.
    assert!(near(parse_coords("41.2627 96.0535"), (41.2627, -96.0535)));
    assert!(parse_coords("91, 10").is_none());
    assert!(parse_coords("hello").is_none());
    assert_eq!(to_dms(41.26278, -96.05361), "41° 15′ 46″ N, 96° 3′ 13″ W");
}

#[test]
fn any_north_american_place_can_be_found() {
    // Canada's full six-character postal codes, typed any way.
    let abee = here::locate("t0a0a0", None).unwrap();
    assert_eq!(abee.len(), 1);
    assert!(abee[0].label.starts_with("T0A 0A0 (Abee, Alberta, Canada)"), "{}", abee[0].label);
    // Five digits can be a U.S. ZIP and a Mexican code at once: both are offered.
    let both = here::locate("01020", None).unwrap();
    assert!(both.iter().any(|s| s.country == "US") && both.iter().any(|s| s.country == "MX"), "{both:?}");
    // Towns across the borders, the biggest first; a region narrows them.
    let t = here::locate("Toronto", None).unwrap();
    assert_eq!(t[0].region.as_deref(), Some("CA-ON"));
    let v = here::find_towns("Victoria", Some("CA-BC"));
    assert!(!v.is_empty() && v.iter().all(|s| s.region.as_deref() == Some("CA-BC")));
    assert_eq!(here::locate("Belmopan", None).unwrap()[0].country, "BZ");
    assert!(here::locate("Springfield, Illinois", None).unwrap().iter().all(|s| s.label.contains("Illinois")));
    // Coordinates and a grid reference.
    assert_eq!(here::locate("18S UJ 23478 06483", None).unwrap()[0].kind, "grid");
    assert_eq!(here::locate("41.2627, -96.0535", None).unwrap()[0].kind, "coords");
    assert!(here::locate("Nowhereville", None).is_err());
    // The nearest town says which way: a point east of Bennington, NE.
    let n = here::nearest_town(41.3676, -96.12).unwrap();
    assert!(n.direction.contains("east of Bennington"), "{}", n.direction);
}

#[test]
fn where_am_i_says_how_far_home_and_the_meeting_points_are_and_how_far_we_can_walk() {
    let (_d, c) = fresh();
    crate::templates::sync(&c).unwrap();
    here::set_home(&c, "68102").unwrap();
    crate::emergency::save_plan(&c, None, &crate::emergency::PlanInput { title: "Flood".into(), meet_far: Some("Bennington, Nebraska".into()), steps: vec!["Go".into()], ..Default::default() }).unwrap();
    // At home: no leg home; the meeting point is read as a town and measured.
    let w = here::where_now(&c, "2026-11-24").unwrap();
    assert!(!w.away && w.to_home.is_none());
    assert!(w.usng.as_deref().is_some_and(|g| g.starts_with("15T")));
    let m = &w.meeting[0];
    assert!(m.found.as_deref().is_some_and(|f| f.starts_with("Bennington")) && m.leg.as_ref().is_some_and(|l| l.miles > 5.0 && l.miles < 20.0), "{m:?}");
    // Broken down near Fremont, NE, on foot.
    let at = here::locate("41.4333, -96.4981", None).unwrap().remove(0);
    here::set_current(&c, Some(&at)).unwrap();
    let w = here::where_now(&c, "2026-11-24").unwrap();
    assert!(w.away);
    let home = w.to_home.unwrap();
    assert!(home.direction == "east" || home.direction == "southeast", "{}", home.direction);
    assert!(home.miles > 20.0 && home.miles < 35.0, "{}", home.miles);
    assert!(w.nearest.unwrap().label.starts_with("Fremont"));
    // Adults alone walk 20 km a day; a child under 10 halves it.
    assert_eq!(w.pace.km_per_day, here::DAY_KM);
    crate::household::save(&c, None, &crate::household::PersonInput { name: "Felix".into(), birth_date: Some("2023-12-20".into()), ..Default::default() }, "2026-11-24").unwrap();
    let p = here::pace(&c, "2026-11-24").unwrap();
    assert_eq!(p.km_per_day, here::SLOW_DAY_KM);
    assert!(p.set_by.contains("Felix"));
    let reach = here::on_foot(&c, "2026-11-24", 3.0).unwrap();
    assert!((reach.range_miles - p.miles_per_day * 3.0).abs() < 0.01);
    // Back home.
    here::set_current(&c, None).unwrap();
    assert!(!here::where_now(&c, "2026-11-24").unwrap().away);
    // A Canadian home postal code is accepted too.
    here::set_home(&c, "T0A 0A0").unwrap();
    assert_eq!(code_place("T0A 0A0").unwrap().town, "Abee");
}

#[test]
fn a_days_walk_finds_the_towns_next_door_and_says_which_town_we_are_in() {
    // From downtown Council Bluffs, IA, a day's walk (12.4 miles of road, about 10 in a straight line).
    let z = crate::bugout::towns::zip_point("51501").unwrap();
    let r = crate::bugout::towns::in_reach_from(z, "51501", 12.4).unwrap();
    assert!(r.near.as_deref().is_some_and(|n| n.contains("Council Bluffs")), "{:?}", r.near);
    let found: Vec<String> = r.directions.iter().filter_map(|d| d.town.as_ref().map(|t| t.name.clone())).collect();
    assert!(!found.is_empty(), "the towns next door: Omaha, Carter Lake, Bellevue...");
    assert!(!found.iter().any(|t| t == "Council Bluffs"), "the town we are in is not 'in reach'");
}
