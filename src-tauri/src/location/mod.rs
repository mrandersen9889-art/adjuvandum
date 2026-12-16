//! Where the household is (user, 2026-11-24). The home ZIP is asked at setup and
//! kept in Settings; a temporary ZIP covers a household on the move (Bug Out).
//! Someone who knows the town but not the ZIP types the town and state, and the
//! ZIP nearest the town's center is found offline.
//!
//! Data (U.S. Census Bureau, public domain): data/reference/places.tsv, every
//! Census place of any size in the 50 states and DC, 2024 Gazetteer (built by
//! tools/towns-convert/places.mjs); data/reference/zcta.tsv for ZIP points.
//! A ZIP code tabulation area approximates a ZIP code, and a town may span
//! several ZIPs: the one found is the one nearest the town's center, said so.

#[cfg(test)]
mod tests;
pub mod grid;
pub mod na;
pub mod here;

use crate::bugout::towns::{self, distance_bearing, zip_point};
use crate::inventory::InvError;
use rusqlite::Connection;
use serde::Serialize;
use std::sync::OnceLock;

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

struct Place {
    state: String,
    name: String,
    lat: f64,
    lon: f64,
    /// Land area, square miles: a big city's center can sit miles from its edge.
    sqmi: f64,
}

fn places() -> &'static [Place] {
    static P: OnceLock<Vec<Place>> = OnceLock::new();
    P.get_or_init(|| {
        include_str!("../../../data/reference/places.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some(Place { state: c.first()?.to_string(), name: c.get(1)?.to_string(), lat: c.get(2)?.parse().ok()?, lon: c.get(3)?.parse().ok()?, sqmi: c.get(4)?.parse().ok()? })
            })
            .collect()
    })
}

