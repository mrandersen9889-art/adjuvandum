//! Hunker-Down Test assumptions: sourced defaults the household can change.
//!
//! ```text
//!   defaults() ──(household_setting 'testrun_assumptions' overrides)──► Assumptions
//!        │                                                                  │
//!        └── each figure cites numbered sources ──► sources() ──► listed at the bottom
//!                                                                           ▼
//!                         best / likely / worst ──► engine::Case ──► engine::run
//! ```
//!
//! The three cases are not options; each is a fixed combination (user decision,
//! 2026-11-19):
//!   best   = a frugal household in mild conditions
//!   likely = a frugal household in harsh conditions
//!   worst  = heavy use in harsh conditions
//! Where no agency gives a number, the figure says so and is marked an estimate.

use crate::db::now_iso;
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// One case's figures.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaseFigures {
    /// Food at reduced rations (2/3 of energy need). Water is never rationed.
    pub reduced_rations: bool,
    /// Drinking water per person a day, in gallons (before the scenario's heat factor).
    pub water_gal: f64,
    /// Hours refrigerated and frozen food stays safe once power is lost.
    pub cold_hold_hours: f64,
    /// Critical items used at this multiple of their usual rate.
    pub item_rate: f64,
    /// Water filters count (a raw water source is at hand).
    pub filters_count: bool,
    /// Days after the grid goes that phones and internet go (0 = the same day).
    pub phones_after_grid_days: i64,
    /// Municipal water lost this many days earlier than the scenario's day (never before day 1).
    pub water_lost_earlier_days: i64,
    /// Hours a day fuel heaters run in the cold.
    pub heater_hours: f64,
    /// Days of heat from one full cord of firewood.
    pub days_per_cord: f64,
    /// Watt-hours a day from each watt of solar panel.
    pub solar_wh_per_watt: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Assumptions {
    pub best: CaseFigures,
    pub likely: CaseFigures,
    pub worst: CaseFigures,
}

impl Assumptions {
    pub fn case(&self, name: &str) -> &CaseFigures {
        match name {
            "best" => &self.best,
            "worst" => &self.worst,
            _ => &self.likely,
        }
    }
}

/// A generator delivers half its rated output: manufacturers rate run time at 50% load [9].
pub const GENERATOR_LOAD: f64 = 0.5;
/// Heating season, October to March [4].
pub const HEATING_MONTHS: [u8; 6] = [10, 11, 12, 1, 2, 3];
/// PVWatts' default system losses, 14% [6].
pub const SOLAR_LOSSES: f64 = 0.14;

/// The sourced defaults.
pub fn defaults() -> Assumptions {
    // Solar: peak sun hours × (1 − losses). Omaha: about 4.5 a day over the year, 2.7 in December [6].
    let year = (4.5 * (1.0 - SOLAR_LOSSES) * 10.0_f64).round() / 10.0; // 3.9
    let december = (2.7 * (1.0 - SOLAR_LOSSES) * 10.0_f64).round() / 10.0; // 2.3
    // Firewood: 4 to 5 cords heat a home through the 182-day season (Oct to Mar) [4][5]:
    // 182 ÷ 4 ≈ 45 days a cord (frugal, mild), 182 ÷ 5 ≈ 36 (frugal, harsh); the coldest
    // months burn faster, so heavy use is taken as a cord a month, 30 days (estimate).
    let frugal = CaseFigures {
        reduced_rations: true,
        water_gal: 1.0,
        cold_hold_hours: 48.0,
        item_rate: 1.0,
        filters_count: true,
        phones_after_grid_days: 1,
        water_lost_earlier_days: 0,
        heater_hours: 8.0,
        days_per_cord: 45.0,
        solar_wh_per_watt: year,
    };
    Assumptions {
        best: frugal,
        likely: CaseFigures { cold_hold_hours: 24.0, filters_count: false, phones_after_grid_days: 0, water_lost_earlier_days: 1, days_per_cord: 36.0, solar_wh_per_watt: december, ..frugal },
        worst: CaseFigures {
            reduced_rations: false,
            water_gal: 1.25,
            cold_hold_hours: 4.0,
            item_rate: 1.25,
            filters_count: false,
            phones_after_grid_days: 0,
            water_lost_earlier_days: 1,
            heater_hours: 16.0,
            days_per_cord: 30.0,
            solar_wh_per_watt: december,
        },
    }
}

