//! Fuel for cooking, heating and lighting (author, 2026-12-07: "Option #1 ... most people don't know
//! burn rates, capacities and durations ... they need to almost look at the size of the fuel source
//! and its kind and have all the derivative information explained").
//!
//! ```text
//!   a container: its kind (Fuel type) and size (Fuel in each container, as printed)
//!       └─► energy: size × the fuel's sourced heat figure (Btu a lb or a gal)
//!   each stove, heater and light that burns that fuel (Burners)
//!       stove:  fuel one meal takes                 → meals one container gives
//!       heater: Btu an hour (its label) or fuel an hour → hours one container gives
//!       light:  fuel an hour (or a fill and its hours)  → hours one container gives
//!   a day's draw, per fuel: the hungriest stove × 2 cooked meals
//!                         + every heater × its hours a day + every light × its hours a day
//!   days the fuel lasts with everything running = fuel on hand ÷ a day's draw
//! ```
//!
//! Units are worked out for the household: oz, lb, g and kg convert among themselves, as do fl oz,
//! ml, L and gal; weight and volume convert through the fuel's two sourced heat figures when it has
//! both (propane: Btu a lb and Btu a gal). Nothing here is stored.

use super::stoves::{convert, Heat, Row, Stove, Table};
use crate::readiness::{num, COOKED_MEALS_PER_DAY};
use serde::Serialize;

/// Btu in `amount` `unit` of the fuel in `r`, from its sourced heat figures.
pub fn btu(r: &Row, amount: f64, unit: &str) -> Option<f64> {
    r.heat.iter().find_map(|h| convert(amount, unit, &h.per).map(|x| x * h.btu))
}

/// The heat figure used for `unit`, to show the household where a number came from.
pub fn heat_for<'a>(r: &'a Row, unit: &str) -> Option<&'a Heat> {
    r.heat.iter().find(|h| convert(1.0, unit, &h.per).is_some()).or(r.heat.first())
}

/// `amount` `from` in `to`: directly when both are weights or both volumes, else through the fuel's energy.
pub fn amount_in(r: Option<&Row>, amount: f64, from: &str, to: &str) -> Option<f64> {
    convert(amount, from, to).or_else(|| {
        let r = r?;
        let per = btu(r, 1.0, to)?;
        (per > 0.0).then(|| btu(r, amount, from).map(|b| b / per)).flatten()
    })
}

/// A heater's or light's fuel an hour, in `to`: its own fuel an hour, or its Btu an hour ÷ the fuel's energy.
pub fn per_hour(r: Option<&Row>, s: &Stove, to: &str) -> Option<f64> {
    if let (Some(v), Some(u)) = (s.fuel_per_hour, s.fuel_unit.as_deref()) {
        return amount_in(r, v, u, to);
    }
    let b = s.btu_per_hour?;
    let per = btu(r?, 1.0, to)?;
    (per > 0.0).then(|| b / per)
}

/// A stove's fuel for one meal, in `to`.
pub fn per_meal(r: Option<&Row>, s: &Stove, to: &str) -> Option<f64> {
    amount_in(r, s.fuel_per_meal?, s.fuel_unit.as_deref()?, to)
}

/// A stove's fuel an hour on the flame, in `to`: its own rate, its burner of the list, or else the table's
/// fill and how long it burns (Trangia's 100 ml in 25 minutes).
pub fn cook_per_hour(r: Option<&Row>, s: &Stove, to: &str) -> Option<f64> {
    per_hour(r, s, to).or_else(|| {
        let f = r?.fill.as_ref()?;
        amount_in(r, f.amount * 60.0 / f.minutes, &f.unit, to)
    })
}