/// The ZIP whose center is nearest a point, and how far it is.
fn nearest_zip(p: (f64, f64)) -> (String, f64) {
    let mut best = (String::new(), f64::MAX);
    for (z, lat, lon) in towns::zctas() {
        // A cheap box test first: a degree of latitude is about 69 miles.
        if (lat - p.0).abs() > 1.0 || (lon - p.1).abs() > 1.5 {
            continue;
        }
        let d = distance_bearing(p, (*lat, *lon)).0;
        if d < best.1 {
            best = (z.clone(), d);
        }
    }
    if best.0.is_empty() {
        for (z, lat, lon) in towns::zctas() {
            let d = distance_bearing(p, (*lat, *lon)).0;
            if d < best.1 {
                best = (z.clone(), d);
            }
        }
    }
    best
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaceHit {
    pub town: String,
    /// The state, province or country, in words.
    pub state: String,
    /// The ZIP nearest the town's center (U.S.); empty elsewhere until the town is picked.
    pub zip: String,
    /// Miles from the town's center to that ZIP's center.
    pub miles: f64,
    pub lat: f64,
    pub lon: f64,
    pub country: String,
}

/// Towns matching what was typed, across North America (whole name first, then
/// names starting with it, larger first), in one region if given. Up to 10.
/// A U.S. town comes with its nearest ZIP; elsewhere the code is found when picked.
pub fn find_town(query: &str, region: Option<&str>) -> Vec<PlaceHit> {
    // A two-letter U.S. state code still works as a region ("NE" = "US-NE").
    let region = region.map(|r| r.trim().to_uppercase()).filter(|r| !r.is_empty()).map(|r| if r.len() == 2 && r != "US" && na::region_name(&r).is_none() { format!("US-{r}") } else { r });
    here::find_towns(query, region.as_deref())
        .into_iter()
        .map(|s| {
            let (town, rest) = s.label.split_once(", ").map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((s.label.clone(), String::new()));
            let (zip, miles) = if s.country == "US" { nearest_zip((s.lat, s.lon)) } else { (String::new(), 0.0) };
            PlaceHit { town, state: rest, zip, miles: (miles * 10.0).round() / 10.0, lat: s.lat, lon: s.lon, country: s.country }
        })
        .collect()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ZipPlace {
    pub zip: String,
    /// The Census place nearest the ZIP's center: "near Bennington, NE".
    pub town: String,
    pub state: String,
    pub miles: f64,
}

/// Where a ZIP is: the town it falls in or nearest, so a typed ZIP can be
/// checked by eye. Each town is measured in its own radius (from its land
/// area), so downtown Omaha is Omaha, not the small town just across the river.
pub fn zip_place(zip: &str) -> Result<ZipPlace, InvError> {
    let zip = zip.trim();
    let p = zip_point(zip).ok_or_else(|| bad("That is not a ZIP code in the Census ZIP list. Check it, or find it from the town and state."))?;
    let radius = |x: &Place| (x.sqmi / std::f64::consts::PI).sqrt().max(0.5);
    let near: Vec<(&Place, f64, f64)> = places()
        .iter()
        .filter(|x| (x.lat - p.0).abs() < 2.0 && (x.lon - p.1).abs() < 3.0)
        .map(|x| (x, distance_bearing(p, (x.lat, x.lon)).0, radius(x)))
        .collect();
    // Inside a town's circle (with a little slack): the smallest such town, the most
    // specific. Outside every circle: the town whose edge is nearest.
    let inside = near.iter().filter(|x| x.1 <= x.2 * 1.2).min_by(|a, b| a.2.total_cmp(&b.2));
    let edge = || near.iter().min_by(|a, b| (a.1 - a.2).total_cmp(&(b.1 - b.2)));
    let (best, d, _) = *inside.or_else(edge).ok_or_else(|| bad("No town is near that ZIP code."))?;
    Ok(ZipPlace { zip: zip.into(), town: best.name.clone(), state: best.state.clone(), miles: (d * 10.0).round() / 10.0 })
}

// ------------------------------------------------------------ the two places

/// Where a ZIP or North American postal code is, for showing it back.
pub fn code_place(code: &str) -> Option<ZipPlace> {
    let code = na::normalize(code);
    if code.len() == 5 && code.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(z) = zip_place(&code) {
            return Some(z);
        }
    }
    na::postal_lookup(&code).into_iter().next().map(|r| ZipPlace {
        zip: r.code,
        town: r.place,
        state: match na::region_name(&r.region) {
            Some((n, _)) if r.region != r.country => format!("{n}, {}", na::country_name(&r.country)),
            _ => na::country_name(&r.country).to_string(),
        },
        miles: 0.0,
    })
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Whereabouts {
    pub home: Option<ZipPlace>,
    /// Where the household is now, when away: shown as its nearest postal code and town.
    pub current: Option<ZipPlace>,
    pub current_since: Option<String>,
    /// The code to work from: the current one if set, else home (kept for older screens).
    pub working_zip: Option<String>,
    /// The place to work from (Towns in reach, on foot).
    pub working: Option<here::Spot>,
}

pub fn whereabouts(conn: &Connection) -> Result<Whereabouts, InvError> {
    let home_code = towns::home_zip(conn)?;
    let home = home_code.as_deref().and_then(code_place);
    let cur = here::current(conn)?;
    let current = cur.as_ref().map(|(s, _)| {
        let near = here::nearest_town(s.lat, s.lon);
        // "ZIP 68102 (Omaha, NE)" or "T0A 0A0 (Abee, Alberta, Canada)" → the code; otherwise the label.
        let zip = if s.kind == "postal" { s.label.trim_start_matches("ZIP ").split(" (").next().unwrap_or("").to_string() } else { s.label.clone() };
        let miles = 0.0;
        ZipPlace {
            zip,
            town: near.as_ref().map(|n| n.label.split(',').next().unwrap_or("").to_string()).unwrap_or_default(),
            state: near.map(|n| n.label.split_once(", ").map(|x| x.1.to_string()).unwrap_or_default()).unwrap_or_default(),
            miles,
        }
    });
    let current_since = cur.as_ref().map(|(_, at)| at.chars().take(10).collect());
    let working = match &cur {
        Some((s, _)) => Some(s.clone()),
        None => here::home(conn)?,
    };
    let working_zip = current.as_ref().map(|z| z.zip.clone()).or(home_code);
    Ok(Whereabouts { home, current, current_since, working_zip, working })
}

/// The home ZIP, or any North American postal code.
pub fn set_home(conn: &Connection, zip: &str) -> Result<(), InvError> {
    here::set_home(conn, zip)
}

/// Set (Some) or clear (None) a temporary place by ZIP, postal code or town.
pub fn set_current(conn: &Connection, zip: Option<&str>) -> Result<(), InvError> {
    match zip.map(str::trim).filter(|z| !z.is_empty()) {
        Some(z) => {
            let spot = here::locate(z, None)?.into_iter().next().ok_or_else(|| bad("That place isn't in the lists."))?;
            here::set_current(conn, Some(&spot))
        }
        None => here::set_current(conn, None),
    }
}

// ------------------------------------------------------------ elevation

/// Feet above sea level at each Census ZIP area's center (author, 2026-12-08: "is it possible to use the
/// Zip Code to figure for the relative altitude you are in?"). Read once from Open Topo Data (SRTM 90 m,
/// ASTER 30 m where SRTM has none) at the centers in zcta.tsv; see data/reference/stove-fuels.json altitude.
const ELEVATION: &str = include_str!("../../../data/reference/zcta-elevation.tsv");

pub fn elevation_ft(zip: &str) -> Option<f64> {
    static M: OnceLock<std::collections::HashMap<&'static str, f64>> = OnceLock::new();
    M.get_or_init(|| ELEVATION.lines().skip(1).filter_map(|l| l.split_once('\t')).filter_map(|(z, f)| f.trim().parse().ok().map(|f| (z, f))).collect())
        .get(zip.trim())
        .copied()
}

/// Feet above sea level near a point: the elevation of the nearest ZIP area center, when one is within
/// 15 miles (author, 2026-12-08: "the altitude change between where you are currently and where those
/// places ... could be"). None outside the United States, where there are no ZIP areas.
pub fn elevation_near(lat: f64, lon: f64) -> Option<f64> {
    let (zip, miles) = nearest_zip((lat, lon));
    (!zip.is_empty() && miles <= 15.0).then(|| elevation_ft(&zip)).flatten()
}