const KEY: &str = "testrun_assumptions";

/// The household's figures: its saved changes, or the sourced defaults.
pub fn load(conn: &Connection) -> Result<Assumptions, InvError> {
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [KEY], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_else(defaults))
}

fn check(name: &str, c: &CaseFigures) -> Result<(), InvError> {
    let bad = |m: String| Err(InvError::Invalid(m));
    let within = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
    if !within(c.water_gal, 0.5, 5.0) {
        return bad(format!("{name}: water must be between 0.5 and 5 gallons per person a day (water is never rationed below the Ready.gov minimum by much)."));
    }
    if !within(c.cold_hold_hours, 0.0, 96.0) {
        return bad(format!("{name}: cold food holds 0 to 96 hours."));
    }
    if !within(c.item_rate, 0.5, 3.0) {
        return bad(format!("{name}: critical-item use must be 0.5 to 3 times the usual rate."));
    }
    if !(0..=14).contains(&c.phones_after_grid_days) || !(0..=7).contains(&c.water_lost_earlier_days) {
        return bad(format!("{name}: phones go 0 to 14 days after the grid; city water 0 to 7 days earlier."));
    }
    if !within(c.heater_hours, 1.0, 24.0) {
        return bad(format!("{name}: heaters run 1 to 24 hours a day."));
    }
    if !within(c.days_per_cord, 5.0, 365.0) {
        return bad(format!("{name}: a cord lasts 5 to 365 days."));
    }
    if !within(c.solar_wh_per_watt, 0.0, 8.0) {
        return bad(format!("{name}: solar gives 0 to 8 Wh a day per watt."));
    }
    Ok(())
}

pub fn save(conn: &Connection, a: &Assumptions) -> Result<(), InvError> {
    check("Best case", &a.best)?;
    check("Likely case", &a.likely)?;
    check("Worst case", &a.worst)?;
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![KEY, serde_json::to_string(a).unwrap(), now_iso()],
    )?;
    crate::db::log_change(conn, "settings", None, "updated", "Hunker-Down Test assumptions changed")?;
    Ok(())
}

/// Back to the sourced defaults.
pub fn reset(conn: &Connection) -> Result<(), InvError> {
    conn.execute("DELETE FROM household_setting WHERE key = ?1", [KEY])?;
    crate::db::log_change(conn, "settings", None, "updated", "Hunker-Down Test assumptions reset to the sourced defaults")?;
    Ok(())
}

/// A numbered source, listed at the bottom of a run and its briefing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub n: u32,
    pub title: String,
    pub url: String,
    /// What it says, as used here.
    pub says: String,
}

