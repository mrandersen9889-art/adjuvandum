//! North America beyond the 50 states (batch W): towns, regions and postal codes
//! for Canada, Mexico, Central America, the Caribbean, Greenland and Bermuda.
//! Built by tools/na-convert from GeoNames (CC BY 4.0) and Natural Earth
//! (public domain).
//!
//! The postal codes (Canada's 900,000 full six-character codes among them) stay
//! gzipped in the app and are read through on demand, only when someone looks one
//! up: about half a second, with nothing kept in memory afterward.

use crate::bugout::towns::distance_bearing;
use flate2::read::GzDecoder;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::sync::OnceLock;

pub struct NaPlace {
    pub country: String,
    /// "CA-ON", "MX-JAL", or the country code for a country without regions on the map.
    pub region: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// 0 = not known (a small place known only from its postal codes).
    pub pop: i64,
}

pub fn places() -> &'static [NaPlace] {
    static P: OnceLock<Vec<NaPlace>> = OnceLock::new();
    P.get_or_init(|| {
        include_str!("../../../data/reference/na-places.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some(NaPlace {
                    country: c.first()?.to_string(),
                    region: c.get(1)?.to_string(),
                    name: c.get(2)?.to_string(),
                    lat: c.get(3)?.parse().ok()?,
                    lon: c.get(4)?.parse().ok()?,
                    pop: c.get(5)?.parse().unwrap_or(0),
                })
            })
            .collect()
    })
}

#[derive(Deserialize)]
struct MapFile {
    regions: Vec<MapRegion>,
}
#[derive(Deserialize)]
struct MapRegion {
    id: String,
    name: String,
    country: String,
}

pub const MAP_JSON: &str = include_str!("../../../data/reference/na-map.json");

/// Region id → (name, country).
pub fn region_name(id: &str) -> Option<(&'static str, &'static str)> {
    static R: OnceLock<Vec<(String, String, String)>> = OnceLock::new();
    let r = R.get_or_init(|| serde_json::from_str::<MapFile>(MAP_JSON).map(|m| m.regions.into_iter().map(|r| (r.id, r.name, r.country)).collect()).unwrap_or_default());
    r.iter().find(|x| x.0 == id).map(|x| (x.1.as_str(), x.2.as_str()))
}

/// Country names for the codes used in North America.
pub fn country_name(code: &str) -> &'static str {
    match code {
        "US" => "United States",
        "CA" => "Canada",
        "MX" => "Mexico",
        "PR" => "Puerto Rico",
        "VI" => "U.S. Virgin Islands",
        other => region_name(other).map(|r| r.0).unwrap_or("North America"),
    }
}

/// "Toronto, Ontario, Canada"; "Belmopan, Belize".
pub fn label(name: &str, region: &str, country: &str) -> String {
    let rname = region_name(region).map(|r| r.0);
    match rname {
        Some(r) if region != country => format!("{name}, {r}, {}", country_name(country)),
        _ => format!("{name}, {}", country_name(country)),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostalRow {
    pub country: String,
    pub code: String,
    pub lat: f64,
    pub lon: f64,
    pub place: String,
    pub region: String,
}

static POSTAL_GZ: &[u8] = include_bytes!("../../../data/reference/na-postal.tsv.gz");

/// Reads the postal codes through once, calling `f` for each until it returns false.
fn each_postal(mut f: impl FnMut(PostalRow) -> bool) {
    let r = BufReader::new(GzDecoder::new(POSTAL_GZ));
    for line in r.lines().skip(1).map_while(Result::ok) {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 6 {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (c[2].parse(), c[3].parse()) else { continue };
        let row = PostalRow { country: c[0].into(), code: c[1].into(), lat, lon, place: c[4].into(), region: c[5].into() };
        if !f(row) {
            break;
        }
    }
}

/// Normalize a typed postal code: upper case, one space ("t0a0a0" → "T0A 0A0").
pub fn normalize(code: &str) -> String {
    let c: String = code.trim().to_uppercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let squeezed: String = c.chars().filter(|x| !x.is_whitespace()).collect();
    // Canada: letter digit letter digit letter digit.
    let b = squeezed.as_bytes();
    if b.len() == 6 && b[0].is_ascii_alphabetic() && b[1].is_ascii_digit() && b[2].is_ascii_alphabetic() && b[3].is_ascii_digit() {
        return format!("{} {}", &squeezed[..3], &squeezed[3..]);
    }
    c
}

/// Every country's row for this code (five digits can be Mexico, Guatemala...).
pub fn postal_lookup(code: &str) -> Vec<PostalRow> {
    let want = normalize(code);
    if want.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    each_postal(|r| {
        if r.code == want {
            out.push(r);
        }
        true
    });
    out
}

/// The nearest postal code to a point, outside the U.S. (the U.S. uses the Census ZIP list).
pub fn nearest_postal(lat: f64, lon: f64) -> Option<(PostalRow, f64)> {
    let mut best: Option<(PostalRow, f64)> = None;
    each_postal(|r| {
        if (r.lat - lat).abs() < 1.0 && (r.lon - lon).abs() < 1.5 {
            let d = distance_bearing((lat, lon), (r.lat, r.lon)).0;
            if best.as_ref().is_none_or(|b| d < b.1) {
                best = Some((r, d));
            }
        }
        true
    });
    best
}
