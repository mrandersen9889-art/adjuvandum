//! Safe combinations (Inventory › Fuel & Heating, author, 2026-12-10).
//!
//!   a burner ── what it is for, its fuel, the burner of the list, where it runs ──► the rules that match
//!                                                                                  (data/reference/fuel-safety.json)
//!   unsafe  ─► refused, warned every time; saved only when the household acknowledges the risk twice
//!   check   ─► a warning: the sources say "only if its maker says so", and nothing from its maker is on file
//!   caution ─► safe with these conditions (CO alarms, 3 feet, yearly inspection, ...)
//!   none    ─► no safe use on file: never guessed
//!
//! Every rule quotes its source word for word, tiered as the herbals are: 1 government and standards bodies,
//! 2 makers and other independent sources.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const JSON: &str = include_str!("../../../data/reference/fuel-safety.json");

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Source {
    pub tier: u8,
    pub publisher: String,
    pub title: String,
    pub url: String,
    pub read: String,
}

#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(default)]
struct When {
    purposes: Vec<String>,
    fuels: Vec<String>,
    rows: Vec<String>,
    devices: Vec<String>,
    device_fuels: Vec<String>,
    places: Vec<String>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
struct RawQuote {
    source: String,
    quote: String,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
struct Rule {
    id: String,
    when: When,
    verdict: String,
    #[serde(default)]
    lifted_by_maker: bool,
    say: String,
    quotes: Vec<RawQuote>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
struct Never {
    say: String,
    quotes: Vec<RawQuote>,
}

#[derive(Debug, Deserialize)]
struct File {
    places: BTreeMap<String, String>,
    tiers: BTreeMap<String, String>,
    sources: BTreeMap<String, Source>,
    rules: Vec<Rule>,
    never: Vec<Never>,
}

fn file() -> &'static File {
    static F: std::sync::OnceLock<File> = std::sync::OnceLock::new();
    F.get_or_init(|| serde_json::from_str(JSON).expect("data/reference/fuel-safety.json is valid"))
}

/// A quote with who said it and its tier.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub quote: String,
    pub source: String,
    pub publisher: String,
    pub tier: u8,
}

/// One rule that applies, in plain words, with its quotes.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub rule: String,
    /// unsafe, check, caution or maker_indoor.
    pub verdict: String,
    pub say: String,
    pub quotes: Vec<Quote>,
}

/// The safe combination for one burner.
#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    /// unsafe, check, caution, none (no safe use on file) or unplaced (where it runs not chosen yet).
    pub level: String,
    /// One sentence for the burner's line.
    pub headline: String,
    pub lines: Vec<Line>,
}

impl Verdict {
    pub fn unsafe_(&self) -> bool {
        self.level == "unsafe"
    }
}

/// What is known about a burner.
#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Burner {
    /// cook, heat, light, generator, engine or vehicle.
    pub purpose: String,
    pub fuel: Option<String>,
    pub row: Option<String>,
    pub device: Option<String>,
    /// indoors, vented or outdoors.
    pub place: Option<String>,
}

fn quotes(q: &[RawQuote]) -> Vec<Quote> {
    let f = file();
    q.iter()
        .map(|q| {
            let s = &f.sources[&q.source];
            Quote { quote: q.quote.clone(), source: q.source.clone(), publisher: s.publisher.clone(), tier: s.tier }
        })
        .collect()
}

fn hit(list: &[String], v: Option<&str>) -> bool {
    list.is_empty() || v.is_some_and(|v| list.iter().any(|x| x == v))
}

/// The fuel the burner of the list is made for.
fn device_fuel(device: Option<&str>) -> Option<String> {
    let d = super::stoves::devices().iter().find(|d| Some(d.id.as_str()) == device)?;
    super::stoves::row(&d.row)?.fuel_type.clone()
}