/// What a burner takes in a day, in `to`, or why it can't be counted.
pub fn per_day(r: Option<&Row>, s: &Stove, to: &str) -> Result<f64, String> {
    if s.purpose == "cook" {
        // Minutes a day × its rate (author, 2026-12-10, option a); before minutes are entered, the worked-out meals.
        if let Some(m) = s.minutes_per_day {
            return cook_per_hour(r, s, to).map(|h| h * m / 60.0).ok_or_else(|| "No named source gives this stove's rate: pick it from the list of common burners.".into());
        }
        return per_meal(r, s, to).map(|m| m * COOKED_MEALS_PER_DAY).ok_or_else(|| "No named source gives this stove's fuel use (or no one is in the household yet): measure the fuel one meal takes and enter it.".into());
    }
    let h = per_hour(r, s, to).ok_or_else(|| "Enter its Btu an hour (on its label) or its fuel an hour.".to_string())?;
    let hours = s.hours_per_day.ok_or_else(|| "Enter the hours a day you would run it.".to_string())?;
    Ok(h * hours)
}

/// The table row whose figures describe a product's fuel: the row chosen on the product, or else the
/// first row of its fuel type that has a heat figure, or else the first row of its fuel type.
pub fn fuel_row<'a>(t: &'a Table, attrs: &serde_json::Value, fuel_type: &str) -> Option<&'a Row> {
    let chosen = attrs.get("stove_row").and_then(|v| v.as_str()).and_then(|id| t.row(id)).filter(|r| r.fuel_type.as_deref() == Some(fuel_type));
    chosen
        .or_else(|| t.rows.iter().find(|r| r.fuel_type.as_deref() == Some(fuel_type) && !r.heat.is_empty()))
        .or_else(|| t.rows.iter().find(|r| r.fuel_type.as_deref() == Some(fuel_type)))
}

/// How long one container lasts on one of the household's burners.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lasts {
    pub burner: String,
    pub purpose: String,
    pub amount: f64,
    /// "meals" or "hours".
    pub what: String,
}

/// A fuel product: what one container holds, and what it gives on each burner.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Container {
    pub product_id: String,
    pub name: String,
    pub fuel_type: Option<String>,
    pub containers: f64,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub btu_each: Option<f64>,
    pub heat: Option<Heat>,
    pub lasts: Vec<Lasts>,
    /// Meals per container for Readiness: the household's own count, or the hungriest stove's.
    pub meals_each: Option<f64>,
    /// "Your own count", the stove used, or what to enter.
    pub how: String,
}

/// One burner's draw on a fuel.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Draw {
    pub burner: String,
    pub purpose: String,
    pub per_day: Option<f64>,
    /// Why it is not counted (per_day is None), or None.
    pub why: Option<String>,
    /// A stove that is not the hungriest for its fuel (one stove cooks at a time) is shown, not added.
    pub counted: bool,
}

/// One fuel: what is on hand, what burns it each day, and how long it lasts with everything running.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FuelLine {
    pub fuel_type: String,
    pub unit: String,
    pub stock: f64,
    pub btu: Option<f64>,
    pub heat: Option<Heat>,
    pub draws: Vec<Draw>,
    pub cook_per_day: f64,
    pub heat_per_day: f64,
    pub light_per_day: f64,
    /// Days with every counted burner running; None when nothing burns it.
    pub days: Option<f64>,
    /// Days if it only cooked, only heated, or only lit: what each use alone would allow.
    pub days_cooking_only: Option<f64>,
    pub days_heating_only: Option<f64>,
    pub days_lighting_only: Option<f64>,
    /// Products of this fuel with no size entered (not in the stock).
    pub no_size: Vec<String>,
    /// The answer in one sentence (author, 2026-12-08: "If you have this much capacity, it will last this
    /// long if you intend to use it this many hours over this many days"); set by answer_all.
    pub answer: Option<String>,
    /// Days to spare (negative: short) against the days the household plans for.
    pub spare_days: Option<f64>,
    /// Fuel kept back for leaving (in unit), already taken out of stock, and a line for each vehicle
    /// (author, 2026-12-08: gasoline "can also be used for driving").
    pub reserve: f64,
    pub kept: Vec<String>,
    /// Other things that burn it and are not in the days: a generator, small engines, vehicles.
    pub also: Vec<String>,
}