pub fn sources() -> Vec<Source> {
    let s = |n, title: &str, url: &str, says: &str| Source { n, title: title.into(), url: url.into(), says: says.into() };
    vec![
        s(1, "Ready.gov, \"Water\"", "https://www.ready.gov/water", "Store at least 1 gallon per person per day; needs vary with age, health, activity and climate. FEMA and Red Cross guidance: very hot weather can double the need."),
        s(2, "CDC, \"Keep Food Safe After a Disaster or Emergency\" (USDA and FoodSafety.gov guidance)", "https://www.cdc.gov/food-safety/foods/keep-food-safe-after-emergency.html", "A closed refrigerator keeps food safe about 4 hours; a full freezer about 48 hours, a half-full one about 24."),
        s(3, "Adjuvandum spec, Readiness (decided); NASEM, Dietary Reference Intakes for Energy (2023), doi 10.17226/26818", "https://doi.org/10.17226/26818", "Reduced rations are 2/3 of each person's daily energy need; water is never rationed."),
        s(4, "U.S. Energy Information Administration, Winter Fuels Outlook", "https://www.eia.gov/outlooks/steo/special/winter/", "The heating season runs October through March."),
        s(5, "University of New Hampshire Cooperative Extension; West Virginia University Extension (firewood estimates)", "https://extension.unh.edu/", "A fairly tight 1,500 sq ft home heated mainly by wood burns about 4 to 5 cords in an average season."),
        s(6, "NREL, PVWatts Calculator and National Solar Radiation Database (Omaha values, read from published tables; pvwatts.nrel.gov was not reachable from here)", "https://pvwatts.nrel.gov/", "Omaha averages about 4.5 peak sun hours a day over the year and about 2.7 in December; PVWatts assumes 14% system losses."),
        s(7, "FCC Katrina Panel backup-power order (2007), rejected by OMB (2008); industry reports on cell-site batteries", "https://www.fcc.gov/", "No federal rule requires backup power at cell sites; typical cell-site batteries last about 2 to 8 hours, with generators only at some sites."),
        s(8, "U.S. EPA, Power Resilience Guide for Water and Wastewater Utilities (2023, EPA 810-F-23-013)", "https://www.epa.gov/waterresilience", "Utilities plan for short (2 to 3 day) and long (several week) power outages; backup fuel on site is limited."),
        s(9, "Portable generator manufacturers' run-time ratings (owner's manuals)", "https://www.lowes.com/n/how-to/how-long-does-generator-run", "Run time is rated at 50% load; check the model's manual for its fuel use."),
        s(10, "Ready.gov, \"Winter Weather\"; CERT", "https://www.ready.gov/winter-weather", "In a winter outage, heat one room and close off the rest. No agency gives heater hours a day; the figures here are estimates."),
        s(11, "Ready.gov, \"Build a Kit\"; CERT basic training", "https://www.ready.gov/kit", "Be ready to rely on your own supplies for at least several days."),
    ]
}

fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 { format!("{v:.0}") } else { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string() }
}

/// One case's figures in a sentence, with source numbers in brackets. Only the
/// figures the scenario uses are named (no grid loss: no phones, heat or solar).
pub fn describe(c: &CaseFigures, grid: bool, cold: bool, solar: bool) -> String {
    let mut parts = vec![
        if c.reduced_rations { "food at reduced rations, 2/3 of energy need [3]".to_string() } else { "food at full rations [3]".to_string() },
        format!("water {} gal per person a day, never rationed [1][3]", num(c.water_gal)),
        if c.filters_count { "water filters count (a raw source at hand)".to_string() } else { "stored water only, filters not counted".to_string() },
    ];
    if (c.item_rate - 1.0).abs() > 1e-9 {
        parts.push(format!("critical items used at {}× their usual rate (estimate)", num(c.item_rate)));
    }
    if c.water_lost_earlier_days > 0 {
        parts.push(format!("city water lost {} day{} earlier than the scenario says [8]", c.water_lost_earlier_days, if c.water_lost_earlier_days == 1 { "" } else { "s" }));
    }
    if grid {
        parts.push(format!("cold food keeps {} hours after power is lost [2]", num(c.cold_hold_hours)));
        parts.push(match c.phones_after_grid_days {
            0 => "phones and internet go the same day as the grid [7]".to_string(),
            1 => "phones and internet go the day after the grid [7]".to_string(),
            n => format!("phones and internet go {n} days after the grid [7]"),
        });
        if solar {
            parts.push(format!("solar gives {} Wh a day per watt of panel [6]", num(c.solar_wh_per_watt)));
        }
        if cold {
            parts.push(format!("fuel heaters with no hours a day of their own run {} hours a day, one room heated (estimate) [10]", num(c.heater_hours)));
            parts.push(format!("a cord of firewood lasts {} days [4][5]", num(c.days_per_cord)));
        }
    }
    let mut s = parts.join("; ");
    s.push('.');
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
        None => s,
    }
}