/// The safe combination for a burner: every rule that matches, the worst first.
pub fn check(b: &Burner) -> Verdict {
    let f = file();
    let dfuel = device_fuel(b.device.as_deref());
    // Engines and generators are not asked where they run: their rules say it (a generator: outdoors only).
    let engine = matches!(b.purpose.as_str(), "vehicle" | "engine" | "generator");
    if b.place.is_none() && !engine {
        return Verdict { level: "unplaced".into(), headline: "Choose where it runs to see its safe use.".into(), lines: vec![] };
    }
    let matched: Vec<&Rule> = f
        .rules
        .iter()
        .filter(|r| {
            let w = &r.when;
            hit(&w.purposes, Some(&b.purpose)) && hit(&w.fuels, b.fuel.as_deref()) && hit(&w.rows, b.row.as_deref()) && hit(&w.devices, b.device.as_deref()) && hit(&w.device_fuels, dfuel.as_deref()) && hit(&w.places, b.place.as_deref())
        })
        .collect();
    let maker = matched.iter().any(|r| r.verdict == "maker_indoor");
    let mut lines: Vec<Line> = matched
        .into_iter()
        .filter(|r| !(maker && r.lifted_by_maker))
        .map(|r| Line { rule: r.id.clone(), verdict: r.verdict.clone(), say: r.say.clone(), quotes: quotes(&r.quotes) })
        .collect();
    // Made for one fuel, given another, and no rule covers it: never guessed.
    if let (Some(d), Some(fu)) = (dfuel.as_deref(), b.fuel.as_deref()) {
        if d != fu && !lines.iter().any(|l| l.verdict == "unsafe") {
            lines.insert(0, Line { rule: "other_fuel".into(), verdict: "check".into(), say: format!("Made for {}, not {}: no safe use on file. Use only the fuel its maker names.", d.to_lowercase(), fu.to_lowercase()), quotes: vec![] });
        }
    }
    let rank = |v: &str| match v {
        "unsafe" => 0,
        "check" => 1,
        "maker_indoor" => 2,
        _ => 3,
    };
    lines.sort_by_key(|l| rank(&l.verdict));
    let level = match lines.first().map(|l| l.verdict.as_str()) {
        Some("unsafe") => "unsafe",
        Some("check") => "check",
        Some(_) => "caution",
        None => "none",
    };
    let headline = match level {
        "unsafe" => format!("Unsafe: {}", lines[0].say),
        "check" => lines[0].say.clone(),
        "caution" => "Safe with these conditions.".into(),
        _ => if b.place.as_deref() == Some("outdoors") { "No safe use on file: follow its manual.".into() } else { "No safe use on file: do not use it indoors until its manual says it may be.".into() },
    };
    Verdict { level: level.into(), headline, lines }
}

/// The rules that apply to every household, whatever it burns.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Nevers {
    pub say: String,
    pub quotes: Vec<Quote>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub places: BTreeMap<String, String>,
    pub tiers: BTreeMap<String, String>,
    pub sources: BTreeMap<String, Source>,
    pub never: Vec<Nevers>,
}

pub fn reference() -> Reference {
    let f = file();
    Reference {
        places: f.places.clone(),
        tiers: f.tiers.clone(),
        sources: f.sources.clone(),
        never: f.never.iter().map(|n| Nevers { say: n.say.clone(), quotes: quotes(&n.quotes) }).collect(),
    }
}

/// The words a refused save carries: the screens show the two prompts on them.
pub const REFUSED: &str = "UNSAFE_COMBINATION";

