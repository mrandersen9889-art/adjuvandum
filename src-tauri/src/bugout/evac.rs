//! The Evacuation (bug out) test (bug-out part B; docs/bugout-design.md): only what goes, plus the vehicle if the
//! household drives. It answers, for 1, 3, 7 and 30 days
//! ("from inconveniencing to life altering", user decision 2026-11-20):
//!   water days  = water that goes ÷ (1 gallon × each person, each day)   [Ready.gov]
//!   food days   = calories that go ÷ the household's daily need          [NASEM 2023]
//!   medicine    = critical medicines that go, at their use rate
//!   carrying    = anyone over their limit (on foot; the kits)
//!   gaps        = functions no kit covers
//!   range       = the vehicle's miles (by vehicle)
//! Kept for the shelter-in-place kit, which stays home.
//!
//! Two answers (audit D1; author, 2026-12-14: "where they stand if they needed to leave right now or if they had time
//! to decide and prepare"):
//!   Leave right now    ─► the kits alone
//!   Time to get ready  ─► the kits + every other place ticked "bugging out" on Locations
//! and, for Readiness, a statement in the shape of a balance sheet:
//!   Total on hand − packed in kits − in other bug-out places = what stays home if the household leaves.
use super::{check, kits};
use crate::inventory::InvError;
use crate::readiness::{self, num, WATER_GAL_PER_PERSON_DAY};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const LENGTHS: &[(i64, &str)] = &[(1, "1 day"), (3, "3 days"), (7, "7 days"), (30, "30 days")];

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub key: String,
    pub name: String,
    /// Days it lasts; None when there's nothing to measure.
    pub days: Option<f64>,
    pub detail: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LengthResult {
    pub days: i64,
    pub label: String,
    /// What runs out within this length, in order.
    pub fails: Vec<String>,
    pub ok: bool,
}

/// The second answer: the kits plus every other place ticked "bugging out" (audit D1).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    /// The other bug-out places with something in them, by name.
    pub places: Vec<String>,
    pub lines: Vec<Line>,
    pub lengths: Vec<LengthResult>,
    pub headline: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Evacuation {
    /// "foot" or "vehicle".
    pub mode: String,
    pub people: usize,
    /// Leave right now: the kits alone.
    pub kits: Vec<String>,
    pub lines: Vec<Line>,
    pub lengths: Vec<LengthResult>,
    pub headline: String,
    /// Time to get ready: the kits and the other bug-out places.
    pub ready: Ready,
    pub overloaded: Vec<String>,
    pub gaps: Vec<String>,
    pub vehicle: Option<String>,
    pub range_miles: Option<f64>,
    pub notes: Vec<String>,
}

/// One product's stock in a set that goes: (product id, name, quantity).
type Stock = (String, String, f64);

/// What a set of stock gives: gallons of water, calories, and each critical medicine as (name, units, units a day).
#[derive(Default)]
struct Measure {
    water_gal: f64,
    kcal: f64,
    meds: Vec<(String, f64, f64)>,
}

impl Measure {
    fn add(&mut self, o: Measure) {
        self.water_gal += o.water_gal;
        self.kcal += o.kcal;
        for (n, u, r) in o.meds {
            match self.meds.iter_mut().find(|m| m.0 == n) {
                Some(m) => m.1 += u,
                None => self.meds.push((n, u, r)),
            }
        }
    }
}

