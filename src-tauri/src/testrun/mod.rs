//! Hunker-Down Test (Phase 6; spec, "Scenario library for Hunker-Down Test", "Hunker-Down Test SWOT").
//!
//! ```text
//!  readiness + inventory ──gather──► engine::Inputs ──engine::run ×3──► best / likely / worst
//!                                                                          │
//!   people (likely available), pathways, dependencies, library ──────────►├─► SWOT + 3-5 actions
//!                                                                          ▼
//!                                       test_run (saved snapshot) ◄── RunResult ──► approved actions become goals
//!                                                       └─< after_action (what happened, why, what changes)
//! ```
//!
//! A run never changes inventory. It assumes no resupply: the household lives
//! on what it holds for the whole duration.

pub mod assumptions;
pub mod engine;
#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso};
use crate::inventory::{parse_date, InvError};
use crate::readiness::{self, num};
use engine::{CaseResult, Inputs, ItemStock, Scenario};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

// ------------------------------------------------------------ assumptions

// Every figure (water, cold food, heat, solar, phones, city water) lives in
// assumptions.rs with its sources, and each case may differ.
use assumptions::GENERATOR_LOAD;

// ---------------------------------------------------------------- gather

fn is_gallons(unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "gal" | "gallon" | "gallons")
}

/// Heat the fuel on hand gives, all heaters running together, after the share of each fuel that cooking and
/// lighting take: days, for heaters with their own hours a day (author, 2026-12-08: one set of hours, the
/// heater's own), and running hours for the rest (the Test's heater hours a day turn those into days).
///
/// One calculation (author's hand-test, 2026-12-09: the Test read "0 days of heat" while the fuel planner
/// worked): heaters with hours a day take each fuel's days exactly as Readiness and the planner do
/// (fuel::days_for); the Test no longer asks again for a per-hour figure in the stock's unit. Each fuel is
/// also said in words, with what burns it, for the Heat line.
fn heater_fuel_on_hand(conn: &Connection) -> Result<(f64, f64, Vec<String>), InvError> {
    use crate::inventory::{fuel, stoves};
    let t = stoves::table(conn)?;
    let burners = stoves::stoves(conn)?;
    let (_, mut lines) = fuel::summarize(&t, &burners, &stoves::fuel_stock(conn)?);
    stoves::hold_back(conn, &t, &mut lines)?;
    let days = fuel::days_for(&lines, "heat").unwrap_or(0.0);
    let (mut hours, mut parts) = (0.0, vec![]);
    for l in lines.iter().filter(|l| l.stock > 0.0) {
        let heaters: Vec<&stoves::Stove> = burners.iter().filter(|b| b.purpose == "heat" && b.fuel_type.as_deref() == Some(l.fuel_type.as_str())).collect();
        if heaters.is_empty() {
            continue;
        }
        if l.heat_per_day > 0.0 {
            if let Some(d) = l.days {
                let by: Vec<String> = heaters.iter().filter_map(|b| b.hours_per_day.filter(|h| *h > 0.0).map(|h| format!("{} {} h a day", b.name, fuel::say(h)))).collect();
                let shared = if l.cook_per_day + l.light_per_day > 0.0 { ", shared with cooking and light" } else { "" };
                let red: Vec<String> = heaters.iter().filter(|b| b.safety.unsafe_()).map(|b| format!("{} is marked UNSAFE: {}", b.name, b.safety.headline.trim_start_matches("Unsafe: "))).collect();
                let red = if red.is_empty() { String::new() } else { format!(" ({})", red.join("; ")) };
                parts.push(format!("{}: {} {} lasts {} with {}{shared}{red}", l.fuel_type, fuel::say(l.stock), l.unit, say_days(d), by.join(" and ")));
            }
            continue;
        }
        // No hours a day entered: running time, taken at 8 hours to weigh it against cooking and light;
        // each case turns it into days at its own heater hours a day.
        let per_hour: f64 = heaters.iter().filter_map(|b| fuel::per_hour(t.row(&b.row_id), b, &l.unit)).filter(|h| *h > 0.0).sum();
        if per_hour <= 0.0 {
            continue;
        }
        let heat = per_hour * 8.0;
        let h = l.stock * heat / (heat + l.cook_per_day + l.light_per_day) / per_hour;
        hours += h;
        parts.push(format!("{}: {} hours of running time; no hours a day entered for its heater", l.fuel_type, fuel::say(h)));
    }
    Ok((days, hours, parts))
}

/// Days said plainly and never rounded to "0": under a day, in hours (author's hand-test, 2026-12-09).
pub fn say_days(d: f64) -> String {
    use crate::inventory::fuel::say;
    let (n, unit) = if d < 1.0 { (d * 24.0, "hour") } else { (d, "day") };
    let n = say(n);
    format!("{n} {unit}{}", if n == "1" { "" } else { "s" })
}

