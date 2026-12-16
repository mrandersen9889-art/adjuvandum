//! Where each herb grows in North America (batch G follow-up, 2026-11-25).
//!
//! data/reference/plant-ranges.json (from USDA NRCS PLANTS, public domain;
//! written by scripts/fetch-plant-ranges.mjs) lists, per catalog Item name,
//! the U.S. states and Canadian provinces where the plant is recorded and its
//! native status by region. The herb page shows it in words, and says whether
//! it is recorded in the household's home state or province.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const RANGES_JSON: &str = include_str!("../../../data/reference/plant-ranges.json");

#[derive(Deserialize)]
struct File {
    items: BTreeMap<String, Range>,
}

#[derive(Deserialize, Clone)]
pub struct Range {
    #[serde(default)]
    pub native: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub us: Vec<String>,
    #[serde(default)]
    pub canada: Vec<String>,
}

fn all() -> &'static BTreeMap<String, Range> {
    static R: OnceLock<BTreeMap<String, Range>> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str::<File>(RANGES_JSON).expect("data/reference/plant-ranges.json").items)
}

pub fn range(item: &str) -> Option<&'static Range> {
    all().get(item)
}

/// U.S. regions in words (Census regions, with the Plains and Mountain West split out).
const REGIONS: &[(&str, &[&str])] = &[
    ("Northeast", &["Connecticut", "Maine", "Massachusetts", "New Hampshire", "New Jersey", "New York", "Pennsylvania", "Rhode Island", "Vermont"]),
    ("Southeast", &["Alabama", "Arkansas", "Delaware", "District of Columbia", "Florida", "Georgia", "Kentucky", "Louisiana", "Maryland", "Mississippi", "North Carolina", "South Carolina", "Tennessee", "Virginia", "West Virginia"]),
    ("Midwest", &["Illinois", "Indiana", "Iowa", "Michigan", "Minnesota", "Missouri", "Ohio", "Wisconsin"]),
    ("Great Plains", &["Kansas", "Nebraska", "North Dakota", "Oklahoma", "South Dakota", "Texas"]),
    ("Mountain West", &["Colorado", "Idaho", "Montana", "Nevada", "Utah", "Wyoming"]),
    ("Southwest", &["Arizona", "New Mexico"]),
    ("Pacific Coast", &["California", "Oregon", "Washington"]),
    ("Alaska", &["Alaska"]),
    ("Hawaii", &["Hawaii"]),
];

fn status(r: &Range, region: &str) -> Option<String> {
    let s = r.native.get(region)?;
    let native = s.iter().any(|x| x == "Native");
    let intro = s.iter().any(|x| x == "Introduced");
    Some(match (native, intro) {
        (true, true) => "native, and introduced in places".into(),
        (true, false) => "native".into(),
        (false, true) => "introduced (brought in from elsewhere)".into(),
        _ => s.join(", ").to_lowercase(),
    })
}

/// The herb page line: where in North America it grows, in words.
pub fn summary(r: &Range) -> String {
    let mut parts = vec![];
    let in_region: Vec<String> = REGIONS
        .iter()
        .filter_map(|(name, states)| {
            let n = states.iter().filter(|s| r.us.iter().any(|u| u == *s)).count();
            (n > 0).then(|| if n == states.len() || states.len() == 1 { name.to_string() } else { format!("{name} ({n} of {})", states.len()) })
        })
        .collect();
    let us_states = r.us.iter().filter(|s| REGIONS.iter().any(|(_, st)| st.contains(&s.as_str()))).count();
    if us_states > 0 {
        let st = status(r, "L48").map(|s| format!("; in the lower 48 it is {s}")).unwrap_or_default();
        parts.push(format!("United States: recorded in {us_states} states{st}. Regions: {}.", in_region.join(", ")));
    }
    if !r.canada.is_empty() {
        let st = status(r, "CAN").map(|s| format!(", {s}")).unwrap_or_default();
        parts.push(format!("Canada: {} provinces and territories{st}.", r.canada.len()));
    }
    let terr: Vec<&str> = r.us.iter().map(String::as_str).filter(|s| matches!(*s, "Puerto Rico" | "Virgin Islands" | "Guam")).collect();
    if !terr.is_empty() {
        parts.push(format!("Also: {}.", terr.join(", ")));
    }
    parts.join(" ")
}

/// Every state and province by name, for the full list.
pub fn places(r: &Range) -> String {
    let mut s = r.us.join(", ");
    if !r.canada.is_empty() {
        if !s.is_empty() {
            s.push_str("; Canada: ");
        }
        s.push_str(&r.canada.join(", "));
    }
    s
}

/// The state or province of a place label: "Omaha, Nebraska, United States"
/// or "T0A 0A0 (Abee, Alberta, Canada)" → ("Nebraska", "United States").
pub fn state_of(label: &str) -> Option<(String, String)> {
    let inner = match (label.find('('), label.rfind(')')) {
        (Some(a), Some(b)) if b > a => &label[a + 1..b],
        _ => label,
    };
    let bits: Vec<&str> = inner.split(", ").map(str::trim).collect();
    (bits.len() >= 3).then(|| (bits[bits.len() - 2].to_string(), bits[bits.len() - 1].to_string()))
}

/// "Recorded in Nebraska, your home state." / "Not recorded in Nebraska...".
pub fn at_home(r: &Range, home_label: &str) -> Option<String> {
    let (state, country) = state_of(home_label)?;
    let list = match country.as_str() {
        "United States" => &r.us,
        "Canada" => &r.canada,
        _ => return None,
    };
    let word = if country == "Canada" { "province" } else { "state" };
    Some(if list.iter().any(|s| s == &state) {
        format!("Recorded in {state}, your home {word}.")
    } else {
        format!("Not recorded in {state}, your home {word}: look for it in a garden or a store rather than in the wild.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_range_is_a_catalog_plant() {
        let plants: serde_json::Value = serde_json::from_str(include_str!("../../../data/reference/plants.json")).unwrap();
        for k in all().keys() {
            assert!(plants["items"].get(k).is_some(), "{k} is not in plants.json");
        }
        assert!(all().len() >= 80, "most herbs have a range");
    }

    #[test]
    fn words_for_yarrow_like_ranges_and_home() {
        let r = range("Stinging nettle").expect("nettle");
        let s = summary(r);
        assert!(s.starts_with("United States: recorded in "), "{s}");
        assert!(s.contains("Great Plains"), "{s}");
        assert_eq!(state_of("Omaha, Nebraska, United States"), Some(("Nebraska".into(), "United States".into())));
        assert_eq!(state_of("T0A 0A0 (Abee, Alberta, Canada)"), Some(("Alberta".into(), "Canada".into())));
        assert_eq!(at_home(r, "Omaha, Nebraska, United States").unwrap(), "Recorded in Nebraska, your home state.");
        let none = Range { native: BTreeMap::new(), us: vec!["Florida".into()], canada: vec![] };
        assert!(at_home(&none, "Omaha, Nebraska, United States").unwrap().starts_with("Not recorded in Nebraska"));
        assert_eq!(at_home(r, "41.2, -96.0"), None);
    }
}
