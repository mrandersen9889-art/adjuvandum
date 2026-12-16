//! The day-by-day engine (spec, "How a run works"). Pure: it takes what the
//! household holds and the scenario's effects, and returns failure days. No
//! database, so every figure can be checked by hand.
//!
//! ```text
//!   day 1 ──► day 2 ──► ... ──► day N
//!     each day: systems the scenario removes switch off (grid, municipal water),
//!               cascades follow (grid ─► heat, cooking, cold chain, phones),
//!               every stock is drawn down at the household's daily rate,
//!               the first day a stock can't cover the day is its failure day.
//! ```
//!
//! A stock of S units drawn at R a day from day 1 fails on day ⌊S ÷ R⌋ + 1:
//! 10 gallons at 4 a day cover days 1 and 2 (8 gal), and day 3 is short.

use super::assumptions::{CaseFigures, HEATING_MONTHS};
use serde::{Deserialize, Serialize};

/// What the household holds, as Hunker-Down Test sees it (gathered from readiness and inventory).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs {
    pub members: usize,
    /// Members who need ongoing care (heat and cold weigh on them first).
    pub needs_care: Vec<String>,
    /// Days of food at normal intake, shelf-stable only (None: food not measured).
    pub food_shelf_days: Option<f64>,
    /// Days of food including refrigerated and frozen food (at least the shelf figure).
    pub food_power_days: Option<f64>,
    /// The same two at reduced rations, from Readiness: food lasts longer, cooking fuel does not
    /// (review finding 3). None: the normal figure × 1.5.
    pub food_shelf_days_reduced: Option<f64>,
    pub food_power_days_reduced: Option<f64>,
    /// The nutrient that sets the food figure.
    pub food_limiting: Option<String>,
    /// Stored drinking water, less what the food needs to prepare it (gal).
    pub water_gal: f64,
    /// Filter capacity left (gal): counts only in the best case (a raw water source at hand).
    pub filter_gal: f64,
    /// Cooking-fuel meals on hand (None: no cooking fuel and no food needing heat).
    pub cooking_meals: Option<f64>,
    /// Backup electricity: batteries (Wh) and generator output from the fuel on hand (Wh).
    pub battery_wh: f64,
    pub generator_wh: f64,
    /// Generator output from the fuel kept for leaving (Wh): added when the plan does not protect it.
    pub generator_wh_reserve: f64,
    /// Fuel kept for leaving (gal), and what this run does with it (shown on the first day).
    pub leaving_reserve_gal: f64,
    pub leaving_note: Option<String>,
    /// Burners the household kept after two warnings: said on the first day, in the timeline.
    pub unsafe_note: Option<String>,
    /// Solar production a day (Wh), already worked out (tests); see solar_watts.
    pub solar_wh_day: f64,
    /// Devices that must run (watts × hours a day), Wh a day, and their names.
    pub device_load_wh_day: f64,
    pub powered_devices: Vec<String>,
    /// A refrigerator or freezer is among the powered devices, so backup power keeps the cold chain.
    pub fridge_on_backup: bool,
    /// Days of heat from sources that don't need the grid, already worked out (tests); the
    /// gathered household adds heater fuel and firewood below, scaled by each case.
    pub heat_days: f64,
    /// Hours of fuel-heater running time the fuel on hand gives.
    pub heater_fuel_hours: f64,
    /// Each fuel's heat in words, with what burns it, shown on the Heat line.
    pub heat_parts: Vec<String>,
    /// Why no heater is counted and what to do, as Readiness says it (author, 2026-12-08: the Test said only
    /// "No heat source that works without the grid").
    pub heat_note: Option<String>,
    /// Firewood on hand, in full cords.
    pub cords: f64,
    /// Solar panels, in watts (each case gives the Wh a day per watt).
    pub solar_watts: f64,
    /// A radio (any Communications item) on hand.
    pub has_radio: bool,
    /// Critical items with a use rate.
    pub items: Vec<ItemStock>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemStock {
    pub product_id: String,
    pub name: String,
    pub unit: String,
    /// Lifeline ids it serves.
    pub lifelines: Vec<String>,
    pub on_hand: f64,
    pub per_day: f64,
    /// Category code and subcategory, for scenarios that draw on some supplies only.
    pub code: i64,
    pub sub: Option<String>,
}