/// What the household holds now, as the engine needs it.
pub fn gather(conn: &Connection, today_s: &str) -> Result<(Inputs, readiness::Readiness), InvError> {
    let today = parse_date(today_s)?;
    let r = readiness::compute(conn, today_s)?;
    let all = readiness::stocked(conn, today)?;
    let unit_of = |id: &str| -> rusqlite::Result<String> { conn.query_row("SELECT unit FROM product WHERE id = ?1", [id], |x| x.get(0)) };

    // Fuel on hand by type, in gallons: from each container's size (Fuel in each container), as Inventory ›
    // Fuel & Heating counts it (walk-through F18: only products whose unit was "gal" were counted).
    let mut fuel: std::collections::HashMap<String, f64> = Default::default();
    // Fuel kept for leaving, by type, in gallons: there for the generator only when the plan's
    // "Protect the fuel for leaving" is off (author, 2026-12-10).
    let mut reserve: std::collections::HashMap<String, f64> = Default::default();
    {
        use crate::inventory::{fuel as f, stoves};
        let t = stoves::table(conn)?;
        let (_, mut lines) = f::summarize(&t, &stoves::stoves(conn)?, &stoves::fuel_stock(conn)?);
        // Fuel kept for leaving is not there for the generator (author, 2026-12-08).
        stoves::hold_back(conn, &t, &mut lines)?;
        for l in lines.iter().filter(|l| l.stock > 0.0) {
            let row = t.rows.iter().find(|r| r.fuel_type.as_deref() == Some(l.fuel_type.as_str()) && !r.heat.is_empty());
            if let Some(g) = f::amount_in(row, l.stock, &l.unit, "gal") {
                *fuel.entry(l.fuel_type.clone()).or_default() += g;
            }
        }
        for l in lines.iter().filter(|l| l.reserve > 0.0) {
            let row = t.rows.iter().find(|r| r.fuel_type.as_deref() == Some(l.fuel_type.as_str()) && !r.heat.is_empty());
            if let Some(g) = f::amount_in(row, l.reserve, &l.unit, "gal") {
                *reserve.entry(l.fuel_type.clone()).or_default() += g;
            }
        }
    }
    // A fuel product kept by the gallon with no size entered still counts, a gallon each.
    for s in all.iter().filter(|s| s.code == 3 && s.sub.as_deref() == Some("Fuel") && s.attrs.get("fuel_amount").is_none()) {
        if let (Some(t), true) = (s.attrs.get("fuel_type").and_then(|v| v.as_str()), is_gallons(&unit_of(&s.id)?)) {
            *fuel.entry(t.to_string()).or_default() += s.countable;
        }
    }
    let (mut battery_wh, mut generator_wh, mut solar_watts, mut generator_wh_reserve) = (0.0, 0.0, 0.0, 0.0);
    for s in all.iter().filter(|s| s.code == 3 && s.sub.as_deref() == Some("Power") && s.countable > 0.0) {
        battery_wh += num(&s.attrs, "battery_wh").unwrap_or(0.0) * s.countable;
        solar_watts += num(&s.attrs, "solar_watts").unwrap_or(0.0) * s.countable;
        if let (Some(w), Some(gph), Some(t)) = (num(&s.attrs, "output_watts"), num(&s.attrs, "fuel_per_hour_gal"), s.attrs.get("fuel_type").and_then(|v| v.as_str())) {
            if gph > 0.0 {
                generator_wh += fuel.get(t).copied().unwrap_or(0.0) / gph * w * GENERATOR_LOAD;
                generator_wh_reserve += reserve.get(t).copied().unwrap_or(0.0) / gph * w * GENERATOR_LOAD;
            }
        }
    }
    // Devices that must run: anything with watts and hours a day (medical devices, mostly).
    let (mut load, mut devices) = (0.0, vec![]);
    for s in all.iter().filter(|s| s.countable > 0.0) {
        let watts = num(&s.attrs, "power_watts").or_else(|| num(&s.attrs, "watts"));
        if let (Some(w), Some(h)) = (watts, num(&s.attrs, "hours_per_day")) {
            if w > 0.0 && h > 0.0 {
                load += w * h;
                devices.push(s.name.clone());
            }
        }
    }
    // Heat that doesn't need the grid: fuel heaters with their fuel, and firewood.
    // Counted the way Readiness and Inventory › Fuel & Heating count them (inventory::fuel): each
    // heater's fuel an hour from its Btu or its own figure, and only the share of a shared fuel that
    // heating takes (walk-through, 2026-12-08: the test said "no heat source" beside 14 days in Readiness).
    let mut cords = 0.0;
    let (heater_fuel_days, heater_fuel_hours, heat_parts) = heater_fuel_on_hand(conn)?;
    for s in all.iter().filter(|s| s.code == 3 && s.sub.as_deref() == Some("Firewood")) {
        let per = match s.attrs.get("wood_measure").and_then(|v| v.as_str()) {
            Some("Face cord") | Some("Rick") => 1.0 / 3.0,
            _ => 1.0,
        };
        cords += s.countable * per;
    }
    let has_radio = all.iter().any(|s| s.code == 6 && s.countable > 0.0);

    // Critical items with a use rate, once each (gasoline can serve two lifelines).
    let mut items: Vec<ItemStock> = vec![];
    for l in &r.lifelines {
        for i in l.items.iter().filter(|i| i.critical) {
            let Some(d) = i.days else { continue };
            if let Some(x) = items.iter_mut().find(|x| x.product_id == i.product_id) {
                x.lifelines.push(l.id.clone());
                continue;
            }
            let per_day = if d > 0.0 { i.on_hand / d } else { 1.0 };
            let (code, sub): (i64, Option<String>) = conn.query_row(
                "SELECT c.code, s.name FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id WHERE p.id = ?1",
                [&i.product_id],
                |x| Ok((x.get(0)?, x.get(1)?)),
            )?;
            items.push(ItemStock {
                product_id: i.product_id.clone(),
                name: i.name.clone(),
                unit: unit_of(&i.product_id)?,
                lifelines: vec![l.id.clone()],
                on_hand: i.on_hand,
                per_day,
                code,
                sub,
            });
        }
    }
    let needs_care = crate::household::list(conn, today_s).map_err(|e| bad(&e.to_string()))?.into_iter().filter(|p| p.needs_care).map(|p| p.name).collect();
    let inputs = Inputs {
        members: r.members,
        needs_care,
        food_shelf_days: r.shelf_stable.calories_and_macros.days,
        food_power_days: r.with_power.calories_and_macros.days,
        food_shelf_days_reduced: r.shelf_stable.calories_and_macros.reduced_days,
        food_power_days_reduced: r.with_power.calories_and_macros.reduced_days,
        food_limiting: r.shelf_stable.calories_and_macros.limiting.clone(),
        water_gal: (r.water.stored_gal - r.water.prep_gal).max(0.0),
        filter_gal: r.water.filter_gal,
        cooking_meals: (r.cooking.days.is_some() || r.cooking.foods_needing_heat > 0).then_some(r.cooking.meals),
        battery_wh,
        generator_wh,
        generator_wh_reserve,
        leaving_reserve_gal: reserve.values().sum(),
        leaving_note: None,
        unsafe_note: {
            let red: Vec<String> = crate::inventory::stoves::stoves(conn)?.into_iter().filter(|b| b.safety.unsafe_()).map(|b| b.name).collect();
            (!red.is_empty()).then(|| format!("The plan relies on combinations marked unsafe: {} (Fuel & Heating › 3. Stock and Use)", red.join(", ")))
        },
        solar_watts,
        solar_wh_day: 0.0,
        device_load_wh_day: load,
        fridge_on_backup: devices.iter().any(|d| { let d = d.to_lowercase(); d.contains("refrigerator") || d.contains("freezer") || d.contains("fridge") }),
        powered_devices: devices,
        heat_days: heater_fuel_days,
        heater_fuel_hours,
        heat_parts,
        heat_note: r.cooking.heating_note.clone(),
        cords,
        has_radio,
        items,
    };
    Ok((inputs, r))
}

