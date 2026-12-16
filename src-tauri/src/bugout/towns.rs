//! Towns in reach (user, 2026-11-21): from the household's ZIP code, the farthest sizable
//! town a vehicle can reach in each of 8 directions (N, NE, E, SE, S, SW, W, NW), all offline.
//!
//! Data (U.S. Census Bureau, public domain; built by tools/towns-convert):
//!   data/reference/zcta.tsv   ZIP code tabulation areas, 2024 Gazetteer (internal point).
//!   data/reference/towns.tsv  incorporated places of 2,500+ people, 2024 Gazetteer
//!                             points with the Vintage 2024 population estimates.
//! Size scale (user, 2026-11-21: small towns are close-knit and may not welcome outsiders in a
//! severe emergency): small town 2,500 to 9,999 (2,500 = the Census urban threshold), town
//! 10,000 to 49,999 (10,000 = the OMB micropolitan core), city 50,000 to 249,999 (50,000 =
//! the OMB metropolitan core), large city 250,000 or more (my choice). A SUBURB is a town in a
//! metro area of 500,000+ that isn't one of its OMB principal cities (July 2023 delineation).
//! Road miles are estimated as straight-line miles × a circuity factor. Ballou, Rahardja and
//! Sakai (2002), "Selected country circuity factors for road travel distance estimation",
//! Transportation Research Part A 36(9): 843-848, give about 1.20 for U.S. roads, with
//! estimates up to 1.25; the higher figure is used, so reach is never overstated (user:
//! conservative assumptions). Short trips and rivers or hills can run longer still.

use super::bad;
use crate::db::{self, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::sync::OnceLock;

pub const CIRCUITY: f64 = 1.25;
/// "Sizable": 10,000 people or more. A direction with none in reach falls back to the
/// largest-reach town of 2,500 or more (the Census urban threshold).
pub const SIZABLE: i64 = 10_000;
const EARTH_MI: f64 = 3_958.8;
/// The map-reading manual in the Library (data/manuals/manifest.json).
pub const MAP_GUIDE_KEY: &str = "manual-fm-21-26";
pub const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

struct Town {
    /// "US", "CA", "MX"... (batch W: all North America).
    country: String,
    /// The state or province ("NE", "ON", "JAL"), or the country code where there is none.
    state: String,
    name: String,
    lat: f64,
    lon: f64,
    pop: i64,
    metro: Option<String>,
}

/// Size on the scale: 1 small town, 2 town, 3 city, 4 large city.
pub fn size_of(pop: i64) -> (u8, &'static str) {
    match pop {
        p if p >= 250_000 => (4, "Large city"),
        p if p >= 50_000 => (3, "City"),
        p if p >= 10_000 => (2, "Town"),
        _ => (1, "Small town"),
    }
}

fn towns() -> &'static [Town] {
    static T: OnceLock<Vec<Town>> = OnceLock::new();
    T.get_or_init(|| {
        include_str!("../../../data/reference/towns.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some(Town {
                    country: "US".into(),
                    state: c.first()?.to_string(),
                    name: c.get(1)?.to_string(),
                    lat: c.get(2)?.parse().ok()?,
                    lon: c.get(3)?.parse().ok()?,
                    pop: c.get(4)?.parse().ok()?,
                    metro: c.get(5).map(|s| s.trim()).filter(|s| !s.is_empty()).map(String::from),
                })
            })
            .chain(
                // Beyond the 50 states: towns of 2,500 or more (the same urban threshold) from GeoNames.
                crate::location::na::places().iter().filter(|p| p.pop >= 2_500).map(|p| Town {
                    country: p.country.clone(),
                    state: p.region.rsplit('-').next().unwrap_or(&p.country).to_string(),
                    name: p.name.clone(),
                    lat: p.lat,
                    lon: p.lon,
                    pop: p.pop,
                    metro: None,
                }),
            )
            .collect()
    })
}

/// A ZIP code's center point. The table is sorted by ZIP, so this is a binary search.
pub fn zip_point(zip: &str) -> Option<(f64, f64)> {
    let z = zctas();
    z.binary_search_by(|r| r.0.as_str().cmp(zip)).ok().map(|i| (z[i].1, z[i].2))
}

/// Every ZIP code tabulation area's internal point, sorted by ZIP.
pub fn zctas() -> &'static [(String, f64, f64)] {
    static Z: OnceLock<Vec<(String, f64, f64)>> = OnceLock::new();
    Z.get_or_init(|| {
        include_str!("../../../data/reference/zcta.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some((c.first()?.to_string(), c.get(1)?.parse().ok()?, c.get(2)?.parse().ok()?))
            })
            .collect()
    })
}