/// A scenario's effects (data/reference/scenarios.json).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    pub durations: Durations,
    pub grid_lost_day: Option<i64>,
    pub water_lost_day: Option<i64>,
    /// "always", "season" (the heating season, October to March) or "never".
    pub cold: String,
    pub water_factor: f64,
    pub removes: Vec<String>,
    pub tried_first: String,
    pub then: String,
    pub facts: String,
    pub sources: String,
    pub threats: Vec<String>,
    pub availability_hint: String,
    /// When set, only these supplies are drawn on: "code" (a whole category) or
    /// "code/Subcategory". Job loss: food, medicine and supplements, hygiene,
    /// formula and diapers; utilities keep working (user decision, 2026-11-19).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Vec<String>>,
    /// Sudden events: what the moment it hits looks like ("Under 10 minutes ..."). The plan's
    /// "When it hits" steps cover it; supplies cover the aftermath (user decision, 2026-11-20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impact: Option<String>,
    /// The lengths count only the aftermath (tornado, flood), not the moment it hits.
    #[serde(default)]
    pub aftermath_lengths: bool,
}

impl Scenario {
    /// Whether this scenario draws on a supply in category `code` and subcategory `sub`.
    pub fn draws_on(&self, code: i64, sub: Option<&str>) -> bool {
        match &self.only {
            None => true,
            Some(list) => list.iter().any(|x| match x.split_once('/') {
                None => x == &code.to_string(),
                Some((c, s)) => c == code.to_string() && Some(s) == sub,
            }),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Durations {
    pub short: Duration,
    pub likely: Duration,
    pub long: Duration,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Duration {
    pub days: i64,
    pub label: String,
    #[serde(default)]
    pub estimate: bool,
}

impl Durations {
    pub fn get(&self, key: &str) -> Option<&Duration> {
        match key {
            "short" => Some(&self.short),
            "likely" => Some(&self.likely),
            "long" => Some(&self.long),
            _ => None,
        }
    }

    /// A preset ("short", "likely", "long") or the household's own length,
    /// given as a number of days ("45"). The scenario's other facts (what it
    /// takes away and on which day) stay as they are.
    pub fn resolve(&self, key: &str) -> Option<Duration> {
        if let Some(d) = self.get(key) {
            return Some(d.clone());
        }
        let days: i64 = key.trim().parse().ok()?;
        (1..=OWN_MAX_DAYS).contains(&days).then(|| Duration { days, label: own_label(days), estimate: false })
    }
}

/// The household's own length (batch G): 1 day to 2 years.
pub const OWN_MAX_DAYS: i64 = 730;

/// "45 days (your own length)".
pub fn own_label(days: i64) -> String {
    format!("{days} day{} (your own length)", if days == 1 { "" } else { "s" })
}

pub fn scenarios() -> Vec<Scenario> {
    #[derive(Deserialize)]
    struct File {
        scenarios: Vec<Scenario>,
    }
    static JSON: &str = include_str!("../../../data/reference/scenarios.json");
    serde_json::from_str::<File>(JSON).expect("data/reference/scenarios.json").scenarios
}

/// Best, likely and worst: the same stocks under kinder or harsher figures
/// (spec: "a range (best, likely, worst) with its assumptions listed"). The
/// figures come from assumptions.rs: sourced defaults the household can change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Case {
    pub name: &'static str,
    pub f: CaseFigures,
}

impl Case {
    pub fn new(name: &'static str, f: CaseFigures) -> Case {
        Case { name, f }
    }
    /// Days refrigerated and frozen food keeps after power is lost.
    fn cold_chain_hold(&self) -> f64 {
        self.f.cold_hold_hours / 24.0
    }
}

/// Cooked meals a day (readiness).
pub const MEALS_PER_DAY: f64 = crate::readiness::COOKED_MEALS_PER_DAY;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// "water", "food", "power", "heat", "cooking", "phones", "device:<name>", "item:<product id>".
    pub key: String,
    pub name: String,
    pub lifeline: String,
    /// The need it serves, for remedies and people: water, food, heat, light, medicine, communication, power.
    pub need: String,
    pub day: i64,
    pub detail: String,
    pub product_id: Option<String>,
    /// Food only: the first meal of the failing day that can't be covered (breakfast, lunch, supper).
    pub meal: Option<String>,
}

impl Failure {
    /// "day 7", or for food "day 7, at lunch".
    pub fn on_day(&self) -> String {
        on_day(self.day, self.meal.as_deref())
    }
}

/// "day 7", or with a meal "day 7, at lunch" (author, 2026-12-05: the meal on the visible line).
pub fn on_day(day: i64, meal: Option<&str>) -> String {
    match meal {
        Some(m) => format!("day {day}, at {m}"),
        None => format!("day {day}"),
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Holding {
    pub key: String,
    pub name: String,
    pub lifeline: String,
    /// Days of it left when the run ends (None: not drawn on in this scenario).
    pub days_left: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaseResult {
    pub case: String,
    /// In the order they happen.
    pub failures: Vec<Failure>,
    /// What outlasts the run.
    pub holds: Vec<Holding>,
    /// Day the grid and municipal water go, and the phones (cascade).
    pub events: Vec<(i64, String)>,
}

/// One stock drawn at a steady rate from a start day; its failure day, if any, within `days`.
fn fail_day(pool: f64, rate: f64, start: i64, days: i64) -> Option<i64> {
    if rate <= 0.0 {
        return None;
    }
    let mut left = pool;
    for d in start.max(1)..=days {
        if left + 1e-9 < rate {
            return Some(d);
        }
        left -= rate;
    }
    None
}

fn days_left(pool: f64, rate: f64, start: i64, days: i64) -> Option<f64> {
    if rate <= 0.0 || start > days {
        return None;
    }
    let used = rate * (days - start.max(1) + 1) as f64;
    Some(((pool - used) / rate).max(0.0))
}

pub fn is_cold(s: &Scenario, month: u8) -> bool {
    match s.cold.as_str() {
        "always" => true,
        "season" => HEATING_MONTHS.contains(&month),
        _ => false,
    }
}

/// Run one case over `days`. `cold` says whether heat is needed once the grid is gone.
/// The meals of a day, in order: food is drawn a third of the day's need at a time.
pub const MEALS: &[&str] = &["breakfast", "lunch", "supper"];

pub fn run(inp: &Inputs, s: &Scenario, days: i64, cold: bool, c: Case) -> CaseResult {
    let mut failures = vec![];
    let mut holds = vec![];
    let mut events = vec![];
    // The first meal short, set on the food failure once every line is drawn.
    let mut food_meal: Option<String> = None;
    let mut push = |key: &str, name: &str, lifeline: &str, need: &str, day: Option<i64>, detail: String, left: Option<f64>, pid: Option<String>| match day {
        Some(day) => failures.push(Failure { key: key.into(), name: name.into(), lifeline: lifeline.into(), need: need.into(), day, detail, product_id: pid, meal: None }),
        None => holds.push(Holding { key: key.into(), name: name.into(), lifeline: lifeline.into(), days_left: left }),
    };
    let grid = s.grid_lost_day.filter(|g| *g <= days);
    let solar_wh_day = inp.solar_wh_day + inp.solar_watts * c.f.solar_wh_per_watt;
    let heat_days = inp.heat_days + inp.heater_fuel_hours / c.f.heater_hours + inp.cords * c.f.days_per_cord;
    if let Some(g) = grid {
        events.push((g, "Grid power is lost".to_string()));
    }
    if let Some(n) = &inp.unsafe_note {
        events.push((1, format!("⚠ {n}")));
    }
    if let Some(n) = &inp.leaving_note {
        events.push((1, format!("Fuel kept for leaving: {n}")));
    }

    // ---- power: backup batteries and generator fuel against the devices that must run.
    // Run time (days from the start) when the cold chain loses power.
    let mut power_end: Option<f64> = None;
    if let Some(g) = grid {
        let net = (inp.device_load_wh_day - solar_wh_day).max(0.0);
        if inp.device_load_wh_day > 0.0 {
            let pool = inp.battery_wh + inp.generator_wh;
            let day = fail_day(pool, net, g, days);
            power_end = Some(if inp.fridge_on_backup {
                match day {
                    Some(d) => (d - 1) as f64,
                    None => f64::INFINITY,
                }
            } else {
                (g - 1) as f64
            });
            let detail = format!(
                "{:.0} Wh of batteries and generator fuel against {:.0} Wh a day for {}{}",
                pool,
                inp.device_load_wh_day,
                inp.powered_devices.join(", "),
                if solar_wh_day > 0.0 { format!(", less {:.0} Wh a day of solar", solar_wh_day) } else { String::new() }
            );
            push("power", "Backup power", "energy", "power", day, detail, days_left(pool, net, g, days), None);
            if let Some(d) = day {
                for dev in &inp.powered_devices {
                    push(&format!("device:{dev}"), &format!("{dev} (needs power)"), "health", "medicine", Some(d), "Stops when backup power runs out.".into(), None, None);
                }
            }
        } else {
            power_end = Some((g - 1) as f64);
        }
    }

    // ---- water: drawn once municipal water is lost.
    let water_rate = inp.members as f64 * c.f.water_gal * s.water_factor;
    if let Some(w) = s.water_lost_day.map(|w| (w - c.f.water_lost_earlier_days).max(1)).filter(|w| *w <= days) {
        events.push((w, "Municipal water is lost or unsafe".to_string()));
        let pool = inp.water_gal + if c.f.filters_count { inp.filter_gal } else { 0.0 };
        let detail = format!("{pool:.0} gal stored{} at {water_rate:.1} gal a day", if c.f.filters_count && inp.filter_gal > 0.0 { " and filterable" } else { "" });
        push("water", "Water", "food_water_shelter", "water", fail_day(pool, water_rate, w, days), detail, days_left(pool, water_rate, w, days), None);
    }

    // ---- food: drawn meal by meal, three a day (author, 2026-12-04: "not all the beans are used at once
    // but only as needed for a well-balanced diet"). Each meal is a third of the day's need from all the
    // food together, as Readiness counts it; refrigerated and frozen food first while the cold chain
    // holds, then shelf-stable. The day fails at the first meal that can't be covered.
    if let Some(shelf) = inp.food_shelf_days {
        // At reduced rations, Readiness's own reduced figures (cooking fuel not stretched).
        let stretch = 1.0 / crate::readiness::REDUCED_RATION;
        let (shelf, power) = if c.f.reduced_rations {
            let s = inp.food_shelf_days_reduced.unwrap_or(shelf * stretch);
            (s, inp.food_power_days_reduced.or(inp.food_power_days.map(|p| p * stretch)).map(|p| p.max(s)))
        } else {
            (shelf, inp.food_power_days)
        };
        let mut shelf_left = shelf;
        let mut cold_left = (power.unwrap_or(shelf) - shelf).max(0.0);
        let cold_end = power_end.map(|p| p + c.cold_chain_hold()).unwrap_or(f64::INFINITY);
        let mut day = None;
        let mut short_at = "";
        'days: for d in 1..=days {
            for (m, meal) in MEALS.iter().enumerate() {
                let mut need = 1.0 / MEALS.len() as f64;
                if ((d - 1) as f64 + m as f64 / MEALS.len() as f64) < cold_end - 1e-9 {
                    let take = cold_left.min(need);
                    cold_left -= take;
                    need -= take;
                }
                if shelf_left + 1e-9 < need {
                    day = Some(d);
                    short_at = meal;
                    break 'days;
                }
                shelf_left -= need;
            }
        }
        let detail = format!(
            "{:.1} days of shelf-stable food{}{}",
            shelf,
            if power.unwrap_or(shelf) > shelf { format!(" plus {:.1} of refrigerated and frozen food while it keeps", power.unwrap_or(shelf) - shelf) } else { String::new() },
            inp.food_limiting.as_ref().map(|l| format!("; {l} runs out first")).unwrap_or_default()
        ) + &if short_at.is_empty() { String::new() } else { format!("; drawn meal by meal, {short_at} is the first meal short") };
        let left = day.is_none().then_some(shelf_left);
        push("food", "Food", "food_water_shelter", "food", day, detail, left, None);
        food_meal = (!short_at.is_empty()).then(|| short_at.to_string());
    }

    if let Some(g) = grid {
        // ---- cooking fuel: the stove needs the grid; camp-stove fuel takes over.
        if let Some(meals) = inp.cooking_meals {
            let detail = format!("{meals:.0} meals of cooking fuel at {MEALS_PER_DAY:.0} a day");
            push("cooking", "Cooking fuel", "energy", "heat", fail_day(meals, MEALS_PER_DAY, g, days), detail, days_left(meals, MEALS_PER_DAY, g, days), None);
        }
        // ---- heat: most furnaces need electricity.
        if cold {
            let detail = if heat_days > 0.0 {
                // Never "0 days" (author's hand-test, 2026-12-09): under a day it is hours, and each fuel
                // says what burns it, so a short figure can be traced to its hours a day or its stock.
                let mut parts = inp.heat_parts.clone();
                if inp.cords > 0.0 {
                    parts.push(format!("Firewood: {} cords, {}", crate::inventory::fuel::say(inp.cords), super::say_days(inp.cords * c.f.days_per_cord)));
                }
                let mut d = format!("{} of heat that doesn't need the grid", super::say_days(heat_days));
                if !parts.is_empty() {
                    d.push_str(&format!(". {}", parts.join(". ")));
                }
                d
            } else {
                let why = inp.heat_note.as_deref().map(|n| n.trim().trim_end_matches('.').to_string()).filter(|n| !n.is_empty());
                let why = why.unwrap_or_else(|| "No heater that burns fuel and no firewood entered yet: add a heater on Fuel & Heating › 2. Burners, or firewood under Inventory › Utilities › Firewood".into());
                format!("No heat source that works without the grid. {why}")
            };
            push("heat", "Heat", "energy", "heat", fail_day(heat_days, 1.0, g, days), detail, days_left(heat_days, 1.0, g, days), None);
        }
        // ---- phones and internet.
        let phones = g + c.f.phones_after_grid_days;
        if phones <= days {
            events.push((phones, "Phones and internet go down".to_string()));
            if !inp.has_radio {
                push("phones", "Communications", "communications", "communication", Some(phones), "No radio on hand once phones and internet go down".into(), None, None);
            }
        }
    }

    // ---- critical items with a use rate, drawn every day.
    for i in inp.items.iter().filter(|i| s.draws_on(i.code, i.sub.as_deref())) {
        let rate = i.per_day * c.f.item_rate;
        let lifeline = i.lifelines.first().cloned().unwrap_or_default();
        let need = need_of(&lifeline);
        let detail = format!("{:.1} {} on hand at {:.2} a day", i.on_hand, i.unit, rate);
        push(&format!("item:{}", i.product_id), &i.name, &lifeline, need, fail_day(i.on_hand, rate, 1, days), detail, days_left(i.on_hand, rate, 1, days), Some(i.product_id.clone()));
    }

    if let Some(f) = failures.iter_mut().find(|f| f.key == "food") {
        f.meal = food_meal;
    }
    failures.sort_by(|a, b| a.day.cmp(&b.day).then(a.name.cmp(&b.name)));
    events.sort();
    CaseResult { case: c.name.into(), failures, holds, events }
}

/// The need a lifeline's items serve, for remedies and people.
pub fn need_of(lifeline: &str) -> &'static str {
    match lifeline {
        "food_water_shelter" => "food",
        "health" => "medicine",
        "energy" => "heat",
        "communications" => "communication",
        "transportation" => "transport",
        "safety" => "security",
        "hazmat" => "sanitation",
        _ => "other",
    }
}