// ----------------------------------------------------------------- result

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FailureRow {
    pub key: String,
    pub name: String,
    pub lifeline: String,
    pub need: String,
    pub detail: String,
    pub product_id: Option<String>,
    /// Food only: the first meal short on that day (runs saved before 2026-12-06 have none).
    #[serde(default)]
    pub meal: Option<String>,
    /// Likely day, and the range (None: it outlasts the run in that case).
    pub day: i64,
    pub best: Option<i64>,
    pub worst: Option<i64>,
    /// Reference Library entries for the need.
    pub remedies: Vec<String>,
    /// People likely available in this scenario who could help.
    pub people: Vec<String>,
}

impl FailureRow {
    /// "day 7", or for food "day 7, at lunch".
    pub fn on_day(&self) -> String {
        engine::on_day(self.day, self.meal.as_deref())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LifelineRow {
    pub id: String,
    pub name: String,
    pub maslow_tier: i64,
    /// Likely day it first fails (None: it holds, or nothing in it is measured).
    pub fail_day: Option<i64>,
    pub measured: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub day: i64,
    pub text: String,
    /// "system" (the scenario or a cascade) or "failure".
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Swot {
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub opportunities: Vec<String>,
    pub threats: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedAction {
    pub key: String,
    pub title: String,
    pub detail: String,
    pub lifeline: Option<String>,
    pub maslow_tier: i64,
    pub kind: String,
    /// An active goal already pursuing this (filled in when shown, never stored).
    #[serde(default, skip_deserializing)]
    pub underway: Option<String>,
    #[serde(default, skip_deserializing)]
    pub underway_goal: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Previous {
    pub id: String,
    pub run_on: String,
    /// When the earlier run was saved (UTC, ISO 8601); empty for very old runs.
    #[serde(default)]
    pub run_at: String,
    pub first_failure: Option<f64>,
    /// The earlier run's length key and label; it may differ from this run's.
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub duration_label: String,
}

/// One headline per case. The three cases are not choices: each is computed
/// from the same household data under different assumptions.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaseHeadline {
    /// "best", "likely" or "worst".
    pub case: String,
    /// What fails first in this case, and on which day; None when everything outlasts the run.
    pub first: Option<String>,
    pub day: Option<i64>,
    /// "Water runs out on day 16" or "Everything measured outlasts the 3 days".
    pub headline: String,
    /// What this case assumes, in a few words.
    pub how: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub scenario: Scenario,
    pub duration: String,
    pub duration_days: i64,
    pub duration_label: String,
    pub duration_estimate: bool,
    pub run_on: String,
    /// The moment of the run (UTC, ISO 8601); the screen shows it in local time.
    #[serde(default)]
    pub run_at: String,
    pub members: usize,
    pub cold: bool,
    /// Failures in the order they happen (likely case), with the best and worst days.
    pub failures: Vec<FailureRow>,
    /// "Water runs out on day 19; after fixing it, heat is next on day 31."
    pub limits: Vec<String>,
    pub limiting: Option<String>,
    pub timeline: Vec<Event>,
    pub lifelines: Vec<LifelineRow>,
    pub holds: Vec<engine::Holding>,
    pub assumptions: Vec<String>,
    pub swot: Swot,
    pub actions: Vec<SuggestedAction>,
    pub previous: Option<Previous>,
    /// Best, likely and worst, each with its first failure. Older saved runs have none.
    #[serde(default)]
    pub cases: Vec<CaseHeadline>,
    /// Numbered sources for the [n] marks in the assumptions, listed at the bottom.
    #[serde(default)]
    pub sources: Vec<assumptions::Source>,
}

fn lifeline_name(id: &str) -> String {
    readiness::lifeline_specs().into_iter().find(|l| l.id == id).map(|l| l.name).unwrap_or_else(|| id.to_string())
}

fn ordinal_list(xs: &[String]) -> String {
    match xs.len() {
        0 => String::new(),
        1 => xs[0].clone(),
        n => format!("{} and {}", xs[..n - 1].join(", "), xs[n - 1]),
    }
}

/// Every scenario, in the household's order (or the Omaha order).
pub fn scenario_list(conn: &Connection) -> Result<Vec<Scenario>, InvError> {
    let mut all = engine::scenarios();
    let order: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'scenario_order'", [], |r| r.get(0)).optional()?;
    if let Some(ids) = order.and_then(|o| serde_json::from_str::<Vec<String>>(&o).ok()) {
        all.sort_by_key(|s| ids.iter().position(|i| *i == s.id).unwrap_or(usize::MAX));
    }
    Ok(all)
}

pub fn save_order(conn: &Connection, ids: &[String]) -> Result<(), InvError> {
    let known = engine::scenarios();
    if ids.len() != known.len() || !known.iter().all(|s| ids.contains(&s.id)) {
        return Err(bad("The order must list every scenario once."));
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('scenario_order', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![serde_json::to_string(ids).unwrap(), now_iso()],
    )?;
    Ok(())
}

/// Run a scenario at a duration ("short", "likely" or "long") without saving it.
pub fn compute(conn: &Connection, scenario: &str, duration: &str, today_s: &str) -> Result<RunResult, InvError> {
    let today = parse_date(today_s)?;
    let s = engine::scenarios().into_iter().find(|s| s.id == scenario).ok_or_else(|| bad("Unknown scenario."))?;
    // A preset, or the household's own number of days (batch G).
    let dur = s.durations.resolve(duration).ok_or_else(|| bad("Choose short, likely or long, or your own length of 1 to 730 days."))?;
    let (mut inp, r) = gather(conn, today_s)?;
    // "Protect the fuel for leaving" (author, 2026-12-10): the plan for this scenario says, or else the default
    // (on for more than 3 days). Off: the fuel kept for leaving goes to the generator first.
    let protect = crate::emergency::protect_leaving_for(conn, &s.id, dur.days, today_s)?;
    if inp.leaving_reserve_gal > 0.0 {
        if protect.on {
            inp.leaving_note = Some(format!("{} gal of fuel kept for leaving is held back ({})", crate::inventory::fuel::say(inp.leaving_reserve_gal), protect.why));
        } else {
            inp.generator_wh += inp.generator_wh_reserve;
            inp.leaving_note = Some(format!("{} gal of fuel kept for leaving goes to the generator first ({})", crate::inventory::fuel::say(inp.leaving_reserve_gal), protect.why));
        }
    }
    if inp.members == 0 {
        return Err(bad("Add the household (with ages and weights) before a Hunker-Down Test."));
    }
    let cold = engine::is_cold(&s, today.month() as u8);
    let fig = assumptions::load(conn)?;
    let grid = s.grid_lost_day.is_some();
    let [best, likely, worst]: [CaseResult; 3] =
        ["best", "likely", "worst"].map(|n| engine::run(&inp, &s, dur.days, cold, engine::Case::new(n, *fig.case(n))));
    let cases: Vec<CaseHeadline> = [&best, &likely, &worst]
    .into_iter()
    .map(|c| {
        let how = assumptions::describe(fig.case(&c.case), grid, cold, inp.solar_watts > 0.0);
        let f = c.failures.first();
        CaseHeadline {
            case: c.case.clone(),
            first: f.map(|f| f.name.clone()),
            day: f.map(|f| f.day),
            headline: f.map(|f| format!("{} runs out on {}", f.name, f.on_day())).unwrap_or_else(|| format!("Everything measured outlasts the {}", dur.label)),
            how,
        }
    })
    .collect();

    // Opportunities: people likely available in this scenario.
    // Not counted: a stale tie (counts as unsure until reconfirmed) or someone rated "no" for a crisis.
    let trust = crate::people::trust::states(conn, today_s)?;
    let available: Vec<String> = crate::people::availability(conn, &s.id)?
        .into_iter()
        .filter(|a| a.counted && !a.household)
        .filter(|a| !trust.get(&a.person_id).is_some_and(|t| t.stale || t.effective.as_deref() == Some("no")))
        .map(|a| a.person_id)
        .collect();
    let mut failures = vec![];
    for f in &likely.failures {
        let day_in = |c: &CaseResult| c.failures.iter().find(|x| x.key == f.key).map(|x| x.day);
        let people: Vec<String> = crate::people::search(conn, &f.need)?
            .into_iter()
            .filter(|m| available.contains(&m.person_id))
            .map(|m| format!("{} ({}): {}", m.name, m.circle, m.why.join("; ")))
            .take(3)
            .collect();
        let remedies = crate::knowledge::search(conn, &f.need, 3).map_err(|e| bad(&e.to_string()))?.into_iter().map(|h| h.title).collect();
        failures.push(FailureRow {
            key: f.key.clone(),
            name: f.name.clone(),
            lifeline: f.lifeline.clone(),
            need: f.need.clone(),
            detail: f.detail.clone(),
            product_id: f.product_id.clone(),
            meal: f.meal.clone(),
            day: f.day,
            best: day_in(&best),
            worst: day_in(&worst),
            remedies,
            people,
        });
    }

    // Limits in order: fixing one reveals the next.
    let mut limits = vec![];
    for (i, f) in failures.iter().enumerate() {
        limits.push(if i == 0 { format!("{} runs out on {}", f.name, f.on_day()) } else { format!("after fixing that, {} is next on {}", f.name.to_lowercase(), f.on_day()) });
    }

    let mut timeline: Vec<Event> = likely.events.iter().map(|(d, t)| Event { day: *d, text: t.clone(), kind: "system".into() }).collect();
    for f in &failures {
        timeline.push(Event { day: f.day, text: format!("{} runs out{}", f.name, f.meal.as_ref().map(|m| format!(" at {m}")).unwrap_or_default()), kind: "failure".into() });
    }
    timeline.sort_by_key(|e| (e.day, e.kind != "system"));

    let lifelines: Vec<LifelineRow> = {
        let mut rows: Vec<LifelineRow> = r
            .lifelines
            .iter()
            .map(|l| {
                let fail_day = failures.iter().filter(|f| f.lifeline == l.id).map(|f| f.day).min();
                let measured = fail_day.is_some() || likely.holds.iter().any(|h| h.lifeline == l.id);
                LifelineRow { id: l.id.clone(), name: l.name.clone(), maslow_tier: l.maslow_tier, fail_day, measured }
            })
            .collect();
        rows.sort_by_key(|l| (l.maslow_tier, l.fail_day.unwrap_or(i64::MAX)));
        rows
    };

    let mut assumptions = vec![
        format!("{} household member{}, as their profiles stand today.", inp.members, if inp.members == 1 { "" } else { "s" }),
        "No resupply: the household lives on what it holds for the whole run [11].".to_string(),
        "The three cases are fixed combinations, not choices: best = a frugal household in mild conditions; likely = a frugal household in harsh conditions; worst = heavy use in harsh conditions. Their figures can be changed under \"Assumptions you can change\".".to_string(),
        format!("Best case: {}", assumptions::describe(&fig.best, grid, cold, inp.solar_watts > 0.0)),
        format!("Likely case: {}", assumptions::describe(&fig.likely, grid, cold, inp.solar_watts > 0.0)),
        format!("Worst case: {}", assumptions::describe(&fig.worst, grid, cold, inp.solar_watts > 0.0)),
    ];
    if s.only.is_some() {
        assumptions.push("Utilities keep working, so stored water, fuel and power are not drawn on. Only food (formula included), medicine and supplements, and hygiene supplies (diapers and paper goods included) are tested.".into());
    }
    if s.water_factor > 1.0 {
        assumptions.push(format!("This scenario raises water need {:.0}% for the heat [1].", (s.water_factor - 1.0) * 100.0));
    }
    if grid {
        assumptions.push("Refrigerator and freezer run on backup power only if listed as a device with watts and hours a day.".into());
        assumptions.push(format!("A generator delivers {:.0}% of its rated output, the load its run time is rated at [9].", GENERATOR_LOAD * 100.0));
        if cold {
            assumptions.push("Cold weather (heating season, October to March [4]): heat is needed once the grid goes, since most furnaces need electricity.".into());
        }
        if inp.device_load_wh_day == 0.0 {
            assumptions.push("No devices with watts and hours a day are recorded, so backup power is not tested.".into());
        }
    }
    if dur.estimate {
        assumptions.push(format!("The {} length ({}) is an estimate; no agency gives one.", duration, dur.label));
    }
    if !r.incomplete_profiles.is_empty() {
        assumptions.push(format!("Not counted (profile incomplete): {}.", r.incomplete_profiles.join(", ")));
    }
    if inp.food_shelf_days.is_none() {
        assumptions.push("Food is not measured yet: add servings and nutrition to food items.".into());
    }

    let swot = swot(conn, &s, &dur, &inp, &r, &failures, &likely, &available)?;
    let actions = suggest(&s, &dur, &inp, &failures);
    let previous = conn
        .query_row(
            // The last saved run of this scenario at ANY length, so the household always sees a comparison.
            "SELECT id, run_on, first_failure, duration, created_at FROM test_run WHERE deleted = 0 AND scenario = ?1 ORDER BY run_on DESC, created_at DESC LIMIT 1",
            params![s.id],
            |x| {
                let d: String = x.get(3)?;
                let duration_label = s.durations.resolve(d.as_str()).map(|v| v.label).unwrap_or_else(|| d.clone());
                Ok(Previous { id: x.get(0)?, run_on: x.get(1)?, run_at: x.get(4)?, first_failure: x.get(2)?, duration: d, duration_label })
            },
        )
        .optional()?;

    Ok(RunResult {
        limiting: failures.first().map(|f| f.name.clone()),
        duration: duration.to_string(),
        duration_days: dur.days,
        duration_label: dur.label.clone(),
        duration_estimate: dur.estimate,
        run_on: today_s.to_string(),
        run_at: now_iso(),
        members: inp.members,
        cold,
        failures,
        limits,
        timeline,
        lifelines,
        holds: likely.holds,
        assumptions,
        swot,
        actions,
        previous,
        cases,
        sources: assumptions::sources(),
        scenario: s,
    })
}

#[allow(clippy::too_many_arguments)]
fn swot(
    conn: &Connection,
    s: &Scenario,
    dur: &engine::Duration,
    inp: &Inputs,
    r: &readiness::Readiness,
    failures: &[FailureRow],
    likely: &CaseResult,
    available: &[String],
) -> Result<Swot, InvError> {
    let mut w = Swot::default();
    // Strengths: what outlasts the run, teach-level skills, lifelines that stay green.
    for h in &likely.holds {
        if let Some(d) = h.days_left {
            w.strengths.push(format!("{} outlasts the {} with about {:.0} days to spare.", h.name, dur.label, d));
        }
    }
    let teach: Vec<String> = crate::planning::person_skills(conn)?
        .into_iter()
        .filter(|p| p.level >= 4)
        .map(|p| format!("{} ({})", p.skill, p.person))
        .collect();
    if !teach.is_empty() {
        w.strengths.push(format!("Skills held at teach level: {}.", teach.join(", ")));
    }
    let green: Vec<String> = r.lifelines.iter().filter(|l| !failures.iter().any(|f| f.lifeline == l.id) && likely.holds.iter().any(|h| h.lifeline == l.id)).map(|l| l.name.clone()).collect();
    if !green.is_empty() {
        w.strengths.push(format!("Lifelines that stay green: {}.", ordinal_list(&green)));
    }
    // Weaknesses: failures in order; needs on a single pathway or the grid alone.
    for f in failures {
        w.weaknesses.push(format!("Day {}: {} runs out ({}).", f.day, f.name, f.detail));
    }
    // Long scenarios (3 months or more): critical gear that may wear out before the end (batch F).
    // The day count is not changed; the flag says what to back up, with a lower-tech choice.
    if dur.days >= 90 {
        w.weaknesses.extend(crate::longevity::short_lived_critical(conn, dur.days)?);
    }
    for n in crate::planning::pathways(conn, r)?.into_iter().filter(|n| n.flagged) {
        w.weaknesses.push(match n.state.as_str() {
            "none" => format!("{}: no pathway recorded.", n.name),
            "grid_only" => format!("{}: hangs on the grid alone.", n.name),
            _ => format!("{}: a single pathway.", n.name),
        });
    }
    // Opportunities: people likely available who can close a gap; renewables; substitutes.
    let mut seen = vec![];
    for f in failures {
        for p in &f.people {
            if !seen.contains(p) {
                w.opportunities.push(format!("For {}: {p}", f.name.to_lowercase()));
                seen.push(p.clone());
            }
        }
    }
    if available.is_empty() {
        w.opportunities.push("No one outside the household is rated likely available for this scenario yet (Relationships screen).".into());
    }
    let renew: Vec<String> = conn
        .prepare("SELECT name FROM product WHERE deleted = 0 AND active = 1 AND renewable = 'renewable' ORDER BY name LIMIT 6")?
        .query_map([], |x| x.get(0))?
        .collect::<Result<_, _>>()?;
    if !renew.is_empty() {
        w.opportunities.push(format!("Renewable sources: {}.", renew.join(", ")));
    }
    for f in failures.iter().filter(|f| f.product_id.is_some()) {
        let subs: Vec<String> = conn
            .prepare(
                "SELECT p.name FROM link l JOIN product p ON p.id = l.from_id
                 WHERE l.deleted = 0 AND l.link_type = 'substitute_for' AND l.from_type = 'product' AND l.to_type = 'product' AND l.to_id = ?1 AND p.deleted = 0",
            )?
            .query_map([f.product_id.as_ref().unwrap()], |x| x.get(0))?
            .collect::<Result<_, _>>()?;
        if !subs.is_empty() {
            w.opportunities.push(format!("Substitutes on hand for {}: {}.", f.name, subs.join(", ")));
        }
    }
    // Threats: the scenario's cascades and pressures, outside dependencies at risk.
    if !s.removes.is_empty() {
        w.threats.push(format!("The scenario takes away: {}.", ordinal_list(&s.removes)));
    }
    w.threats.extend(s.threats.iter().cloned());
    for d in crate::planning::dependencies(conn)?.into_iter().filter(|d| d.removed_on.is_none() && (d.risk == "high" || d.risk == "medium")) {
        w.threats.push(format!("Outside dependency at {} risk: {}{}.", d.risk, d.name, d.backup.map(|b| format!(" (backup: {b})")).unwrap_or_else(|| " (no backup)".into())));
    }
    if !inp.needs_care.is_empty() && (s.id == "extreme_heat" || s.cold != "never") {
        w.threats.push(format!("{} need{} ongoing care and will feel {} first.", ordinal_list(&inp.needs_care), if inp.needs_care.len() == 1 { "s" } else { "" }, if s.id == "extreme_heat" { "the heat" } else { "the cold" }));
    }
    Ok(w)
}

/// 3 to 5 actions ranked by leverage: the earliest failures first (each fix
/// moves the limit outward), then single pathways.
fn suggest(s: &Scenario, dur: &engine::Duration, inp: &Inputs, failures: &[FailureRow]) -> Vec<SuggestedAction> {
    let tier_of = |lifeline: &str| readiness::lifeline_specs().into_iter().find(|l| l.id == lifeline).map(|l| l.maslow_tier).unwrap_or(2);
    let mut out: Vec<SuggestedAction> = vec![];
    let short = |f: &FailureRow| (dur.days - f.day + 1).max(1) as f64;
    for f in failures {
        let (title, detail, kind) = match f.key.as_str() {
            "water" => {
                let rate = inp.members as f64 * crate::readiness::WATER_GAL_PER_PERSON_DAY * s.water_factor;
                (format!("Store about {:.0} more gallons of water", (rate * short(f)).ceil()), format!("Water runs out on day {}; this carries the household through the {}.", f.day, dur.label), "stock")
            }
            "food" => (format!("Add about {:.0} days of shelf-stable food for the household", short(f).ceil()), format!("Food runs out on {}{}.", f.on_day(), inp.food_limiting.as_ref().map(|l| format!(", {l} first")).unwrap_or_default()), "stock"),
            "heat" => (format!("Lay in heat that works without the grid for {:.0} more days", short(f).ceil()), "A wood stove with seasoned wood, or a heater rated for indoor use with its fuel and a carbon monoxide alarm.".into(), "pathway"),
            "cooking" => (format!("Add about {:.0} meals of cooking fuel", (short(f) * engine::MEALS_PER_DAY).ceil()), "The stove needs the grid; camp-stove fuel takes over.".into(), "stock"),
            "power" => ("Add backup power for the devices that must run".into(), format!("Backup power runs out on day {}: more battery, generator fuel, or solar.", f.day), "pathway"),
            "phones" => ("Get a battery or hand-crank radio, with spare batteries".into(), "Phones and internet go down the day after the grid; a radio keeps the household informed.".into(), "stock"),
            k if k.starts_with("device:") => continue,
            _ => (format!("Stock more {}", f.name), format!("{} runs out on day {} ({}).", f.name, f.day, f.detail), "stock"),
        };
        out.push(SuggestedAction { key: f.key.clone(), title, detail, lifeline: Some(f.lifeline.clone()), maslow_tier: tier_of(&f.lifeline), kind: kind.into(), underway: None, underway_goal: None });
        if let Some(p) = f.people.first() {
            if !out.iter().any(|a| a.key == format!("ask:{}", f.key)) {
                out.push(SuggestedAction {
                    key: format!("ask:{}", f.key),
                    title: format!("Talk now with {}", p.split(" (").next().unwrap_or(p)),
                    detail: format!("Likely available in this scenario and can help with {}: {p}.", f.name.to_lowercase()),
                    lifeline: Some(f.lifeline.clone()),
                    maslow_tier: 3,
                    kind: "pathway".into(),
                    underway: None,
                    underway_goal: None,
                });
            }
        }
        if out.len() >= 5 {
            break;
        }
    }
    if out.is_empty() {
        out.push(SuggestedAction {
            key: "longer".into(),
            title: "Try the long duration next".into(),
            detail: format!("Everything measured outlasts the {}. Test the long case to find the next limit.", dur.label),
            lifeline: None,
            maslow_tier: 1,
            kind: "other".into(),
            underway: None,
            underway_goal: None,
        });
    }
    out.truncate(5);
    out
}

// ------------------------------------------------------------- snapshots

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedRun {
    pub id: String,
    pub scenario: String,
    pub scenario_name: String,
    pub duration: String,
    pub duration_label: String,
    pub run_on: String,
    pub run_at: String,
    pub first_failure: Option<f64>,
    pub limiting: Option<String>,
    pub approved: Vec<String>,
}

/// Run and save a snapshot. Returns the saved run's id and its result.
pub fn run_and_save(conn: &Connection, scenario: &str, duration: &str, today: &str) -> Result<(String, RunResult), InvError> {
    let mut res = compute(conn, scenario, duration, today)?;
    let id = new_id();
    let now = now_iso();
    res.run_at = now.clone();
    conn.execute(
        "INSERT INTO test_run (id, scenario, duration, duration_days, run_on, first_failure, result, created_at, modified_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![id, scenario, duration, res.duration_days, today, res.failures.first().map(|f| f.day as f64), serde_json::to_string(&res).unwrap(), now],
    )?;
    db::log_change(conn, "test_run", Some(&id), "run", &format!("Hunker-Down Test: {} ({})", res.scenario.name, res.duration_label))?;
    Ok((id, res))
}

pub fn saved(conn: &Connection) -> Result<Vec<SavedRun>, InvError> {
    let names = engine::scenarios();
    let mut stmt = conn.prepare("SELECT id, scenario, duration, run_on, first_failure, result, approved, created_at FROM test_run WHERE deleted = 0 ORDER BY run_on DESC, created_at DESC")?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<f64>>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?, r.get::<_, String>(7)?))
    })?;
    let mut out = vec![];
    for row in rows {
        let (id, scenario, duration, run_on, first_failure, result, approved, run_at) = row?;
        let res: Option<RunResult> = serde_json::from_str(&result).ok();
        let sc = names.iter().find(|s| s.id == scenario);
        out.push(SavedRun {
            scenario_name: sc.map(|s| s.name.clone()).unwrap_or_else(|| scenario.clone()),
            duration_label: res.as_ref().map(|r| r.duration_label.clone()).unwrap_or_else(|| duration.clone()),
            limiting: res.and_then(|r| r.limiting),
            approved: serde_json::from_str(&approved).unwrap_or_default(),
            id,
            scenario,
            duration,
            run_on,
            run_at,
            first_failure,
        });
    }
    Ok(out)
}

pub fn get(conn: &Connection, id: &str) -> Result<RunResult, InvError> {
    let json: String = conn
        .query_row("SELECT result FROM test_run WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("That run is no longer saved."))?;
    serde_json::from_str(&json).map_err(|e| bad(&format!("The saved run can't be read: {e}")))
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE test_run SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

/// What failure looks like if the action is not taken: the finding it came from, in the run's own terms.
fn anti_vision(res: &RunResult, a: &SuggestedAction) -> String {
    let key = a.key.strip_prefix("ask:").unwrap_or(&a.key);
    let when = format!("In a {} ({})", res.scenario.name.to_lowercase(), res.duration_label);
    match res.failures.iter().find(|f| f.key == key) {
        Some(f) => {
            let range = match (f.best, f.worst) {
                (Some(b), Some(w)) if b != w => format!(" (day {w} at worst, day {b} at best)"),
                (None, Some(w)) => format!(" (day {w} at worst; it holds at best)"),
                _ => String::new(),
            };
            format!("If nothing changes: {when}, {} runs out on day {}{range}. {}", f.name.to_lowercase(), f.day, f.detail)
        }
        None => format!("If nothing changes: {when}. {}", a.detail),
    }
}

/// Make the approved actions goals (nothing is added on its own). Returns the new goal ids.
pub fn approve(conn: &Connection, run_id: &str, keys: &[String], today_s: &str) -> Result<Vec<String>, InvError> {
    let res = get(conn, run_id)?;
    let today = parse_date(today_s)?;
    let mut approved: Vec<String> =
        serde_json::from_str(&conn.query_row("SELECT approved FROM test_run WHERE id = ?1", [run_id], |r| r.get::<_, String>(0))?).unwrap_or_default();
    let target = (today + time::Duration::days(90)).to_string();
    let tx = db::Atomic::begin(conn)?;
    let mut ids = vec![];
    for k in keys {
        if approved.contains(k) {
            continue;
        }
        let a = res.actions.iter().find(|a| &a.key == k).ok_or_else(|| bad("That action is not part of this run."))?;
        // Already being pursued: keep the one goal, don't add a second.
        if crate::planning::active_same(&tx, &a.title, Some(&format!("testrun:{}", a.key)))?.is_some() {
            approved.push(k.clone());
            continue;
        }
        let goal = crate::planning::GoalInput {
            title: a.title.clone(),
            kind: Some(a.kind.clone()),
            lifeline: a.lifeline.clone(),
            maslow_tier: Some(a.maslow_tier),
            target_date: target.clone(),
            notes: Some(format!("From Hunker-Down Test: {} ({}), {}. {}", res.scenario.name, res.duration_label, res.run_on, a.detail)),
            anti_vision: Some(anti_vision(&res, a)),
            source_key: Some(format!("testrun:{}", a.key)),
            ..Default::default()
        };
        ids.push(crate::planning::save_goal(&tx, None, &goal, today_s)?);
        approved.push(k.clone());
    }
    tx.execute("UPDATE test_run SET approved = ?2, modified_at = ?3 WHERE id = ?1", params![run_id, serde_json::to_string(&approved).unwrap(), now_iso()])?;
    tx.commit()?;
    Ok(ids)
}

// --------------------------------------------------- after-action reviews

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewInput {
    pub run_id: Option<String>,
    pub kind: String,
    pub on_date: String,
    pub what_happened: String,
    pub why: Option<String>,
    pub what_changes: Option<String>,
    /// Batch H: the kind of situation it was (Cynefin), optional.
    pub cynefin: Option<String>,
    /// The network audit: which ties held, which broke, which are new.
    #[serde(flatten)]
    pub ties: crate::emergency::network::TieAudit,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub run_id: Option<String>,
    pub kind: String,
    pub on_date: String,
    pub recorded_at: String,
    pub what_happened: String,
    pub why: Option<String>,
    pub what_changes: Option<String>,
    pub cynefin: Option<String>,
    #[serde(flatten)]
    pub ties: crate::emergency::network::TieAudit,
}

pub fn save_review(conn: &Connection, r: &ReviewInput) -> Result<String, InvError> {
    if !["test_run", "drill", "real_event"].contains(&r.kind.as_str()) {
        return Err(bad("A review is of a Hunker-Down Test, a drill or a real event."));
    }
    parse_date(&r.on_date).map_err(|_| bad("Date: use a date like 2026-11-19."))?;
    if r.what_happened.trim().is_empty() {
        return Err(bad("Say what happened."));
    }
    if let Some(run) = &r.run_id {
        get(conn, run)?;
    }
    let clean = |s: &Option<String>| s.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let (held, broke, new) = r.ties.clean(conn)?.json();
    let cynefin = crate::complexity::domain(&r.cynefin)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO after_action (id, run_id, kind, on_date, what_happened, why, what_changes, created_at, modified_at, ties_held, ties_broke, ties_new, cynefin)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9,?10,?11,?12)",
        params![id, r.run_id, r.kind, r.on_date, r.what_happened.trim(), clean(&r.why), clean(&r.what_changes), now_iso(), held, broke, new, cynefin],
    )?;
    db::log_change(conn, "after_action", Some(&id), "saved", "After-action review")?;
    Ok(id)
}

pub fn reviews(conn: &Connection, run_id: Option<&str>) -> Result<Vec<Review>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT id, run_id, kind, on_date, what_happened, why, what_changes, created_at, ties_held, ties_broke, ties_new, cynefin FROM after_action
         WHERE deleted = 0 AND (?1 IS NULL OR run_id = ?1) ORDER BY on_date DESC, created_at DESC",
    )?;
    let rows = stmt.query_map([run_id], |r| {
        let list = |s: String| serde_json::from_str::<Vec<String>>(&s).unwrap_or_default();
        Ok(Review {
            id: r.get(0)?, run_id: r.get(1)?, kind: r.get(2)?, on_date: r.get(3)?, what_happened: r.get(4)?, why: r.get(5)?, what_changes: r.get(6)?, recorded_at: r.get(7)?, cynefin: r.get(11)?,
            ties: crate::emergency::network::TieAudit { ties_held: list(r.get(8)?), ties_broke: list(r.get(9)?), ties_new: list(r.get(10)?) },
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn delete_review(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE after_action SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

/// The lifeline's display name, for the briefing.
pub fn lifeline_label(id: &str) -> String {
    lifeline_name(id)
}

/// Mark each suggested action an active goal is already pursuing ("Goal underway"), so
/// the screen shows its progress instead of offering a second goal.
pub fn mark_underway(conn: &Connection, r: &mut RunResult, today: &str) -> Result<(), InvError> {
    let list = crate::planning::underway(conn, today)?;
    for a in r.actions.iter_mut() {
        let u = crate::planning::find_underway(&list, &a.title, Some(&format!("testrun:{}", a.key)));
        a.underway = u.map(|u| u.label.clone());
        a.underway_goal = u.map(|u| u.goal_id.clone());
    }
    Ok(())
}