/// Great-circle miles and the initial bearing (degrees from north) from a to b.
pub fn distance_bearing(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (la1, lo1, la2, lo2) = (a.0.to_radians(), a.1.to_radians(), b.0.to_radians(), b.1.to_radians());
    let dla = la2 - la1;
    let dlo = lo2 - lo1;
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    let d = 2.0 * EARTH_MI * h.sqrt().asin();
    let y = dlo.sin() * la2.cos();
    let x = la1.cos() * la2.sin() - la1.sin() * la2.cos() * dlo.cos();
    (d, (y.atan2(x).to_degrees() + 360.0) % 360.0)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reached {
    pub name: String,
    pub state: String,
    /// "US", "CA", "MX"...: outside the U.S. distances also show in kilometers.
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub pop: i64,
    pub straight_miles: f64,
    pub road_miles: f64,
    /// Its elevation (the nearest ZIP area center), and the climb (+) or drop (-) from the starting point, in feet.
    pub feet: Option<f64>,
    pub climb_feet: Option<f64>,
    /// Under 10,000 people: the best there was in that direction.
    pub small: bool,
    /// 1 to 4 on the size scale, and its name.
    pub size: u8,
    pub size_label: String,
    /// A suburb: the metro area it belongs to.
    pub suburb_of: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Direction {
    pub dir: String,
    pub town: Option<Reached>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub zip: String,
    pub lat: f64,
    pub lon: f64,
    pub range_miles: f64,
    pub circuity: f64,
    /// The starting point's elevation, in feet.
    pub feet: Option<f64>,
    pub directions: Vec<Direction>,
    /// The town the starting point is in or nearest ("In Council Bluffs, Iowa, United States";
    /// "1.8 miles southeast of Bennington, ..."), so a short walk that reaches no other town
    /// still says where it is (author, 2026-11-24).
    pub near: Option<String>,
    /// The Library's map-reading manual, to open from a town.
    pub map_guide_id: String,
}

/// The farthest sizable town within `range_miles` of road in each of 8 directions.
pub fn in_reach(zip: &str, range_miles: f64) -> Result<Reach, InvError> {
    let zip = zip.trim();
    if zip.len() != 5 || !zip.chars().all(|c| c.is_ascii_digit()) {
        return Err(bad("Enter a 5-digit ZIP code."));
    }
    let home = zip_point(zip).ok_or_else(|| bad("That ZIP code isn't in the Census ZIP list (some ZIPs for P.O. boxes or single buildings aren't). Try a nearby one."))?;
    in_reach_from(home, zip, range_miles)
}

/// The same, from any point in North America ("Where am I now"), labeled for the table.
pub fn in_reach_from(home: (f64, f64), label: &str, range_miles: f64) -> Result<Reach, InvError> {
    if range_miles <= 0.0 {
        return Err(bad("This vehicle has no range yet: enter its mpg and tank."));
    }
    let reach = range_miles / CIRCUITY;
    // The town the point is in: never listed as a town "in reach".
    let near = crate::location::here::nearest_town(home.0, home.1);
    let in_town = near.as_ref().filter(|n| n.miles < 3.0).map(|n| n.label.split(',').next().unwrap_or("").to_string());
    // Skip towns at the doorstep: 5 miles by car, but on foot (a short range) a tenth of the reach,
    // at least half a mile, so a day's walk still finds the towns next door.
    let min = (reach * 0.1).clamp(0.5, 5.0);
    // Best per direction: (sizable first, then farthest).
    let mut best: [Option<(bool, f64, &Town)>; 8] = Default::default();
    for t in towns() {
        let (d, b) = distance_bearing(home, (t.lat, t.lon));
        if !(min..=reach).contains(&d) || (in_town.as_deref() == Some(t.name.as_str()) && d < 5.0) {
            continue;
        }
        let i = ((b / 45.0).round() as usize) % 8;
        let cand = (t.pop >= SIZABLE, d, t);
        let better = match &best[i] {
            None => true,
            Some((s, bd, _)) => (cand.0, cand.1) > (*s, *bd),
        };
        if better {
            best[i] = Some(cand);
        }
    }
    let home_feet = crate::location::elevation_near(home.0, home.1);
    let directions = DIRS
        .iter()
        .zip(best.iter())
        .map(|(dir, b)| Direction {
            dir: dir.to_string(),
            town: b.map(|(sizable, d, t)| Reached {
                size: size_of(t.pop).0,
                size_label: size_of(t.pop).1.into(),
                suburb_of: t.metro.clone(),
                name: t.name.clone(),
                state: t.state.clone(),
                country: t.country.clone(),
                lat: t.lat,
                lon: t.lon,
                pop: t.pop,
                straight_miles: d,
                road_miles: d * CIRCUITY,
                feet: crate::location::elevation_near(t.lat, t.lon),
                climb_feet: crate::location::elevation_near(t.lat, t.lon).zip(home_feet).map(|(a, b)| a - b),
                small: !sizable,
            }),
        })
        .collect();
    let near = near.map(|n| format!("{} ({})", n.direction, n.label));
    Ok(Reach { feet: home_feet, near, zip: label.into(), lat: home.0, lon: home.1, range_miles, circuity: CIRCUITY, directions, map_guide_id: crate::knowledge::seed_id(MAP_GUIDE_KEY) })
}

const KEY: &str = "home_zip";

pub fn home_zip(conn: &Connection) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [KEY], |r| r.get(0)).optional()?)
}