/// Refuse an unsafe combination unless the household acknowledged the risk (twice, on the screen).
pub fn guard(name: &str, b: &Burner, accepted: bool) -> Result<Verdict, super::InvError> {
    let v = check(b);
    if v.unsafe_() && !accepted {
        return Err(super::InvError::Invalid(format!("{REFUSED}: {name}: {}", v.headline)));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every rule quotes a source on file, tiered 1 or 2, with an address and the day it was read.
    #[test]
    fn every_rule_names_its_source_and_tier() {
        let f = file();
        assert!(!f.rules.is_empty() && !f.never.is_empty());
        for (k, s) in &f.sources {
            assert!(matches!(s.tier, 1 | 2), "{k}: tier");
            assert!(s.url.starts_with("https://") && s.read.len() == 10 && !s.publisher.is_empty() && !s.title.is_empty(), "{k}");
        }
        let fuels: Vec<String> = super::super::stoves::rows().iter().filter_map(|r| r.fuel_type.clone()).chain(["Kerosene".to_string()]).collect();
        for r in &f.rules {
            assert!(!r.quotes.is_empty(), "{}: no quote", r.id);
            assert!(["unsafe", "check", "caution", "maker_indoor"].contains(&r.verdict.as_str()), "{}", r.id);
            for q in &r.quotes {
                assert!(f.sources.contains_key(&q.source) && !q.quote.trim().is_empty(), "{}: {}", r.id, q.source);
            }
            for p in &r.when.places {
                assert!(f.places.contains_key(p), "{}: place {p}", r.id);
            }
            for fu in r.when.fuels.iter().chain(&r.when.device_fuels) {
                assert!(fuels.contains(fu), "{}: fuel {fu} is not a fuel of the table", r.id);
            }
            for d in &r.when.devices {
                assert!(super::super::stoves::devices().iter().any(|x| &x.id == d), "{}: device {d}", r.id);
            }
            for row in &r.when.rows {
                assert!(super::super::stoves::row(row).is_some(), "{}: row {row}", r.id);
            }
            // An unsafe verdict needs a Tier 1 source (author: first tier is government and standards bodies),
            // except where only an independent source covers the burner at all.
            if r.verdict == "unsafe" && r.id != "wood_gas_indoors" {
                assert!(r.quotes.iter().any(|q| f.sources[&q.source].tier == 1), "{}: unsafe without a Tier 1 source", r.id);
            }
        }
        for n in &f.never {
            assert!(n.quotes.iter().all(|q| f.sources.contains_key(&q.source)));
        }
    }

    fn b(purpose: &str, fuel: &str, device: Option<&str>, place: &str) -> Burner {
        Burner { purpose: purpose.into(), fuel: Some(fuel.into()), row: None, device: device.map(String::from), place: Some(place.into()) }
    }

    #[test]
    fn verdicts() {
        // Charcoal indoors: refused, CDC first.
        let v = check(&b("cook", "Charcoal", None, "indoors"));
        assert_eq!(v.level, "unsafe");
        assert!(v.lines[0].quotes.iter().any(|q| q.source == "cdc_co" && q.tier == 1));
        assert!(guard("Grill", &b("cook", "Charcoal", None, "indoors"), false).unwrap_err().to_string().starts_with(REFUSED));
        assert!(guard("Grill", &b("cook", "Charcoal", None, "indoors"), true).is_ok());
        // A camp stove indoors: refused; outdoors: safe with conditions.
        assert_eq!(check(&b("cook", "Propane", Some("coleman_classic"), "indoors")).level, "unsafe");
        assert_eq!(check(&b("cook", "Propane", Some("coleman_classic"), "outdoors")).level, "caution");
        // The Buddy heater indoors: its maker's word lifts the camping rule; CO alarms and 3 feet remain.
        let v = check(&b("heat", "Propane", Some("mrheater_buddy"), "indoors"));
        assert_eq!(v.level, "caution", "{v:?}");
        assert!(v.lines.iter().any(|l| l.verdict == "maker_indoor" && l.quotes.iter().all(|q| q.tier == 2)));
        assert!(v.lines.iter().any(|l| l.rule == "indoor_any"));
        // A propane heater with no maker statement on file indoors: a warning, not a guess.
        assert_eq!(check(&b("heat", "Propane", None, "indoors")).level, "check");
        // Gasoline in a kerosene heater: refused (CPSC).
        assert_eq!(check(&b("heat", "Gasoline", Some("kerosene_convection"), "indoors")).level, "unsafe");
        // Kerosene heater indoors: conditions.
        assert_eq!(check(&b("heat", "Kerosene", Some("kerosene_convection"), "indoors")).level, "caution");
        // A wood stove: unvented refused, vented with yearly inspection and dry wood.
        assert_eq!(check(&b("heat", "Wood", None, "indoors")).level, "unsafe");
        let v = check(&b("heat", "Wood", None, "vented"));
        assert_eq!(v.level, "caution");
        assert!(v.lines.iter().any(|l| l.rule == "vented_yearly") && v.lines.iter().any(|l| l.rule == "wood_burning"));
        // A generator: never indoors; outdoors 20 feet.
        assert_eq!(check(&b("generator", "Gasoline", None, "indoors")).level, "unsafe");
        assert!(check(&b("generator", "Gasoline", None, "outdoors")).lines.iter().any(|l| l.rule == "generator_outdoors"));
        // A vehicle needs no place; where it runs is not asked of a vehicle.
        let v = check(&Burner { purpose: "vehicle".into(), fuel: Some("Gasoline".into()), ..Default::default() });
        assert_eq!(v.level, "caution");
        // Where it runs not chosen.
        assert_eq!(check(&Burner { purpose: "heat".into(), fuel: Some("Propane".into()), ..Default::default() }).level, "unplaced");
        // A burner of the list given the wrong fuel, with no rule for it: no safe use on file.
        assert_eq!(check(&b("heat", "Butane", Some("mrheater_buddy"), "outdoors")).level, "check");
        assert!(!reference().never.is_empty());
    }
}