fn measure(conn: &Connection, items: &[Stock]) -> Result<Measure, InvError> {
    let mut m = Measure::default();
    for (product_id, name, quantity) in items {
        let (attrs, critical, rate, code, sub): (String, bool, Option<f64>, i64, Option<String>) = conn.query_row(
            "SELECT p.attributes, p.critical = 1, p.burn_rate_estimate, c.code, s.name FROM product p JOIN category c ON c.id = p.category_id
             LEFT JOIN subcategory s ON s.id = p.subcategory_id WHERE p.id = ?1",
            [product_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        if code == 1 && sub.as_deref() == Some("Water") {
            // The same per-container figure Inventory › Water uses.
            let per = crate::inventory::water::product_gallons_each(conn, product_id)?;
            m.water_gal += per.unwrap_or(0.0) * quantity;
        } else if code == 1 {
            let per_serving = crate::usda::nutrition(&a).per_serving.into_iter().find(|v| v.key == "calories").and_then(|v| v.amount);
            if let (Some(c), Some(n)) = (per_serving, num(&a, "servings_per_container")) {
                m.kcal += c * n * quantity;
            }
        }
        if critical {
            if let Some(r) = rate.filter(|r| *r > 0.0) {
                // Use per week is in inner units (pills) when the item has them.
                let upp = num(&a, "units_per_package").filter(|u| *u > 0.0).unwrap_or(1.0);
                m.add(Measure { meds: vec![(name.clone(), quantity * upp, r / 7.0)], ..Default::default() });
            }
        }
    }
    Ok(m)
}

fn lines(m: &Measure, people: usize, need_kcal: f64, going: &str) -> Vec<Line> {
    let mut out = vec![
        Line {
            key: "water".into(),
            name: "Water".into(),
            days: (people > 0).then(|| m.water_gal / (people as f64 * WATER_GAL_PER_PERSON_DAY)),
            detail: format!("{:.1} gal {going} for {people} {}", m.water_gal, if people == 1 { "person" } else { "people" }),
        },
        Line { key: "food".into(), name: "Food".into(), days: (need_kcal > 0.0).then(|| m.kcal / need_kcal), detail: format!("{:.0} kcal {going} against {:.0} a day", m.kcal, need_kcal) },
    ];
    for (name, units, per_day) in &m.meds {
        out.push(Line { key: format!("med:{name}"), name: name.clone(), days: Some(units / per_day), detail: "critical; at its use rate".into() });
    }
    out
}

fn lengths(lines: &[Line]) -> Vec<LengthResult> {
    LENGTHS
        .iter()
        .map(|(d, label)| {
            let mut f: Vec<(f64, String)> = lines.iter().filter_map(|l| l.days.filter(|x| *x < *d as f64).map(|x| (x, format!("{} runs out on day {}", l.name, (x.floor() as i64) + 1)))).collect();
            f.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let fails: Vec<String> = f.into_iter().map(|x| x.1).collect();
            LengthResult { days: *d, label: label.to_string(), ok: fails.is_empty(), fails }
        })
        .collect()
}

fn headline(lines: &[Line], what: &str) -> String {
    let first = lines.iter().filter_map(|l| l.days.map(|d| (d, l.name.clone()))).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    match first {
        Some((d, n)) if d < 30.0 => format!("{what} last {} day{}: {n} runs out first.", d.floor() as i64, if d.floor() as i64 == 1 { "" } else { "s" }),
        Some(_) => format!("{what} outlast 30 days for everything measured."),
        None => format!("Nothing in {} can be measured yet.", what.to_lowercase()),
    }
}

/// The kits that go: never the shelter-in-place kit; the vehicle's only when driving.
fn kits_going(conn: &Connection, by_vehicle: bool) -> Result<Vec<super::Kit>, InvError> {
    Ok(kits(conn)?.into_iter().filter(|k| k.kind != "shelter_in_place" && (by_vehicle || k.kind != "vehicle")).collect())
}

/// Stock in the other places ticked "bugging out" on Locations (not a kit; a vehicle only when driving):
/// one row per product, and the places' names.
fn bugout_places(conn: &Connection, by_vehicle: bool) -> Result<(Vec<Stock>, Vec<String>), InvError> {
    let rows: Vec<(String, String, f64, String)> = conn
        .prepare(
            "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, l.on_hand, loc.name
             FROM lot_on_hand l JOIN product p ON p.id = l.product_id JOIN location loc ON loc.id = l.location_id
             WHERE loc.for_bugout = 1 AND loc.deleted = 0 AND p.deleted = 0 AND l.on_hand > 1e-9
               AND loc.id NOT IN (SELECT location_id FROM kit WHERE deleted = 0)
               AND (?1 OR loc.kind != 'vehicle')
             ORDER BY loc.name",
        )?
        .query_map([by_vehicle], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut stock: Vec<Stock> = vec![];
    let mut places: Vec<String> = vec![];
    for (id, name, q, place) in rows {
        match stock.iter_mut().find(|s| s.0 == id) {
            Some(s) => s.2 += q,
            None => stock.push((id, name, q)),
        }
        if !places.contains(&place) {
            places.push(place);
        }
    }
    Ok((stock, places))
}

fn kit_stock(taken: &[super::Kit]) -> Vec<Stock> {
    taken.iter().flat_map(|k| k.items.iter().map(|i| (i.product_id.clone(), i.name.clone(), i.quantity))).collect()
}

pub fn run(conn: &Connection, mode: &str, today: &str) -> Result<Evacuation, InvError> {
    let by_vehicle = mode == "vehicle";
    let taken = kits_going(conn, by_vehicle)?;
    let (members, incomplete) = readiness::load_members(conn, today)?;
    let people = members.len() + incomplete.len();
    let need_kcal: f64 = members.iter().filter_map(|m| m.needs.get("calories")).sum();
    let mut notes = vec![];
    if !incomplete.is_empty() {
        notes.push(format!("Counted for water but not food (profile incomplete): {}.", incomplete.join(", ")));
    }

    // Leave right now: the kits alone.
    let in_kits = measure(conn, &kit_stock(&taken))?;
    let now_lines = lines(&in_kits, people, need_kcal, "in the kits");
    if in_kits.water_gal == 0.0 {
        notes.push("No water counted in the kits: give water items their gallons (filled) or volume.".into());
    }
    // Time to get ready: the kits and the other bug-out places.
    let (place_stock, places) = bugout_places(conn, by_vehicle)?;
    let mut both = measure(conn, &kit_stock(&taken))?;
    both.add(measure(conn, &place_stock)?);
    let ready_lines = lines(&both, people, need_kcal, "in the kits and bug-out places");
    let ready = Ready {
        headline: if places.is_empty() {
            "No other place is ticked for bugging out, so it is the same as leaving right now. Tick places on Locations.".into()
        } else {
            headline(&ready_lines, "The kits and bug-out places")
        },
        lengths: lengths(&ready_lines),
        lines: ready_lines,
        places,
    };

    let functions: Vec<(String, String)> = taken.iter().flat_map(|k| k.items.iter().map(|i| (i.name.clone(), i.function.clone()))).collect();
    let cap = super::capacity(conn, today)?;
    let overloaded = if by_vehicle { vec![] } else { cap.carriers.iter().filter(|c| c.over).map(|c| c.name.clone()).collect() };
    let needed: Vec<&str> = check::needs("go_bag").to_vec();
    let gaps = needed.iter().filter(|n| !functions.iter().any(|(_, f)| f == *n)).map(|n| check::function_label(n).to_string()).collect();
    let (vehicle, range_miles) = if by_vehicle {
        let v = super::vehicles::vehicles(conn)?;
        match v.into_iter().find(|x| x.best) {
            Some(b) => {
                if let Some(m) = b.could_add_miles {
                    notes.push(format!("{:.0} gal of {} stored at home could add about {:.0} miles if loaded with the {} or its kit.", b.elsewhere_gal, b.fuel_type.to_lowercase(), m, b.name));
                }
                (Some(b.name), b.range_miles)
            }
            None => {
                notes.push("No vehicle with its mpg and tank set: add one on Kits.".into());
                (None, None)
            }
        }
    } else {
        (None, None)
    };
    Ok(Evacuation {
        mode: if by_vehicle { "vehicle" } else { "foot" }.into(),
        people,
        kits: taken.iter().map(|k| k.name.clone()).collect(),
        headline: headline(&now_lines, "The kits"),
        lengths: lengths(&now_lines),
        lines: now_lines,
        ready,
        overloaded,
        gaps,
        vehicle,
        range_miles,
        notes,
    })
}

// ------------------------------------------------------------ runs kept (audit D2)

/// The first thing to run out, in days (None: nothing measured).
fn first_out(lines: &[Line]) -> Option<f64> {
    lines.iter().filter_map(|l| l.days).min_by(|a, b| a.total_cmp(b))
}

/// Run the test and keep it (author, 2026-12-14: D2 "Fix"), as every Hunker-Down Test run is kept.
pub fn run_and_save(conn: &Connection, mode: &str, today: &str) -> Result<(String, Evacuation), InvError> {
    let e = run(conn, mode, today)?;
    let id = crate::db::new_id();
    let now = crate::db::now_iso();
    conn.execute(
        "INSERT INTO bugout_run (id, mode, run_on, now_days, ready_days, result, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, e.mode, today, first_out(&e.lines), first_out(&e.ready.lines), serde_json::to_string(&e).unwrap(), now],
    )?;
    crate::db::log_change(conn, "bugout_run", Some(&id), "run", &format!("Bug-Out Test ({}): {}", if e.mode == "foot" { "on foot" } else { "by vehicle" }, e.headline))?;
    Ok((id, e))
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedEvac {
    pub id: String,
    pub mode: String,
    pub run_on: String,
    pub run_at: String,
    pub now_days: Option<f64>,
    pub ready_days: Option<f64>,
    pub headline: String,
    /// What runs out first and on which day ("Food, day 1"; author, 2026-12-15), leaving right now and with time.
    pub now_first: Option<String>,
    pub ready_first: Option<String>,
    pub ready_headline: String,
}

/// "Food, day 1": the first thing to run out and the day it does; "Nothing within 30 days" when all lasts the month.
fn first_label(lines: &[Line]) -> Option<String> {
    let (d, name) = lines.iter().filter_map(|l| l.days.map(|d| (d, &l.name))).min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(if d >= 30.0 { "Nothing within 30 days".into() } else { format!("{name}, day {}", d.floor() as i64 + 1) })
}

/// Every kept run, newest first.
pub fn runs(conn: &Connection) -> Result<Vec<SavedEvac>, InvError> {
    let rows: Vec<(String, String, String, String, Option<f64>, Option<f64>, String)> = conn
        .prepare("SELECT id, mode, run_on, created_at, now_days, ready_days, result FROM bugout_run WHERE deleted = 0 ORDER BY run_on DESC, created_at DESC")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, mode, run_on, run_at, now_days, ready_days, result)| {
            let e: Option<Evacuation> = serde_json::from_str(&result).ok();
            SavedEvac {
                now_first: e.as_ref().and_then(|e| first_label(&e.lines)),
                ready_first: e.as_ref().and_then(|e| first_label(&e.ready.lines)),
                headline: e.as_ref().map(|e| e.headline.clone()).unwrap_or_default(),
                ready_headline: e.map(|e| e.ready.headline).unwrap_or_default(),
                id,
                mode,
                run_on,
                run_at,
                now_days,
                ready_days,
            }
        })
        .collect())
}

/// One kept run, as it was.
pub fn get_run(conn: &Connection, id: &str) -> Result<Evacuation, InvError> {
    let json: String = conn
        .query_row("SELECT result FROM bugout_run WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| InvError::Invalid("That run is no longer kept.".into()))?;
    serde_json::from_str(&json).map_err(|e| InvError::Invalid(format!("The kept run can't be read: {e}")))
}

/// Remove a kept run.
pub fn delete_run(conn: &Connection, id: &str) -> Result<(), InvError> {
    let n = conn.execute("UPDATE bugout_run SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![id, crate::db::now_iso()])?;
    if n == 0 {
        return Err(InvError::Invalid("That run is no longer kept.".into()));
    }
    crate::db::log_change(conn, "bugout_run", Some(id), "deleted", "Bug-Out Test run removed")?;
    Ok(())
}

// ------------------------------------------------------------ Readiness: if you leave (audit D1)

/// One need on the statement, in days of the household's need.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatementRow {
    pub need: String,
    /// Total on hand, everywhere, counted the same way as the kits and places.
    pub total: Option<f64>,
    /// Less: packed in the kits that go.
    pub kits: Option<f64>,
    /// Less: in the other places ticked "bugging out".
    pub places: Option<f64>,
    /// Equals: what stays home if the household leaves (never below zero).
    pub stays: Option<f64>,
}

/// If you leave (author, 2026-12-14: "treat it almost like with the same flow as building an Income Statement or
/// Balance Sheet"): Readiness keeps counting kit stock; this says what of it leaves with the household.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    pub rows: Vec<StatementRow>,
    pub kits: Vec<String>,
    pub places: Vec<String>,
}

/// Every product on hand, wherever it is kept: (product id, name, quantity).
fn all_stock(conn: &Connection) -> Result<Vec<Stock>, InvError> {
    Ok(conn
        .prepare(
            "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, SUM(l.on_hand) FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             WHERE p.deleted = 0 AND l.on_hand > 1e-9 GROUP BY p.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?)
}

/// Every line is counted the same way, so the lines add up (author's hand-test, 2026-12-15: kits and places came out
/// larger than the total when the total was Readiness's stricter figure): water in gallons a person a day, food in
/// calories against the household's daily need.
pub fn statement(conn: &Connection, today: &str) -> Result<Statement, InvError> {
    // Every kit that leaves, the vehicle's included: the most that could go.
    let taken = kits_going(conn, true)?;
    let (place_stock, places) = bugout_places(conn, true)?;
    let (members, incomplete) = readiness::load_members(conn, today)?;
    let people = members.len() + incomplete.len();
    let need_kcal: f64 = members.iter().filter_map(|m| m.needs.get("calories")).sum();
    let t = lines(&measure(conn, &all_stock(conn)?)?, people, need_kcal, "");
    let k = lines(&measure(conn, &kit_stock(&taken))?, people, need_kcal, "");
    let p = lines(&measure(conn, &place_stock)?, people, need_kcal, "");
    let day = |ls: &[Line], key: &str| ls.iter().find(|l| l.key == key).and_then(|l| l.days);
    let row = |need: &str, key: &str| {
        let (total, a, b) = (day(&t, key), day(&k, key), day(&p, key));
        StatementRow { need: need.into(), total, kits: a, places: b, stays: total.map(|t| (t - a.unwrap_or(0.0) - b.unwrap_or(0.0)).max(0.0)) }
    };
    Ok(Statement { rows: vec![row("Water", "water"), row("Food (calories)", "food")], kits: taken.iter().map(|k| k.name.clone()).collect(), places })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bugout::{pack::{pack_kit, PackLine}, save_kit, KitInput};
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};
    use crate::inventory::{create_entry, LotInput, ProductInput};
    use serde_json::json;

    #[test]
    fn only_the_kits_go_and_each_length_names_what_runs_out() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let today = "2026-11-20";
        let adult = |n: &str, lb: f64| PersonInput {
            name: n.into(), birth_date: Some("1990-03-01".into()), sex: Some("male".into()), height_feet: Some(5.0), height_inches: Some(10.0),
            weight_lb: Some(lb), activity_level: Some("low_active".into()), ..Default::default()
        };
        let jacob = household::save(&c, None, &adult("Jacob", 170.0), today).unwrap();
        household::save(&c, None, &adult("Kaia", 140.0), today).unwrap();
        let lot = |q: f64| LotInput { quantity: q, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
        let cat1 = "ca000000-0000-4000-8000-000000000001".to_string();
        // 4 one-gallon jugs, and 20 bars of 400 kcal.
        let water = create_entry(&c, &ProductInput { name: "Water jug".into(), category_id: cat1.clone(), subcategory_id: Some(crate::templates::subcategory_id(1, "Water")), attributes: Some(json!({ "capacity_gal": 1, "filled_gal": 1 })), ..Default::default() }, Some(&lot(10.0)), &[]).unwrap();
        let bars = create_entry(&c, &ProductInput { name: "Ration bar".into(), category_id: cat1, subcategory_id: Some(crate::templates::subcategory_id(1, "Ready-to-eat meals")), attributes: Some(json!({ "servings_per_container": 1, "calories": 400 })), ..Default::default() }, Some(&lot(30.0)), &[]).unwrap();
        let bag = save_kit(&c, None, &KitInput { kind: "go_bag".into(), owner_id: Some(jacob.clone()), carrier_id: Some(jacob), ..Default::default() }).unwrap();
        pack_kit(&c, &bag, &[PackLine { product_id: water, quantity: 4.0 }, PackLine { product_id: bars, quantity: 20.0 }]).unwrap();

        let e = run(&c, "foot", today).unwrap();
        assert_eq!(e.people, 2);
        let w = e.lines.iter().find(|l| l.key == "water").unwrap();
        assert!((w.days.unwrap() - 2.0).abs() < 1e-9, "4 gal ÷ (2 people × 1 gal)");
        let f = e.lines.iter().find(|l| l.key == "food").unwrap().days.unwrap();
        assert!(f > 1.0 && f < 2.0, "8,000 kcal for two adults: {f}");
        // 1 day: fine. 3 days: food and water both fail, food first.
        assert!(e.lengths[0].ok);
        assert_eq!(e.lengths[1].fails.len(), 2);
        assert!(e.lengths[1].fails[0].starts_with("Food runs out on day 2"));
        assert!(e.headline.contains("Food runs out first"));
        assert!(e.gaps.contains(&"Light and power".to_string()));
        assert!(e.overloaded.is_empty());
        // By vehicle, with no vehicle set: a note says so.
        let v = run(&c, "vehicle", today).unwrap();
        assert!(v.notes.iter().any(|n| n.contains("No vehicle")));
        // No other bug-out place yet: the second answer says it is the same as leaving now.
        assert!(e.ready.places.is_empty());
        assert!(e.ready.headline.contains("same as leaving right now"));

        // Time to get ready (audit D1): 2 more jugs on a garage shelf ticked for bugging out go too; the 4 left in
        // the pantry (hunkering down only) do not.
        let shelf = crate::inventory::create_location(&c, None, "Garage shelf", "room").unwrap();
        crate::inventory::set_location_use(&c, &shelf, true, true).unwrap();
        let pantry = crate::inventory::create_location(&c, None, "Pantry", "room").unwrap();
        let jugs = |name: &str, q: f64, at: &str| {
            let input = ProductInput { name: name.into(), category_id: "ca000000-0000-4000-8000-000000000001".into(), subcategory_id: Some(crate::templates::subcategory_id(1, "Water")), attributes: Some(json!({ "capacity_gal": 1, "filled_gal": 1 })), ..Default::default() };
            create_entry(&c, &input, Some(&lot(q)), &[crate::inventory::Split { location_id: Some(at.into()), quantity: q }]).unwrap();
        };
        jugs("Shelf jug", 2.0, &shelf);
        jugs("Pantry jug", 4.0, &pantry);
        let e = run(&c, "foot", today).unwrap();
        assert_eq!(e.ready.places, vec!["Garage shelf".to_string()]);
        let w2 = e.ready.lines.iter().find(|l| l.key == "water").unwrap().days.unwrap();
        assert!((w2 - 3.0).abs() < 1e-9, "6 gal ÷ 2 people: {w2}");
        assert!((e.lines.iter().find(|l| l.key == "water").unwrap().days.unwrap() - 2.0).abs() < 1e-9, "right now is still the kits alone");

        // Readiness: total − kits − places = what stays home.
        let s = statement(&c, today).unwrap();
        let w = s.rows.iter().find(|r| r.need == "Water").unwrap();
        assert_eq!(w.kits, Some(2.0));
        assert_eq!(w.places, Some(1.0));
        let total = w.total.unwrap();
        // 16 jugs in all (10, 2 on the shelf, 4 in the pantry) for 2 people: 8 days; 2 in kits, 1 on the shelf, 5 stay.
        assert!((total - 8.0).abs() < 1e-9, "{w:?}");
        assert!((w.stays.unwrap() - 5.0).abs() < 1e-9, "{w:?}");
        assert!(w.kits.unwrap() + w.places.unwrap() <= total, "the parts never exceed the whole");

        // Runs are kept (audit D2), newest first, and read back as they were.
        assert!(runs(&c).unwrap().is_empty());
        let (id, kept) = run_and_save(&c, "foot", today).unwrap();
        let all = runs(&c).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].now_first.as_deref(), Some("Food, day 2"), "8,000 kcal for two adults lasts part of day 2");
        assert!((all[0].now_days.unwrap() - kept.lines.iter().filter_map(|l| l.days).fold(f64::MAX, f64::min)).abs() < 1e-9);
        assert_eq!(get_run(&c, &id).unwrap(), kept);
        let rep = crate::reports::build::build(&c, "bugout_runs", today).unwrap();
        assert!(rep.exceptions.iter().any(|e| e.contains("under 72 hours")), "{:?}", rep.exceptions);
        delete_run(&c, &id).unwrap();
        assert!(runs(&c).unwrap().is_empty());
    }
}