pub fn set_home_zip(conn: &Connection, zip: &str) -> Result<(), InvError> {
    if zip_point(zip.trim()).is_none() {
        return Err(bad("Enter a 5-digit ZIP code from the Census ZIP list."));
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![KEY, zip.trim(), now_iso()],
    )?;
    db::log_change(conn, "settings", None, "updated", "Home ZIP code set")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omaha_zip_reaches_lincoln_southwest_and_not_beyond_the_range() {
        let p = zip_point("68102").unwrap();
        assert!((p.0 - 41.26).abs() < 0.05 && (p.1 + 95.93).abs() < 0.05);
        assert!(zip_point("00000").is_none());
        // Omaha to Lincoln is about 50 miles straight, to the southwest.
        let (d, b) = distance_bearing(p, (40.81028, -96.67486));
        assert!((45.0..60.0).contains(&d), "{d}");
        assert!((200.0..250.0).contains(&b), "{b}");
        // 100 road miles = 80 straight: Lincoln (300,000 people) is the farthest sizable town SW... or one beyond it within 80.
        let r = in_reach("68102", 100.0).unwrap();
        assert_eq!(r.directions.len(), 8);
        for d in &r.directions {
            if let Some(t) = &d.town {
                assert!(t.straight_miles <= 80.0 + 1e-9 && t.road_miles <= 100.0 + 1e-9, "{t:?}");
            }
        }
        // 400 road miles west: North Platte (about 255 straight) is in reach; Denver (about 480) is not.
        let r = in_reach("68102", 400.0).unwrap();
        let w = r.directions.iter().find(|d| d.dir == "W").unwrap().town.as_ref().unwrap();
        assert!(w.pop >= SIZABLE && w.straight_miles <= 320.0, "{w:?}");
        assert!(!r.directions.iter().any(|d| d.town.as_ref().is_some_and(|t| t.name == "Denver")));
        assert!(in_reach("6810", 100.0).is_err());
        assert_eq!(size_of(2_500), (1, "Small town"));
        assert_eq!(size_of(10_000).0, 2);
        assert_eq!(size_of(489_265), (4, "Large city"));
        // Council Bluffs is a suburb of Omaha; Lincoln (its own metro) and Omaha (a principal city) are not.
        let cb = towns().iter().find(|t| t.name == "Council Bluffs" && t.state == "IA").unwrap();
        assert_eq!(cb.metro.as_deref(), Some("Omaha, NE-IA"));
        assert!(towns().iter().filter(|t| t.state == "NE" && (t.name == "Omaha" || t.name == "Lincoln")).all(|t| t.metro.is_none()));
        assert!(in_reach("68102", 0.0).is_err());
    }

    /// Each town in reach gives its elevation and the climb from home (author, 2026-12-08).
    #[test]
    fn towns_in_reach_give_their_elevation_and_the_climb_from_home() {
        let r = in_reach("68102", 600.0).unwrap();
        let home = r.feet.unwrap();
        assert!((home - 1004.0).abs() < 50.0, "{home}");
        let west = r.directions.iter().find(|d| d.dir == "W").and_then(|d| d.town.clone()).unwrap();
        let (f, c) = (west.feet.unwrap(), west.climb_feet.unwrap());
        assert!((c - (f - home)).abs() < 1e-9 && c > 1000.0, "{west:?}");
    }
}