impl FuelLine {
    /// Days again from stock and the day's draws (after fuel is held back).
    pub fn recount(&mut self) {
        let days = |per: f64| (per > 0.0).then(|| self.stock / per);
        self.days = days(self.cook_per_day + self.heat_per_day + self.light_per_day);
        self.days_cooking_only = days(self.cook_per_day);
        self.days_heating_only = days(self.heat_per_day);
        self.days_lighting_only = days(self.light_per_day);
    }
    /// The share of this fuel that goes to cooking (1 when nothing else burns it).
    pub fn cooking_share(&self) -> f64 {
        let all = self.cook_per_day + self.heat_per_day + self.light_per_day;
        if all > 0.0 && self.cook_per_day > 0.0 {
            self.cook_per_day / all
        } else {
            1.0
        }
    }
}

/// A fuel product on hand: id, name, attributes, containers.
pub type Stock = (String, String, serde_json::Value, f64);

/// Every fuel container explained, and every fuel's days.
pub fn summarize(t: &Table, burners: &[Stove], stock: &[Stock]) -> (Vec<Container>, Vec<FuelLine>) {
    let mut containers = vec![];
    for (id, name, attrs, n) in stock {
        let fuel_type = attrs.get("fuel_type").and_then(|v| v.as_str()).map(String::from);
        let amount = num(attrs, "fuel_amount").filter(|a| *a > 0.0);
        let unit = attrs.get("fuel_amount_unit").and_then(|v| v.as_str()).map(String::from);
        let r = fuel_type.as_deref().and_then(|f| fuel_row(t, attrs, f));
        let (mut btu_each, mut heat, mut lasts) = (None, None, vec![]);
        if let (Some(r), Some(a), Some(u)) = (r, amount, unit.as_deref()) {
            btu_each = btu(r, a, u);
            heat = btu_each.and(heat_for(r, u).cloned());
            for s in burners.iter().filter(|s| s.fuel_type == fuel_type) {
                let rr = t.row(&s.row_id).or(Some(r));
                let each = if s.purpose == "cook" { per_meal(rr, s, u) } else { per_hour(rr, s, u) };
                if let Some(e) = each.filter(|e| *e > 0.0) {
                    lasts.push(Lasts { burner: s.name.clone(), purpose: s.purpose.clone(), amount: a / e, what: if s.purpose == "cook" { "meals" } else { "hours" }.into() });
                }
            }
        }
        let own = num(attrs, "meals_per_canister");
        let hungriest = lasts.iter().filter(|l| l.purpose == "cook").min_by(|a, b| a.amount.total_cmp(&b.amount));
        let (meals_each, how) = match (own, hungriest, &fuel_type, amount.zip(unit.as_ref())) {
            (Some(m), ..) => (Some(m), "Your own count (meals per canister)".to_string()),
            (None, Some(h), ..) => (Some(h.amount), format!("From {}", h.burner)),
            (None, None, None, _) => (None, "Enter its fuel type on the product page.".into()),
            (None, None, _, None) => (None, "Enter the fuel in each container on the product page.".into()),
            (None, None, Some(f), Some(_)) => (None, format!("Add a stove that burns {} below, with the fuel one meal takes.", f.to_lowercase())),
        };
        containers.push(Container { product_id: id.clone(), name: name.clone(), fuel_type, containers: *n, amount, unit, btu_each, heat, lasts, meals_each, how });
    }

    // One line per fuel that is on hand or burned.
    let mut kinds: Vec<String> = vec![];
    for f in containers.iter().filter_map(|c| c.fuel_type.clone()).chain(burners.iter().filter_map(|s| s.fuel_type.clone())) {
        if !kinds.contains(&f) {
            kinds.push(f);
        }
    }
    let mut lines = vec![];
    for f in kinds {
        let mine: Vec<&Container> = containers.iter().filter(|c| c.fuel_type.as_deref() == Some(f.as_str())).collect();
        let row = |attrs: Option<&serde_json::Value>| fuel_row(t, attrs.unwrap_or(&serde_json::Value::Null), &f);
        let first_attrs = stock.iter().find(|s| s.2.get("fuel_type").and_then(|v| v.as_str()) == Some(f.as_str())).map(|s| &s.2);
        let r = row(first_attrs);
        let unit = mine
            .iter()
            .find_map(|c| c.unit.clone().filter(|_| c.amount.is_some()))
            .or_else(|| burners.iter().filter(|s| s.fuel_type.as_deref() == Some(f.as_str())).find_map(|s| s.fuel_unit.clone()))
            .or_else(|| r.and_then(|r| r.heat.first().map(|h| h.per.clone())))
            .or_else(|| r.and_then(|r| match r.unit_family.as_deref() { Some("volume") => Some("gal".to_string()), Some("weight") => Some("lb".to_string()), _ => None }))
            .unwrap_or_else(|| "lb".into());
        let mut stock_amt = 0.0;
        let mut no_size = vec![];
        for c in &mine {
            match c.amount.zip(c.unit.as_deref()).and_then(|(a, u)| amount_in(r, a, u, &unit)) {
                Some(a) => stock_amt += a * c.containers,
                None if c.containers > 0.0 => no_size.push(c.name.clone()),
                None => {}
            }
        }
        // Draws: the hungriest stove (one cooks at a time), every heater, every light.
        let mut draws: Vec<Draw> = burners
            .iter()
            .filter(|s| s.fuel_type.as_deref() == Some(f.as_str()))
            .map(|s| {
                // Stored, not in use: shown, never counted (author, 2026-12-10).
                if s.stored {
                    return Draw { burner: s.name.clone(), purpose: s.purpose.clone(), per_day: None, why: Some("Stored, not in use: not counted.".into()), counted: false };
                }
                let d = per_day(t.row(&s.row_id).or(r), s, &unit);
                Draw { burner: s.name.clone(), purpose: s.purpose.clone(), per_day: d.as_ref().ok().copied(), why: d.err(), counted: true }
            })
            .collect();
        let hungriest = draws.iter().enumerate().filter(|(_, d)| d.purpose == "cook" && d.counted).filter_map(|(i, d)| d.per_day.map(|p| (i, p))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        for (i, d) in draws.iter_mut().enumerate() {
            if d.purpose == "cook" && Some(i) != hungriest {
                d.counted = false;
            }
        }
        let sum = |p: &str| draws.iter().filter(|d| d.counted && d.purpose == p).filter_map(|d| d.per_day).sum::<f64>();
        let (cook, heat, light) = (sum("cook"), sum("heat"), sum("light"));
        let days = |per: f64| (per > 0.0).then(|| stock_amt / per);
        lines.push(FuelLine {
            btu: r.and_then(|r| btu(r, stock_amt, &unit)).filter(|_| stock_amt > 0.0),
            heat: r.and_then(|r| heat_for(r, &unit).cloned()),
            fuel_type: f,
            unit,
            stock: stock_amt,
            days: days(cook + heat + light),
            days_cooking_only: days(cook),
            days_heating_only: days(heat),
            days_lighting_only: days(light),
            cook_per_day: cook,
            heat_per_day: heat,
            light_per_day: light,
            draws,
            no_size,
            answer: None,
            spare_days: None,
            reserve: 0.0,
            kept: vec![],
            also: vec![],
        });
    }
    (containers, lines)
}

/// A number for a sentence: two significant figures under 1 (0.045, not 0), 1 decimal under 10, whole above.
pub fn say(x: f64) -> String {
    if x != 0.0 && x.abs() < 1.0 {
        let places = (2.0 - x.abs().log10().ceil()).clamp(1.0, 6.0) as i32;
        let f = 10f64.powi(places);
        return format!("{}", (x * f).round() / f);
    }
    let r = if x.abs() < 10.0 { (x * 10.0).round() / 10.0 } else { x.round() };
    if r == r.trunc() { super::stoves::thousands(r) } else { format!("{r}") }
}

/// Each fuel's answer in one sentence: what is on hand, what burns it and how much a day, how long it
/// lasts, and against the days the household plans for (Readiness goal), the days to spare or the
/// containers to buy.
pub fn answer_all(lines: &mut [FuelLine], containers: &[Container], burners: &[Stove], plan_days: i64) {
    for l in lines.iter_mut() {
        let mine: Vec<&Container> = containers.iter().filter(|c| c.fuel_type.as_deref() == Some(l.fuel_type.as_str()) && c.containers > 0.0).collect();
        let have = if mine.is_empty() {
            format!("No {} on hand", l.fuel_type.to_lowercase())
        } else {
            let each: Vec<String> = mine.iter().map(|c| format!("{} × {}", say(c.containers), c.name)).collect();
            if l.reserve > 0.0 {
                format!("{} ({} {}: {} kept for leaving, {} for everyday use)", each.join(" and "), say(l.stock + l.reserve), l.unit, say(l.reserve), say(l.stock.max(0.0)))
            } else {
                format!("{} ({} {})", each.join(" and "), say(l.stock), l.unit)
            }
        };
        // One short line per use (author, 2026-12-10: "Keep to one line"; the long list of every heater was too much):
        // the stove cooking and its minutes, then how many heaters (lights) and their hours a day in all.
        let mut uses: Vec<String> = vec![];
        for (p, many) in [("cook", "stoves"), ("heat", "heaters"), ("light", "lights")] {
            let ds: Vec<&Draw> = l.draws.iter().filter(|d| d.counted && d.purpose == p && d.per_day.is_some()).collect();
            if ds.is_empty() {
                continue;
            }
            let amount: f64 = ds.iter().filter_map(|d| d.per_day).sum();
            let mine: Vec<&Stove> = ds.iter().filter_map(|d| burners.iter().find(|b| b.name == d.burner && b.fuel_type.as_deref() == Some(l.fuel_type.as_str()))).collect();
            let time = if p == "cook" {
                match mine.first().and_then(|b| b.minutes_per_day) {
                    Some(m) => format!("{} minutes a day", say(m)),
                    None => format!("{} cooked meals a day; enter its minutes a day to be exact", say(crate::readiness::COOKED_MEALS_PER_DAY)),
                }
            } else {
                let h: f64 = mine.iter().filter_map(|b| b.hours_per_day).sum();
                if ds.len() == 1 { format!("{} hours a day", say(h)) } else { format!("{} hours a day in all", say(h)) }
            };
            let who = match (p, ds.len()) {
                ("cook", _) => format!("cooking on {}", ds[0].burner),
                ("heat", 1) => format!("heating with {}", ds[0].burner),
                (_, 1) => format!("lighting with {}", ds[0].burner),
                _ => format!("{} {many}", ds.len()),
            };
            uses.push(format!("{who}, {time} ({} {} a day)", say(amount), l.unit));
        }
        let stored = l.draws.iter().filter(|d| !d.counted && d.why.as_deref().is_some_and(|w| w.starts_with("Stored"))).count();
        let stored = if stored > 0 { format!(" {stored} stored, not counted.") } else { String::new() };
        let Some(days) = l.days else {
            let why: Vec<String> = l.draws.iter().filter_map(|d| d.why.as_ref().map(|w| format!("{}: {w}", d.burner))).collect();
            l.answer = Some(if l.draws.is_empty() && (l.reserve > 0.0 || !l.also.is_empty()) {
                format!("{have}. No stove, heater or light burns it; its other uses are listed below.")
            } else if l.draws.is_empty() {
                format!("{have}. Nothing you have entered burns it yet: add the stove, heater or light that does.")
            } else {
                format!("{have}. Not counted yet. {}", why.join(" "))
            });
            continue;
        };
        let per_day = l.cook_per_day + l.heat_per_day + l.light_per_day;
        let spare = days - plan_days as f64;
        l.spare_days = Some(spare);
        let verdict = if spare >= 0.0 {
            format!("You plan for {plan_days} days: {} days to spare.", say(spare))
        } else {
            let need = -spare * per_day;
            // The largest container of this fuel the household keeps: how many more of it.
            let big = mine.iter().filter_map(|c| c.amount.zip(c.unit.as_deref()).and_then(|(a, u)| super::stoves::convert(a, u, &l.unit).map(|x| (x, c.name.clone())))).max_by(|a, b| a.0.total_cmp(&b.0));
            let more = big.filter(|b| b.0 > 0.0).map(|(size, name)| format!(" (about {} more × {name})", (need / size).ceil())).unwrap_or_default();
            format!("You plan for {plan_days} days: {} days short; you need {} {} more{more}.", say(-spare), say(need), l.unit)
        };
        // None on hand reads as plain words, not "No ... lasts 0 days" (author's hand-test, 2026-12-14).
        l.answer = Some(if mine.is_empty() {
            format!("{have}, so nothing for {}. {verdict}{stored}", uses.join("; "))
        } else {
            format!("{have} lasts {} days: {}. {verdict}{stored}", say(days), uses.join("; "))
        });
    }
}

/// Days of heating and of lighting across every fuel: each fuel's days with everything running,
/// added over the fuels a heater (or light) burns, as the household moves from one fuel to the next.
/// None when no heater (light) has a day's draw.
pub fn days_for(lines: &[FuelLine], purpose: &str) -> Option<f64> {
    let per = |l: &FuelLine| match purpose {
        "heat" => l.heat_per_day,
        "light" => l.light_per_day,
        _ => l.cook_per_day,
    };
    let v: Vec<f64> = lines.iter().filter(|l| per(l) > 0.0).filter_map(|l| l.days).collect();
    (!v.is_empty()).then(|| v.iter().sum())
}

/// Why heating (or lighting) has no days figure, in words the household can act on
/// (author, 2026-12-07: "Under readiness I do not see it shows up at all"). None when it has one.
pub fn why_unmeasured(burners: &[Stove], lines: &[FuelLine], purpose: &str) -> Option<String> {
    if days_for(lines, purpose).is_some() {
        return None;
    }
    let noun = if purpose == "heat" { "heater" } else { "light" };
    let mine: Vec<&Stove> = burners.iter().filter(|s| s.purpose == purpose).collect();
    if mine.is_empty() {
        return Some(format!("No {noun} that burns fuel entered yet: add one on Fuel & Heating › 2. Burners."));
    }
    let mut why = vec![];
    for b in mine {
        let Some(f) = b.fuel_type.as_deref() else {
            why.push(format!("{}: choose the fuel it burns.", b.name));
            continue;
        };
        let line = lines.iter().find(|l| l.fuel_type == f);
        if let Some(w) = line.and_then(|l| l.draws.iter().find(|d| d.burner == b.name)).and_then(|d| d.why.clone()) {
            why.push(format!("{}: {w}", b.name));
        } else if let Some(l) = line.filter(|l| !l.no_size.is_empty()) {
            why.push(format!("Enter the fuel in each container for {} on its product page.", l.no_size.join(", ")));
        } else if line.map_or(true, |l| l.stock <= 0.0) {
            why.push(format!("No {} on hand for {}: add it on Fuel & Heating › 1. Fuel, with the fuel in each container.", f.to_lowercase(), b.name));
        }
    }
    Some(if why.is_empty() { format!("Not measured yet: Fuel & Heating shows the working for each {noun}.") } else { why.join(" ") })
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_amounts_are_not_said_as_zero() {
        assert_eq!((super::say(0.0448), super::say(0.7), super::say(5.74), super::say(1234.4)), ("0.045".into(), "0.7".into(), "5.7".into(), "1,234".into()));
    }

    use super::*;
    use crate::inventory::stoves::{self, Table};

    fn table() -> Table {
        Table { rows: stoves::rows().to_vec(), sources: Default::default() }
    }
    fn burner(name: &str, purpose: &str, row: &str, fuel: &str) -> Stove {
        Stove { id: name.into(), name: name.into(), row_id: row.into(), row_name: row.into(), fuel_type: Some(fuel.into()), purpose: purpose.into(), ..Default::default() }
    }
    fn can(name: &str, fuel: &str, amount: f64, unit: &str, n: f64) -> Stock {
        (name.into(), name.into(), serde_json::json!({ "fuel_type": fuel, "fuel_amount": amount, "fuel_amount_unit": unit }), n)
    }

    /// The maker's figures check out against the sourced energy: 0.099 gal of propane an hour is
    /// 9,054 Btu (the heater is 9,000), and a 16.4-oz cylinder holds about 22,100 Btu.
    #[test]
    fn energy_and_units_are_worked_out() {
        let p = stoves::row("propane").unwrap();
        assert!((btu(p, 0.099, "gal").unwrap() - 9053.7).abs() < 1.0);
        assert!((btu(p, 16.4, "oz").unwrap() - 22137.0).abs() < 5.0);
        // A gallon of propane in pounds, through the two heat figures: about 4.23 lb.
        assert!((amount_in(Some(p), 1.0, "gal", "lb").unwrap() - 4.2345).abs() < 0.01);
        // Kerosene has a volume figure only: no pounds.
        assert!(amount_in(stoves::row("kerosene"), 1.0, "gal", "lb").is_none());
    }

    /// Author's example: look at the container and its kind, and have the rest explained.
    #[test]
    fn a_cylinder_is_explained_on_every_burner() {
        let t = table();
        let mut stove = burner("Camp stove", "cook", "propane", "Propane");
        stove.fuel_per_meal = Some(1.64);
        stove.fuel_unit = Some("oz".into());
        let mut heater = burner("Buddy heater, low", "heat", "propane", "Propane");
        heater.btu_per_hour = Some(4000.0);
        heater.hours_per_day = Some(4.0);
        let (c, lines) = summarize(&t, &[stove, heater], &[can("1-lb cylinder", "Propane", 16.4, "oz", 6.0)]);
        let c = &c[0];
        assert!((c.btu_each.unwrap() - 22137.0).abs() < 5.0);
        let meals = c.lasts.iter().find(|l| l.purpose == "cook").unwrap().amount;
        let hours = c.lasts.iter().find(|l| l.purpose == "heat").unwrap().amount;
        assert!((meals - 10.0).abs() < 0.01, "{meals}");
        assert!((hours - 5.53).abs() < 0.01, "{hours}"); // the maker says 6 hours on low
        // Six cylinders: 98.4 oz. A day: 3.28 oz cooking + 4 h × 4,000 Btu (11.85 oz) heating.
        let l = &lines[0];
        assert_eq!(l.unit, "oz");
        assert!((l.stock - 98.4).abs() < 1e-9);
        assert!((l.days.unwrap() - 98.4 / (3.28 + 11.853)).abs() < 0.01);
        assert!((l.days_cooking_only.unwrap() - 30.0).abs() < 0.01);
        assert!(l.cooking_share() < 0.25);
        assert!(days_for(&lines, "heat").is_some() && days_for(&lines, "light").is_none());
    }

    #[test]
    fn a_heater_without_its_hours_is_named_not_counted() {
        let t = table();
        let mut heater = burner("Kerosene heater", "heat", "kerosene", "Kerosene");
        heater.btu_per_hour = Some(23500.0);
        let (_, lines) = summarize(&t, &[heater], &[can("5-gal can", "Kerosene", 5.0, "gal", 1.0)]);
        assert_eq!(lines[0].draws[0].why.as_deref(), Some("Enter the hours a day you would run it."));
        assert!(lines[0].days.is_none());
        // With 8 hours a day: 23,500 Btu an hour is 0.178 gal an hour (a heater's manual says 0.178).
        let mut heater = burner("Kerosene heater", "heat", "kerosene", "Kerosene");
        heater.btu_per_hour = Some(23500.0);
        heater.hours_per_day = Some(8.0);
        let (_, lines) = summarize(&t, &[heater], &[can("5-gal can", "Kerosene", 5.0, "gal", 1.0)]);
        assert!((lines[0].heat_per_day / 8.0 - 0.1785).abs() < 0.001);
        assert!((lines[0].days.unwrap() - 3.5).abs() < 0.01);
    }

    /// Readiness says what is still needed instead of hiding heating and lighting (author, 2026-12-07).
    #[test]
    fn says_what_is_missing() {
        let t = table();
        assert!(why_unmeasured(&[], &[], "heat").unwrap().contains("No heater"));
        let heater = burner("Kerosene heater", "heat", "kerosene", "Kerosene");
        let (_, lines) = summarize(&t, std::slice::from_ref(&heater), &[]);
        assert!(why_unmeasured(std::slice::from_ref(&heater), &lines, "heat").unwrap().contains("Btu an hour"));
        let mut h = heater.clone();
        h.hours_per_day = Some(8.0);
        h.fuel_per_hour = Some(0.1);
        h.fuel_unit = Some("gal".into());
        let (_, lines) = summarize(&t, std::slice::from_ref(&h), &[]);
        assert!(why_unmeasured(std::slice::from_ref(&h), &lines, "heat").map_or(true, |w| w.contains("No kerosene on hand")), "{:?}", why_unmeasured(std::slice::from_ref(&h), &lines, "heat"));
        let (_, lines) = summarize(&t, std::slice::from_ref(&h), &[can("Kerosene can", "Kerosene", 5.0, "gal", 1.0)]);
        assert_eq!(why_unmeasured(std::slice::from_ref(&h), &lines, "heat"), None);
        assert!(why_unmeasured(std::slice::from_ref(&h), &lines, "light").unwrap().contains("No light"));
    }

    /// Author, 2026-12-10: a stored heater draws nothing ("estimate based on the number of active units"), and
    /// a stove's day is minutes a day × its rate (option a).
    #[test]
    fn stored_burners_are_not_counted_and_cooking_is_minutes_times_rate() {
        let t = table();
        let mut stove = burner("Camp stove", "cook", "propane", "Propane");
        stove.fuel_per_hour = Some(8.0);
        stove.fuel_unit = Some("oz".into());
        stove.minutes_per_day = Some(45.0);
        let mut heater = burner("Buddy heater", "heat", "propane", "Propane");
        heater.btu_per_hour = Some(4000.0);
        heater.hours_per_day = Some(4.0);
        let mut spare = heater.clone();
        spare.name = "Spare heater".into();
        spare.stored = true;
        let (_, lines) = summarize(&t, &[stove, heater.clone(), spare], &[can("Cylinder", "Propane", 16.4, "oz", 6.0)]);
        let l = &lines[0];
        assert!((l.cook_per_day - 6.0).abs() < 1e-9, "45 minutes at 8 oz an hour: {}", l.cook_per_day);
        let one_heater = l.heat_per_day;
        let (_, alone) = summarize(&t, &[heater], &[can("Cylinder", "Propane", 16.4, "oz", 6.0)]);
        assert!((one_heater - alone[0].heat_per_day).abs() < 1e-9, "the stored heater adds nothing");
        let d = l.draws.iter().find(|d| d.burner == "Spare heater").unwrap();
        assert!(!d.counted && d.per_day.is_none() && d.why.as_deref().unwrap().starts_with("Stored"));
    }
}
