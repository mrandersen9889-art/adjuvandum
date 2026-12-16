//! Inventory › Fuel & Heating (author, 2026-12-05).
//!
//! ```text
//!   the table (data/reference/stove-fuels.json) ─► standard, lesser-known and homestead fuels,
//!       each figure with its named source; a blank means no named source gave one
//!   our stoves ─► a row of the table + the fuel one cooked meal takes (measured, or worked out
//!       from the row's burn time or fuel per liter boiled)
//!   cooking fuel on hand ─► a container's fuel ÷ fuel per meal = meals per container,
//!       used by Readiness wherever the household has not entered meals per canister itself
//! ```
//!
//! "No less" stays: a smaller meal at reduced rations is assumed to take no less fuel, since no
//! named source gives fuel per portion (author, 2026-12-04).

use super::InvError;
use crate::db;
use crate::readiness::num;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const JSON: &str = include_str!("../../../data/reference/stove-fuels.json");

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Source {
    pub title: String,
    pub publisher: String,
    pub url: String,
    pub read: String,
}

/// One sourced statement.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Said {
    pub text: String,
    pub source: String,
}

/// A fill and how long it burns: Trangia's 100 ml in 25 minutes, Esbit's 14 g in 12.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Fill {
    pub amount: f64,
    pub unit: String,
    pub minutes: f64,
    pub text: String,
    pub source: String,
}

/// The energy in a fuel, from a sourced figure: `btu` in one `per` (lb or gal). Used to turn a
/// heater's Btu an hour into fuel an hour, and a container's size into hours (inventory::fuel).
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Heat {
    pub btu: f64,
    pub per: String,
    pub text: String,
    pub source: String,
}

/// An amount of fuel.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Amount {
    pub amount: f64,
    pub unit: String,
}

/// One setting of a sourced heater or light: its output, its fuel an hour, or both.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Setting {
    pub name: String,
    pub btu_per_hour: Option<f64>,
    pub fuel_per_hour: Option<Amount>,
}

/// A fill and how many hours it burns: the Dietz #80's 31 oz in 27 hours.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct HoursFill {
    pub amount: f64,
    pub unit: String,
    pub hours: f64,
    pub text: String,
    pub source: String,
}

/// A stove, heater or light from a named source (author, 2026-12-07; stoves 2026-12-08), burning the fuel of a table row.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Device {
    pub id: String,
    /// cook, heat or light.
    #[serde(rename = "use")]
    pub purpose: String,
    pub name: String,
    pub row: String,
    #[serde(default)]
    pub settings: Vec<Setting>,
    pub fill: Option<HoursFill>,
    #[serde(default)]
    pub said: Vec<Said>,
    pub indoor: Option<Said>,
    /// The highest elevation its maker rates it for (an oxygen-sensing heater may shut off above it).
    pub altitude: Option<Said>,
    pub max_feet: Option<f64>,
}

/// Fuel to boil one liter of water.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct PerLiter {
    pub amount: f64,
    pub unit: String,
    pub text: String,
    pub source: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Row {
    pub id: String,
    /// standard, lesser (lesser-known) or homestead (survivalist and homesteader fuels).
    pub group: String,
    pub name: String,
    /// The product field "Fuel type" this row burns (None: no fuel, as with solar cookers).
    pub fuel_type: Option<String>,
    pub stoves: String,
    /// weight or volume: how its fuel is measured.
    pub unit_family: Option<String>,
    #[serde(default)]
    pub energy: Vec<Said>,
    /// Energy as numbers (per lb, per gal), each from a statement of a named source.
    #[serde(default)]
    pub heat: Vec<Heat>,
    #[serde(default)]
    pub efficiency: Vec<Said>,
    pub burner: Option<Said>,
    pub fill: Option<Fill>,
    #[serde(default)]
    pub boil: Vec<Said>,
    pub per_liter: Option<PerLiter>,
    pub bulk: Option<Said>,
    pub cold: Option<Said>,
    pub indoor: Said,
    pub storage: Option<Said>,
    #[serde(default)]
    pub hazards: Vec<Said>,
    /// The add-on pack the row came from (None: built into the app). Set on loading, never read from a file.
    #[serde(skip_deserializing)]
    pub pack: Option<String>,
}

#[derive(Debug, Deserialize)]
struct File {
    sources: BTreeMap<String, Source>,
    meal: MealRule,
    btu_definition: Said,
    rows: Vec<Row>,
    #[serde(default)]
    devices: Vec<Device>,
    altitude: AltitudeRule,
}

/// What elevation does to cooking (USDA FSIS), the elevation "high" starts at, and where the ZIP elevations come from.
#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct AltitudeRule {
    pub boil: Said,
    pub high_feet: f64,
    pub elevation: Said,
}

fn file() -> &'static File {
    static F: OnceLock<File> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(JSON).expect("data/reference/stove-fuels.json"))
}

/// Cascade Designs' (MSR) rule for planning stove fuel: one liter of water boiled per person per hot meal,
/// and a meal that boils no water still counts as a liter (author, 2026-12-07: "Fuel One Meal Takes ...
/// would auto-generate ... I don't know if a person is going to have the means on hand to know the answer").
#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct MealRule {
    pub liters_per_person: f64,
    pub text: String,
    pub source: String,
}

/// Btu to bring one liter of water from freezing to boiling: 1 L of water weighs 2.20462 lb, and EIA's
/// Btu raises one pound by 1 °F; 32 °F to 212 °F is 180 °F. Counted from freezing, so it errs high.
pub const BTU_TO_BOIL_A_LITER: f64 = 2.20462 * 180.0;

/// The efficiency in a sourced statement such as "LPG cookstoves 51% ± 6%": the first number before a %.
pub fn percent(text: &str) -> Option<f64> {
    let i = text.find('%')?;
    let head = &text[..i];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |j| j + 1);
    head[start..].parse::<f64>().ok().filter(|p| *p > 0.0 && *p <= 100.0)
}

/// A worked-out fuel for one household meal, and how it was worked out.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MealEstimate {
    pub amount: f64,
    pub unit: String,
    pub liters: f64,
    pub how: String,
}

/// The fuel one meal for `people` takes on row `r`, from named sources only:
///   liters a meal = people × 1 liter (Cascade Designs);
///   then the row's own tested fuel per liter boiled (MSR), or else
///   Btu to boil those liters from freezing ÷ the lowest sourced efficiency ÷ the fuel's Btu a pound or a gallon.
/// None when the household has no people yet or no named source gives enough to work it out.
pub fn meal_estimate(t: &Table, r: &Row, people: usize) -> Option<MealEstimate> {
    if people == 0 || r.fuel_type.is_none() {
        return None;
    }
    let m = &file().meal;
    let liters = people as f64 * m.liters_per_person;
    let pub_of = |k: &str| t.sources.get(k).map(|s| s.publisher.clone()).unwrap_or_else(|| k.to_string());
    let who = format!("{people} {} × {} liter a meal ({})", if people == 1 { "person" } else { "people" }, m.liters_per_person, pub_of(&m.source));
    if let Some(p) = &r.per_liter {
        let amount = p.amount * liters;
        return Some(MealEstimate { amount, unit: p.unit.clone(), liters, how: format!("{who}; {} ({}).", p.text, pub_of(&p.source)) });
    }
    let (eff, said) = r.efficiency.iter().filter_map(|e| percent(&e.text).map(|p| (p, e))).min_by(|a, b| a.0.total_cmp(&b.0))?;
    let h = r.heat.first()?;
    let btu = liters * BTU_TO_BOIL_A_LITER / (eff / 100.0);
    let in_per = btu / h.btu;
    // Show small amounts in the everyday unit: ounces of a weighed fuel, fluid ounces of a liquid.
    let (amount, unit) = match h.per.as_str() {
        "lb" => (convert(in_per, "lb", "oz").unwrap_or(in_per), "oz".to_string()),
        "gal" => (convert(in_per, "gal", "fl oz").unwrap_or(in_per), "fl oz".to_string()),
        u => (in_per, u.to_string()),
    };
    let def = &file().btu_definition;
    Some(MealEstimate {
        amount,
        unit,
        liters,
        how: format!(
            "{who}; about {:.0} Btu to bring a liter from freezing to a boil ({}: \"{}\"); at {eff}% efficiency ({}: {}); {} ({}).",
            BTU_TO_BOIL_A_LITER, pub_of(&def.source), def.text, pub_of(&said.source), said.text, h.text, pub_of(&h.source)
        ),
    })
}

/// People in the Household circle: the cooks' mouths.
pub fn household_people(conn: &Connection) -> Result<usize, InvError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM person WHERE circle_id = ?1 AND deleted = 0",
        [crate::bugout::HOUSEHOLD_CIRCLE],
        |r| r.get(0),
    )?;
    Ok(n.max(0) as usize)
}

pub fn rows() -> &'static [Row] {
    &file().rows
}

pub fn devices() -> &'static [Device] {
    &file().devices
}

pub fn row(id: &str) -> Option<&'static Row> {
    rows().iter().find(|r| r.id == id)
}

/// The table as this household has it: the built-in rows, then the rows of each stove-row pack it
/// added (author, 2026-12-07: "extra stove rows as the first add-on pack"). A pack's row and source ids
/// are prefixed with the pack's id ("pack-id/row-id"), so no pack can replace a built-in row or another pack's.
pub struct Table {
    pub rows: Vec<Row>,
    pub sources: BTreeMap<String, Source>,
}

impl Table {
    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }
}

pub fn table(conn: &Connection) -> Result<Table, InvError> {
    let mut t = Table { rows: rows().to_vec(), sources: file().sources.clone() };
    for p in super::addons::stove_packs(conn)? {
        let key = |k: &str| format!("{}/{k}", p.id);
        let re = |s: &mut Said| s.source = key(&s.source);
        for (k, src) in p.sources {
            t.sources.insert(key(&k), src);
        }
        for mut r in p.rows {
            r.id = key(&r.id);
            r.pack = Some(p.name.clone());
            r.energy.iter_mut().chain(r.efficiency.iter_mut()).chain(r.boil.iter_mut()).chain(r.hazards.iter_mut()).for_each(re);
            [&mut r.burner, &mut r.bulk, &mut r.cold, &mut r.storage].into_iter().flatten().for_each(re);
            re(&mut r.indoor);
            r.heat.iter_mut().for_each(|h| h.source = key(&h.source));
            if let Some(x) = r.fill.as_mut() {
                x.source = key(&x.source);
            }
            if let Some(x) = r.per_liter.as_mut() {
                x.source = key(&x.source);
            }
            t.rows.push(r);
        }
    }
    Ok(t)
}

// ------------------------------------------------------------------ units

/// Units, by family, in grams or milliliters.
const WEIGHT: &[(&str, f64)] = &[("g", 1.0), ("oz", 28.349523125), ("lb", 453.59237), ("kg", 1000.0)];
const VOLUME: &[(&str, f64)] = &[("ml", 1.0), ("fl oz", 29.5735295625), ("L", 1000.0), ("gal", 3785.411784)];

fn base(unit: &str) -> Option<(&'static str, f64)> {
    WEIGHT.iter().find(|(u, _)| *u == unit).map(|(_, f)| ("weight", *f)).or_else(|| VOLUME.iter().find(|(u, _)| *u == unit).map(|(_, f)| ("volume", *f)))
}

/// `amount` of `from` in `to`, when both measure the same way (weight or volume).
pub fn convert(amount: f64, from: &str, to: &str) -> Option<f64> {
    let (a, fa) = base(from)?;
    let (b, fb) = base(to)?;
    (a == b).then(|| amount * fa / fb)
}

pub fn units_for(family: Option<&str>) -> Vec<&'static str> {
    match family {
        Some("weight") => WEIGHT.iter().map(|(u, _)| *u).collect(),
        Some("volume") => VOLUME.iter().map(|(u, _)| *u).collect(),
        _ => vec![],
    }
}

// ------------------------------------------------------------------ our stoves

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoveInput {
    pub name: String,
    pub row_id: String,
    pub fuel_per_meal: Option<f64>,
    pub fuel_unit: Option<String>,
    pub notes: Option<String>,
    /// cook (the default), heat or light.
    #[serde(default)]
    pub purpose: Option<String>,
    #[serde(default)]
    pub btu_per_hour: Option<f64>,
    /// A heater's or light's fuel an hour, in fuel_unit.
    #[serde(default)]
    pub fuel_per_hour: Option<f64>,
    #[serde(default)]
    pub hours_per_day: Option<f64>,
    #[serde(default)]
    pub device_id: Option<String>,
    /// The device setting it runs at (Low, Medium, High); none: the highest, the safer figure.
    #[serde(default)]
    pub setting: Option<String>,
    /// Where it runs: indoors, vented (installed and vented to the outside) or outdoors (Fuel & Heating, 2026-12-10).
    #[serde(default)]
    pub place: Option<String>,
    /// A cooking stove's minutes on the flame a day (author, 2026-12-10, option a).
    #[serde(default)]
    pub minutes_per_day: Option<f64>,
    /// The household acknowledged, twice, the risk of a combination the sources call unsafe.
    #[serde(default)]
    pub accept_risk: bool,
    /// Added on Fuel & Heating › 2. Burners (author, 2026-12-13): stored, not counted, until it is combined with
    /// its fuel and put in use in 3. Stock and Use.
    #[serde(default)]
    pub start_stored: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stove {
    pub id: String,
    pub name: String,
    pub row_id: String,
    pub row_name: String,
    pub fuel_type: Option<String>,
    pub fuel_per_meal: Option<f64>,
    pub fuel_unit: Option<String>,
    pub notes: Option<String>,
    /// The Inventory product this stove is, when it was entered as one (author, 2026-12-07).
    pub product_id: Option<String>,
    /// cook, heat or light (author, 2026-12-07).
    pub purpose: String,
    pub btu_per_hour: Option<f64>,
    pub fuel_per_hour: Option<f64>,
    pub hours_per_day: Option<f64>,
    pub device_id: Option<String>,
    pub setting: Option<String>,
    /// A heater or light with no rate of its own: where its fuel an hour came from (a burner of the list).
    pub rate_from: Option<String>,
    /// A stove with no fuel per meal of its own: the worked-out figure is used, and this says how.
    pub estimate: Option<MealEstimate>,
    /// Where it runs, and its safe combination (Fuel & Heating, 2026-12-10).
    pub place: Option<String>,
    pub safety: super::safety::Verdict,
    /// When the household acknowledged the risk of an unsafe combination (shown in red wherever it is counted).
    pub risk_accepted_at: Option<String>,
    /// Kept, not in use: it draws on no fuel (author, 2026-12-10).
    pub stored: bool,
    /// A cooking stove's minutes on the flame a day (author, 2026-12-10, option a).
    pub minutes_per_day: Option<f64>,
}

impl Stove {
    /// What the safety rules need to know about it.
    pub fn as_burner(&self) -> super::safety::Burner {
        super::safety::Burner { purpose: self.purpose.clone(), fuel: self.fuel_type.clone(), row: Some(self.row_id.clone()), device: self.device_id.clone(), place: self.place.clone() }
    }
}

/// The safety rules' view of a burner about to be saved.
fn burner_of(purpose: &str, r: &Row, device: Option<&str>, place: Option<&str>) -> super::safety::Burner {
    super::safety::Burner { purpose: purpose.into(), fuel: r.fuel_type.clone(), row: Some(r.id.clone()), device: device.map(String::from), place: place.map(String::from) }
}

fn clean_place(p: Option<&str>) -> Result<Option<&str>, InvError> {
    match p.map(str::trim).filter(|p| !p.is_empty()) {
        None => Ok(None),
        Some(p) if ["indoors", "vented", "outdoors"].contains(&p) => Ok(Some(p)),
        Some(_) => Err(InvError::Invalid("Choose where it runs: indoors, installed and vented, or outdoors.".into())),
    }
}

pub fn save(conn: &Connection, id: Option<&str>, s: &StoveInput) -> Result<String, InvError> {
    let t = table(conn)?;
    let r = t.row(&s.row_id).ok_or_else(|| InvError::Invalid("Choose a stove and fuel from the table.".into()))?;
    if s.name.trim().is_empty() {
        return Err(InvError::Invalid("Give the stove a name.".into()));
    }
    let purpose = s.purpose.as_deref().unwrap_or("cook");
    if !["cook", "heat", "light"].contains(&purpose) {
        return Err(InvError::Invalid("Choose cooking, heating or lighting.".into()));
    }
    let cook = purpose == "cook";
    let amount = if cook { s.fuel_per_meal } else { s.fuel_per_hour };
    let (amount, unit) = match (amount, s.fuel_unit.as_deref()) {
        (None, _) => (None, None),
        (Some(v), _) if !(v > 0.0) => return Err(InvError::Invalid(format!("Fuel per {} must be more than zero.", if cook { "meal" } else { "hour" }))),
        (Some(v), Some(u)) if units_for(r.unit_family.as_deref()).contains(&u) => (Some(v), Some(u.to_string())),
        (Some(_), _) => return Err(InvError::Invalid(format!("Measure {} in {}.", r.name, units_for(r.unit_family.as_deref()).join(", ")))),
    };
    let (per_meal, per_hour) = if cook { (amount, None) } else { (None, amount) };
    let btu_per_hour = if cook { None } else { s.btu_per_hour };
    if btu_per_hour.is_some_and(|b| !(b > 0.0)) {
        return Err(InvError::Invalid("Btu an hour must be more than zero.".into()));
    }
    let hours = if cook { None } else { s.hours_per_day };
    if hours.is_some_and(|h| !(h > 0.0 && h <= 24.0)) {
        return Err(InvError::Invalid("Hours a day is more than 0 and at most 24.".into()));
    }
    let device = s.device_id.as_deref().filter(|d| devices().iter().any(|x| x.id == *d));
    let setting = device.and(s.setting.as_deref()).filter(|n| devices().iter().any(|d| Some(d.id.as_str()) == device && d.settings.iter().any(|x| x.name == *n)));
    let place = clean_place(s.place.as_deref())?;
    let verdict = super::safety::guard(s.name.trim(), &burner_of(purpose, r, device, place), s.accept_risk)?;
    let now = db::now_iso();
    let risk = verdict.unsafe_().then(|| now.clone());
    let notes = s.notes.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE household_stove SET name = ?2, row_id = ?3, fuel_per_meal = ?4, fuel_unit = ?5, notes = ?6, modified_at = ?7,
                 purpose = ?8, btu_per_hour = ?9, fuel_per_hour = ?10, hours_per_day = ?11, device_id = ?12, setting = ?13 WHERE id = ?1",
                params![id, s.name.trim(), s.row_id, per_meal, unit, notes, now, purpose, btu_per_hour, per_hour, hours, device, setting],
            )?;
            id.to_string()
        }
        None => {
            let id = db::new_id();
            conn.execute(
                "INSERT INTO household_stove (id, name, row_id, fuel_per_meal, fuel_unit, notes, created_at, modified_at, purpose, btu_per_hour, fuel_per_hour, hours_per_day, device_id, setting)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![id, s.name.trim(), s.row_id, per_meal, unit, notes, now, purpose, btu_per_hour, per_hour, hours, device, setting],
            )?;
            id
        }
    };
    conn.execute("UPDATE household_stove SET place = ?2, risk_accepted_at = ?3 WHERE id = ?1", params![id, place, risk])?;
    let what = match purpose { "heat" => "Heater", "light" => "Light", _ => "Stove" };
    db::log_change(conn, "stove", Some(&id), "saved", &format!("{what} saved: {}", s.name.trim()))?;
    if risk.is_some() {
        db::log_change(conn, "stove", Some(&id), "risk_accepted", &format!("Unsafe combination kept after two warnings: {}: {}", s.name.trim(), verdict.headline))?;
    }
    Ok(id)
}

/// In use or stored, and how long it runs a day: minutes for a cooking stove, hours for a heater or light
/// (Fuel & Heating, author 2026-12-10). A heater's or light's hours are also kept on its product page.
pub fn set_use(conn: &Connection, id: &str, stored: bool, minutes: Option<f64>, hours: Option<f64>) -> Result<(), InvError> {
    let (purpose, product): (String, Option<String>) = conn
        .query_row("SELECT purpose, product_id FROM household_stove WHERE id = ?1 AND deleted = 0", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| InvError::Invalid("That burner no longer exists.".into()))?;
    if minutes.is_some_and(|m| !(m > 0.0 && m <= 1440.0)) {
        return Err(InvError::Invalid("Minutes a day is more than 0 and at most 1,440.".into()));
    }
    if hours.is_some_and(|h| !(h > 0.0 && h <= 24.0)) {
        return Err(InvError::Invalid("Hours a day is more than 0 and at most 24.".into()));
    }
    let now = db::now_iso();
    if purpose == "cook" {
        conn.execute("UPDATE household_stove SET stored = ?2, minutes_per_day = ?3, modified_at = ?4 WHERE id = ?1", params![id, stored, minutes, now])?;
    } else {
        conn.execute("UPDATE household_stove SET stored = ?2, hours_per_day = ?3, modified_at = ?4 WHERE id = ?1", params![id, stored, hours, now])?;
        if let Some(p) = product {
            match hours {
                Some(h) => conn.execute("UPDATE product SET attributes = json_set(attributes, '$.hours_per_day', ?2), modified_at = ?3 WHERE id = ?1", params![p, h, now])?,
                None => conn.execute("UPDATE product SET attributes = json_remove(attributes, '$.hours_per_day'), modified_at = ?2 WHERE id = ?1", params![p, now])?,
            };
        }
    }
    db::log_change(conn, "stove", Some(id), "saved", if stored { "Burner marked stored (not counted)" } else { "Burner in use: how long a day saved" })?;
    Ok(())
}

/// Fuel & Heating › 3. Stock and Use (author, 2026-12-13): a burner combined with a fuel, where it runs, and the
/// setting it runs at. "Only one fuel source can likely be used at a time": switching the fuel replaces the one it
/// had. The combination is checked as on adding: an unsafe one is refused unless the household acknowledged the
/// risk twice. A burner of the list burns only the fuel its maker lists.
pub fn set_combo(conn: &Connection, id: &str, row_id: &str, place: Option<&str>, setting: Option<&str>, accept_risk: bool) -> Result<super::safety::Verdict, InvError> {
    let s = stoves(conn)?.into_iter().find(|s| s.id == id).ok_or_else(|| InvError::Invalid("That burner no longer exists.".into()))?;
    let t = table(conn)?;
    let r = t.row(row_id).ok_or_else(|| InvError::Invalid("Choose a fuel from the table.".into()))?;
    if r.fuel_type.is_none() && s.purpose != "cook" {
        return Err(InvError::Invalid(format!("{} burns no fuel; a heater or light needs one.", r.name)));
    }
    let device = s.device_id.as_deref().and_then(|d| devices().iter().find(|x| x.id == d));
    if let Some(d) = device {
        let own = row(&d.row).and_then(|x| x.fuel_type.clone());
        if own != r.fuel_type {
            return Err(InvError::Invalid(format!("{} burns {} only, as its maker lists it.", d.name, own.as_deref().unwrap_or("its own fuel").to_lowercase())));
        }
    }
    let place = clean_place(place)?;
    // Its settings: its own burner of the list, or the typical one it is counted as.
    let with_fuel = Stove { fuel_type: r.fuel_type.clone(), ..s.clone() };
    let rated = device.or_else(|| device_for(&with_fuel).map(|x| x.0));
    let setting = match (setting.map(str::trim).filter(|x| !x.is_empty()), rated) {
        (None, _) => None,
        (Some(n), Some(d)) if d.settings.iter().any(|x| x.name == n) || levels(d).iter().any(|(x, _)| x.name == n) => Some(n.to_string()),
        (Some(_), _) => return Err(InvError::Invalid("That setting isn't one this burner has.".into())),
    };
    let b = burner_of(&s.purpose, r, device.map(|d| d.id.as_str()), place);
    let verdict = super::safety::guard(&s.name, &b, accept_risk)?;
    let now = db::now_iso();
    let was: Option<String> = conn.query_row("SELECT risk_accepted_at FROM household_stove WHERE id = ?1", [id], |q| q.get(0))?;
    let risk = if verdict.unsafe_() { if accept_risk { Some(now.clone()) } else { was } } else { None };
    if let Some(p) = s.product_id.as_deref() {
        // Kept on the product too, so a later save of the product page keeps the same combination.
        let mut a: serde_json::Value = conn.query_row("SELECT attributes FROM product WHERE id = ?1", [p], |q| q.get::<_, Option<String>>(0))?
            .and_then(|x| serde_json::from_str(&x).ok())
            .unwrap_or_else(|| serde_json::json!({}));
        let o = a.as_object_mut().ok_or_else(|| InvError::Invalid("That product's details can't be read.".into()))?;
        let mut put = |k: &str, v: Option<serde_json::Value>| match v {
            Some(v) => {
                o.insert(k.into(), v);
            }
            None => {
                o.remove(k);
            }
        };
        if s.purpose == "cook" {
            put("stove_row", Some(r.id.clone().into()));
        } else {
            put("fuel_type", r.fuel_type.clone().map(Into::into));
        }
        put("burner_where", place.map(Into::into));
        put("burner_setting", setting.clone().map(Into::into));
        put("risk_accepted_for", verdict.unsafe_().then(|| risk_key(&b).into()));
        conn.execute("UPDATE product SET attributes = ?2, modified_at = ?3 WHERE id = ?1", params![p, a.to_string(), now])?;
    }
    conn.execute(
        "UPDATE household_stove SET row_id = ?2, place = ?3, setting = ?4, risk_accepted_at = ?5, modified_at = ?6 WHERE id = ?1",
        params![id, r.id, place, setting, risk, now],
    )?;
    db::log_change(conn, "stove", Some(id), "saved", &format!("{} combined with {}{}", s.name, r.name, setting.as_deref().map(|x| format!(", {}", x.to_lowercase())).unwrap_or_default()))?;
    if verdict.unsafe_() && accept_risk {
        db::log_change(conn, "stove", Some(id), "risk_accepted", &format!("Unsafe combination kept after two warnings: {}: {}", s.name, verdict.headline))?;
    }
    Ok(verdict)
}

/// The fuel one meal's cooking takes (Meals › 2. Burner, author 2026-12-13: "the burner to assess time used to cook ...
/// information on the energy expended"): the minutes on the flame × the burner's rate, and its heat in Btu.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CookFuel {
    pub burner: String,
    pub fuel_type: Option<String>,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub btu: Option<f64>,
    /// Where the rate came from, or why there is none.
    pub how: String,
}

pub fn cook_fuel(conn: &Connection, id: &str, minutes: f64) -> Result<CookFuel, InvError> {
    if !(minutes > 0.0 && minutes <= 1440.0) {
        return Err(InvError::Invalid("Minutes on the flame is more than 0 and at most 1,440.".into()));
    }
    let mut s = stoves(conn)?.into_iter().find(|s| s.id == id && s.purpose == "cook").ok_or_else(|| InvError::Invalid("Choose a stove from Fuel & Heating.".into()))?;
    let t = table(conn)?;
    let r = t.row(&s.row_id);
    if r.is_some_and(|r| r.fuel_type.is_none()) {
        return Ok(CookFuel { burner: s.name, fuel_type: None, amount: Some(0.0), unit: None, btu: None, how: "It burns no fuel.".into() });
    }
    // Its rate, even when no minutes a day are set on Fuel & Heating.
    if s.btu_per_hour.is_none() && s.fuel_per_hour.is_none() {
        fill_rate(&mut s);
    }
    let unit = s
        .fuel_per_hour
        .and(s.fuel_unit.clone())
        .or_else(|| r.and_then(|r| r.fill.as_ref().map(|f| f.unit.clone())))
        .or_else(|| r.and_then(|r| r.heat.first().map(|h| h.per.clone())))
        .or_else(|| r.and_then(|r| match r.unit_family.as_deref() { Some("volume") => Some("fl oz".to_string()), Some("weight") => Some("oz".to_string()), _ => None }));
    let per_hour = unit.as_deref().and_then(|u| super::fuel::cook_per_hour(r, &s, u));
    let Some(ph) = per_hour else {
        return Ok(CookFuel { burner: s.name, fuel_type: s.fuel_type, amount: None, unit: None, btu: None, how: "No named source gives this stove's rate: pick it from the list of common burners on Fuel & Heating.".into() });
    };
    let amount = ph * minutes / 60.0;
    let btu = r.zip(unit.as_deref()).and_then(|(r, u)| super::fuel::btu(r, amount, u));
    let how = s.rate_from.clone().unwrap_or_else(|| match r.and_then(|r| r.fill.as_ref()) {
        Some(f) => format!("{} ({})", f.text, t.sources.get(&f.source).map(|x| x.publisher.as_str()).unwrap_or(&f.source)),
        None => "From its rate on Fuel & Heating.".into(),
    });
    Ok(CookFuel { burner: s.name, fuel_type: s.fuel_type, amount: Some(amount), unit, btu, how })
}

/// The containers of one fuel product a meal's cooking burns (author, 2026-12-14: taking the fuel out is "an option at
/// Meal Creation ... an option to click on rather than something forced"): the cooking's fuel in the container's own
/// unit ÷ the fuel in one container. Returns the part of a container and the cooking in words.
pub fn cook_take(conn: &Connection, burner_id: &str, minutes: f64, product_id: &str) -> Result<(f64, CookFuel), InvError> {
    let c = cook_fuel(conn, burner_id, minutes)?;
    let (Some(amount), Some(unit)) = (c.amount, c.unit.clone()) else {
        return Err(InvError::Invalid(format!("{} has no rate from a named source, so its fuel can't be taken out. {}", c.burner, c.how)));
    };
    let stock = fuel_stock(conn)?;
    let (_, name, attrs, _) = stock.iter().find(|s| s.0 == product_id).ok_or_else(|| InvError::Invalid("Choose the fuel container it burned from.".into()))?;
    if attrs.get("fuel_type").and_then(|v| v.as_str()) != c.fuel_type.as_deref() {
        return Err(InvError::Invalid(format!("{name} is not the fuel {} burns.", c.burner)));
    }
    let each = crate::readiness::num(attrs, "fuel_amount").filter(|a| *a > 0.0);
    let each_unit = attrs.get("fuel_amount_unit").and_then(|v| v.as_str());
    let (Some(each), Some(each_unit)) = (each, each_unit) else {
        return Err(InvError::Invalid(format!("Enter the fuel in each container of {name} (on its product page) so the app knows how much of one the cooking takes.")));
    };
    let t = table(conn)?;
    let r = c.fuel_type.as_deref().and_then(|f| super::fuel::fuel_row(&t, attrs, f));
    let used = super::fuel::amount_in(r, amount, &unit, each_unit).ok_or_else(|| InvError::Invalid(format!("The cooking is counted in {unit} and {name} in {each_unit}: they can't be compared.")))?;
    Ok((used / each, c))
}

/// One setting of a burner and how long its fuel lasts at it, everything else as it is (author, 2026-12-13:
/// "study the length of time one can rely on the product at different settings").
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelDays {
    pub name: String,
    /// Its rate, in words: "6,500 Btu an hour".
    pub figure: String,
    /// The middle of Low and High, worked out, not the maker's own figure.
    pub estimate: bool,
    /// Days its fuel lasts with this burner in use at this setting; None when it can't be counted yet.
    pub days: Option<f64>,
}

/// Each burner of the list with a Low and a High: how long its fuel lasts at Low, Medium and High.
pub fn level_days(t: &Table, burners: &[Stove], stock: &[super::fuel::Stock], conn: &Connection) -> Result<BTreeMap<String, Vec<LevelDays>>, InvError> {
    let mut out = BTreeMap::new();
    for s in burners {
        // A heater with the Btu from its own label has one rate.
        if s.rate_from.is_none() && (s.btu_per_hour.is_some() || s.fuel_per_hour.is_some()) {
            continue;
        }
        let Some((d, _)) = device_for(s) else { continue };
        let lv = levels(d);
        if lv.is_empty() {
            continue;
        }
        let mut rows = vec![];
        for (x, estimate) in lv {
            let mut alt = burners.to_vec();
            let a = alt.iter_mut().find(|a| a.id == s.id).expect("the burner is in the list");
            if a.fuel_per_hour.is_some() {
                a.fuel_unit = None;
            }
            a.btu_per_hour = None;
            a.fuel_per_hour = None;
            a.rate_from = None;
            a.stored = false;
            a.device_id = Some(d.id.clone());
            a.setting = Some(x.name.clone());
            if a.purpose != "cook" || a.minutes_per_day.is_some() {
                fill_rate(a);
            }
            let (_, mut lines) = super::fuel::summarize(t, &alt, stock);
            hold_back(conn, t, &mut lines)?;
            let days = lines.iter().find(|l| l.fuel_type == s.fuel_type.clone().unwrap_or_default()).and_then(|l| l.days);
            let figure = match (&x.fuel_per_hour, x.btu_per_hour) {
                (Some(f), Some(b)) => format!("{} Btu an hour, {} {} an hour", thousands(b), f.amount, f.unit),
                (Some(f), None) => format!("{} {} an hour", f.amount, f.unit),
                (None, Some(b)) => format!("{} Btu an hour", thousands(b)),
                (None, None) => String::new(),
            };
            rows.push(LevelDays { name: x.name, figure, estimate, days });
        }
        out.insert(s.id.clone(), rows);
    }
    Ok(out)
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE household_stove SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, db::now_iso()])?;
    db::log_change(conn, "stove", Some(id), "deleted", "Stove removed")?;
    Ok(())
}

pub fn stoves(conn: &Connection) -> Result<Vec<Stove>, InvError> {
    // A stove that is a product goes when the product goes (and comes back with Undo).
    let mut stmt = conn.prepare(
        "SELECT s.id, s.name, s.row_id, s.fuel_per_meal, s.fuel_unit, s.notes, s.product_id, s.purpose, s.btu_per_hour, s.fuel_per_hour, s.hours_per_day, s.device_id, s.setting, s.place, s.risk_accepted_at, s.stored, s.minutes_per_day FROM household_stove s
         LEFT JOIN product p ON p.id = s.product_id
         WHERE s.deleted = 0 AND (s.product_id IS NULL OR p.deleted = 0) ORDER BY s.name COLLATE NOCASE",
    )?;
    let t = table(conn)?;
    let people = household_people(conn)?;
    let mut v = stmt
        .query_map([], |q| {
            let row_id: String = q.get(2)?;
            let r = t.row(&row_id);
            Ok(Stove {
                id: q.get(0)?,
                name: q.get(1)?,
                row_name: r.map(|r| r.name.clone()).unwrap_or_else(|| "A row no longer in the table".into()),
                fuel_type: r.and_then(|r| r.fuel_type.clone()),
                row_id,
                fuel_per_meal: q.get(3)?,
                fuel_unit: q.get(4)?,
                notes: q.get(5)?,
                product_id: q.get(6)?,
                purpose: q.get(7)?,
                btu_per_hour: q.get(8)?,
                fuel_per_hour: q.get(9)?,
                hours_per_day: q.get(10)?,
                device_id: q.get(11)?,
                setting: q.get(12)?,
                rate_from: None,
                estimate: None,
                place: q.get(13)?,
                risk_accepted_at: q.get(14)?,
                stored: q.get::<_, i64>(15)? == 1,
                minutes_per_day: q.get(16)?,
                safety: Default::default(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for s in v.iter_mut() {
        s.safety = super::safety::check(&s.as_burner());
    }
    // A heater or light without a rate of its own uses its burner of the list, or a typical one for its fuel.
    for s in v.iter_mut().filter(|s| (s.purpose != "cook" || s.minutes_per_day.is_some()) && s.btu_per_hour.is_none() && s.fuel_per_hour.is_none()) {
        fill_rate(s);
    }
    // A stove without its own figure uses the worked-out one, so every count that follows has it.
    for s in v.iter_mut().filter(|s| s.purpose == "cook" && s.fuel_per_meal.is_none()) {
        if let Some(e) = t.row(&s.row_id).and_then(|r| meal_estimate(&t, r, people)) {
            s.fuel_per_meal = Some(e.amount);
            s.fuel_unit = Some(e.unit.clone());
            s.estimate = Some(e);
        }
    }
    Ok(v)
}

/// The burner of the list that stands for a burner, and whether the household picked it: its own pick, or
/// else the first of the list that burns its fuel for the same use (a typical one).
pub fn device_for(s: &Stove) -> Option<(&'static Device, bool)> {
    let fuel = |d: &Device| row(&d.row).and_then(|r| r.fuel_type.clone());
    if let Some(d) = s.device_id.as_deref().and_then(|id| devices().iter().find(|d| d.id == id)) {
        return Some((d, true));
    }
    devices().iter().find(|d| d.purpose == s.purpose && s.fuel_type.is_some() && fuel(d) == s.fuel_type).map(|d| (d, false))
}

/// The setting named, or else the hungriest (the safer figure for planning). "Medium" on a burner whose maker
/// names only Low and High is the middle of the two (author, 2026-12-13).
pub fn setting_of(d: &Device, name: Option<&str>) -> Option<Setting> {
    let draw = |x: &Setting| x.btu_per_hour.or(x.fuel_per_hour.as_ref().map(|a| a.amount)).unwrap_or(0.0);
    if let Some(n) = name {
        if let Some(x) = d.settings.iter().find(|x| x.name == n) {
            return Some(x.clone());
        }
        if let Some((x, _)) = levels(d).into_iter().find(|(x, _)| x.name == n) {
            return Some(x);
        }
    }
    d.settings.iter().max_by(|a, b| draw(a).total_cmp(&draw(b))).cloned()
}

/// Low, Medium and High of a burner of the list (author, 2026-12-13: "Medium is the middle ground between low
/// and high"), with whether the figure is the middle worked out rather than the maker's own. Empty when the
/// maker names no Low and High (one setting).
pub fn levels(d: &Device) -> Vec<(Setting, bool)> {
    let named = |n: &str| d.settings.iter().find(|x| x.name.eq_ignore_ascii_case(n));
    let (Some(lo), Some(hi)) = (named("Low"), named("High")) else { return vec![] };
    let mid = match named("Medium") {
        Some(m) => (m.clone(), false),
        None => {
            let avg = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| (a + b) / 2.0);
            let fuel = match (&lo.fuel_per_hour, &hi.fuel_per_hour) {
                (Some(a), Some(b)) if a.unit == b.unit => Some(Amount { amount: ((a.amount + b.amount) / 2.0 * 10000.0).round() / 10000.0, unit: a.unit.clone() }),
                _ => None,
            };
            (Setting { name: "Medium".into(), btu_per_hour: avg(lo.btu_per_hour, hi.btu_per_hour), fuel_per_hour: fuel }, true)
        }
    };
    let as_named = |x: &Setting, n: &str| Setting { name: n.into(), ..x.clone() };
    vec![(as_named(lo, "Low"), false), mid, (as_named(hi, "High"), false)]
}

/// 9000.0 → "9,000".
pub fn thousands(x: f64) -> String {
    let n = x.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Give a heater or light with no rate of its own the rate of its burner of the list (author, 2026-12-08:
/// nobody types a burn rate), and say where it came from.
pub fn fill_rate(s: &mut Stove) {
    let Some((d, picked)) = device_for(s) else { return };
    let st = setting_of(d, s.setting.as_deref());
    let st = st.as_ref();
    let figure = if let Some(a) = st.and_then(|x| x.fuel_per_hour.clone()) {
        s.fuel_per_hour = Some(a.amount);
        s.fuel_unit = Some(a.unit.clone());
        format!("{} {} an hour", a.amount, a.unit)
    } else if let Some(b) = st.and_then(|x| x.btu_per_hour) {
        s.btu_per_hour = Some(b);
        format!("{} Btu an hour", thousands(b))
    } else if let Some(f) = d.fill.as_ref() {
        let per = (f.amount / f.hours * 1000.0).round() / 1000.0;
        s.fuel_per_hour = Some(per);
        s.fuel_unit = Some(f.unit.clone());
        format!("{} {} an hour ({} {} lasts {} hours)", per, f.unit, f.amount, f.unit, f.hours)
    } else {
        return;
    };
    let middle = st.is_some_and(|x| levels(d).iter().any(|(l, est)| *est && l.name == x.name));
    let at = st
        .filter(|_| d.settings.len() > 1)
        .map(|x| format!(", {}{}", x.name.to_lowercase(), if middle { " (the middle of low and high, worked out)" } else { "" }))
        .unwrap_or_default();
    if picked {
        s.setting = st.map(|x| x.name.clone());
        s.rate_from = Some(format!("{}{at}: {figure}, from the list of common burners.", d.name));
    } else {
        s.rate_from = Some(format!("Counted as a typical one, {}{at}: {figure}. Pick yours from the list if it is different.", d.name));
    }
}

// ------------------------------------------------------------------ stoves kept as products

/// A product chosen on Create new entry as a stove from the table (author, 2026-12-07), as
/// opposed to the fuel it burns. Its attributes: cooking_kind "stove", stove_row (a row id),
/// and, when known, fuel_per_meal in fuel_per_meal_unit.
pub fn is_stove(attrs: &serde_json::Value) -> bool {
    attrs.get("cooking_kind").and_then(|v| v.as_str()) == Some("stove")
}

/// Keep Our stoves in step with a product: a stove product is one of Our stoves (named as the
/// product, with its row and fuel per meal); a product that is no longer a stove is not.
pub fn sync_product(conn: &Connection, product_id: &str, name: &str, attrs: Option<&serde_json::Value>) -> Result<(), InvError> {
    let now = db::now_iso();
    let linked: Option<String> = conn
        .query_row("SELECT id FROM household_stove WHERE product_id = ?1 AND deleted = 0", [product_id], |r| r.get(0))
        .ok();
    let t = table(conn)?;
    // A fuel-burning heater (Utilities › Heating and cooling) or light (› Lighting) is one of Our heaters
    // or lights too (author, 2026-12-07: "not my propane fueled heater in the readiness module").
    let sub: Option<String> = conn
        .query_row(
            "SELECT s.name FROM product p JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id WHERE p.id = ?1 AND c.code = 3",
            [product_id],
            |r| r.get(0),
        )
        .ok();
    let burner = match sub.as_deref() {
        Some("Heating and cooling") => Some("heat"),
        Some("Lighting") => Some("light"),
        _ => None,
    };
    if let (Some(purpose), Some(a)) = (burner, attrs) {
        // Its fuel: the Fuel type chosen, or else the fuel of the burner picked from the list.
        let picked = picked_device(a, purpose);
        let fuel = a.get("fuel_type").and_then(|v| v.as_str()).map(String::from).or_else(|| picked.and_then(|d| row(&d.row)).and_then(|r| r.fuel_type.clone()));
        let r = fuel.as_deref().and_then(|f| super::fuel::fuel_row(&t, a, f));
        sync_burner(conn, product_id, name, purpose, a, r, linked)?;
        return product_safety(conn, product_id, name, a);
    }
    let r = attrs.filter(|a| is_stove(a)).and_then(|a| a.get("stove_row")?.as_str()).and_then(|id| t.row(id));
    let Some(r) = r else {
        if let Some(id) = linked {
            conn.execute("UPDATE household_stove SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
        }
        return Ok(());
    };
    let a = attrs.expect("a stove row comes from attributes");
    let device = picked_device(a, "cook").map(|d| d.id.clone());
    let unit = a.get("fuel_per_meal_unit").and_then(|v| v.as_str()).filter(|u| units_for(r.unit_family.as_deref()).contains(u));
    let per = num(a, "fuel_per_meal").filter(|v| *v > 0.0).filter(|_| unit.is_some());
    let unit = per.and(unit);
    match linked {
        Some(id) => {
            conn.execute(
                "UPDATE household_stove SET name = ?2, row_id = ?3, fuel_per_meal = ?4, fuel_unit = ?5, modified_at = ?6, device_id = ?7 WHERE id = ?1",
                params![id, name, r.id, per, unit, now, device],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO household_stove (id, name, row_id, fuel_per_meal, fuel_unit, product_id, created_at, modified_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
                params![db::new_id(), name, r.id, per, unit, product_id, now, device],
            )?;
        }
    }
    product_safety(conn, product_id, name, a)
}

/// The combination a product's acknowledgment was given for: a changed burner, fuel or place asks again.
pub fn risk_key(b: &super::safety::Burner) -> String {
    format!("{}|{}|{}|{}", b.purpose, b.fuel.as_deref().unwrap_or(""), b.device.as_deref().unwrap_or(""), b.place.as_deref().unwrap_or(""))
}

/// Where a burner kept as a product runs (attribute burner_where), and its safe combination: an unsafe one
/// is refused unless the household acknowledged the risk of this very combination (attribute risk_accepted_for).
fn product_safety(conn: &Connection, product_id: &str, name: &str, a: &serde_json::Value) -> Result<(), InvError> {
    let Some(st) = stoves(conn)?.into_iter().find(|s| s.product_id.as_deref() == Some(product_id)) else { return Ok(()) };
    let place = clean_place(a.get("burner_where").and_then(|v| v.as_str()))?;
    let mut b = st.as_burner();
    b.place = place.map(String::from);
    let accepted = a.get("risk_accepted_for").and_then(|v| v.as_str()) == Some(risk_key(&b).as_str());
    let v = super::safety::guard(name, &b, accepted)?;
    let was: Option<String> = conn.query_row("SELECT risk_accepted_at FROM household_stove WHERE id = ?1", [&st.id], |r| r.get(0))?;
    let risk = if v.unsafe_() { was.or_else(|| Some(db::now_iso())) } else { None };
    conn.execute("UPDATE household_stove SET place = ?2, risk_accepted_at = ?3 WHERE id = ?1", params![st.id, place, risk])?;
    Ok(())
}

/// Add a stove, heater or light on Fuel & Heating (author, 2026-12-10: burners "land on in the
/// Inventory>Products section"): it is saved as an Inventory product, one on hand, and becomes one of the
/// household's burners through sync_product, with the same safety check.
pub fn add_as_product(conn: &Connection, s: &StoveInput, today: &str) -> Result<String, InvError> {
    let t = table(conn)?;
    let r = t.row(&s.row_id).ok_or_else(|| InvError::Invalid("Choose a stove and fuel from the table.".into()))?;
    if s.name.trim().is_empty() {
        return Err(InvError::Invalid("Give it a name.".into()));
    }
    let purpose = s.purpose.as_deref().unwrap_or("cook");
    let place = clean_place(s.place.as_deref())?;
    let device = s.device_id.as_deref().filter(|d| devices().iter().any(|x| x.id == *d));
    let b = burner_of(purpose, r, device, place);
    let mut a = serde_json::Map::new();
    let mut put = |k: &str, v: serde_json::Value| {
        if !v.is_null() {
            a.insert(k.into(), v);
        }
    };
    use serde_json::json;
    let sub = match purpose {
        "heat" | "light" => {
            put("burns_fuel", json!(true));
            put("fuel_type", json!(r.fuel_type));
            put("btu_per_hour", json!(s.btu_per_hour));
            put("hours_per_day", json!(s.hours_per_day));
            put("burner_setting", json!(s.setting));
            if purpose == "heat" { "Heating and cooling" } else { "Lighting" }
        }
        "cook" => {
            put("cooking_kind", json!("stove"));
            put("stove_row", json!(r.id));
            put("fuel_per_meal", json!(s.fuel_per_meal));
            put("fuel_per_meal_unit", json!(s.fuel_per_meal.and(s.fuel_unit.clone())));
            "Cooking"
        }
        _ => return Err(InvError::Invalid("Choose cooking, heating or lighting.".into())),
    };
    put("burner_device", json!(device));
    put("burner_where", json!(place));
    if s.accept_risk {
        put("risk_accepted_for", json!(risk_key(&b)));
    }
    let p = super::ProductInput {
        name: s.name.trim().into(),
        category_id: "ca000000-0000-4000-8000-000000000003".into(),
        subcategory_id: Some(crate::templates::subcategory_id(3, sub)),
        notes: s.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(String::from),
        attributes: Some(serde_json::Value::Object(a)),
        ..Default::default()
    };
    if s.minutes_per_day.is_some_and(|m| !(m > 0.0 && m <= 1440.0)) {
        return Err(InvError::Invalid("Minutes a day is more than 0 and at most 1,440.".into()));
    }
    let lot = super::LotInput { quantity: 1.0, acquired_on: today.into(), ..Default::default() };
    let id = super::create_entry(conn, &p, Some(&lot), &[])?;
    if purpose == "cook" {
        conn.execute("UPDATE household_stove SET minutes_per_day = ?2 WHERE product_id = ?1 AND deleted = 0", params![id, s.minutes_per_day])?;
    }
    if s.start_stored {
        conn.execute("UPDATE household_stove SET stored = 1 WHERE product_id = ?1 AND deleted = 0", params![id])?;
    }
    Ok(id)
}

/// Fuel added on Fuel & Heating › 1. Fuel (author, 2026-12-13: "Fuel and Burners can be added to the app in either
/// directions"): an Inventory product under Utilities › Fuel, with its fuel type and the fuel in each container.
#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct FuelInput {
    pub name: String,
    pub fuel_type: String,
    pub amount: f64,
    pub unit: String,
    pub containers: f64,
    pub location_id: Option<String>,
}

pub fn add_fuel(conn: &Connection, f: &FuelInput, today: &str) -> Result<String, InvError> {
    if f.name.trim().is_empty() {
        return Err(InvError::Invalid("Give the fuel a name, as on its label: 1-lb propane cylinder.".into()));
    }
    let r = rows().iter().find(|r| r.fuel_type.as_deref() == Some(f.fuel_type.as_str())).ok_or_else(|| InvError::Invalid("Choose its fuel type.".into()))?;
    if !(f.amount > 0.0) {
        return Err(InvError::Invalid("Enter the fuel in each container, as printed on it.".into()));
    }
    if !units_for(r.unit_family.as_deref()).contains(&f.unit.as_str()) {
        return Err(InvError::Invalid(format!("Measure {} in {}.", f.fuel_type.to_lowercase(), units_for(r.unit_family.as_deref()).join(", "))));
    }
    if !(f.containers > 0.0) {
        return Err(InvError::Invalid("How many containers? Enter a number more than zero.".into()));
    }
    let p = super::ProductInput {
        name: f.name.trim().into(),
        category_id: "ca000000-0000-4000-8000-000000000003".into(),
        subcategory_id: Some(crate::templates::subcategory_id(3, "Fuel")),
        attributes: Some(serde_json::json!({ "fuel_type": f.fuel_type, "fuel_amount": f.amount, "fuel_amount_unit": f.unit })),
        ..Default::default()
    };
    let lot = super::LotInput { quantity: f.containers, acquired_on: today.into(), ..Default::default() };
    let split = super::Split { location_id: f.location_id.clone().filter(|l| !l.is_empty()), quantity: f.containers };
    super::create_entry(conn, &p, Some(&lot), &[split])
}

/// The burner a product names from the list of common burners (attribute burner_device), for the same use.
fn picked_device(a: &serde_json::Value, purpose: &str) -> Option<&'static Device> {
    let id = a.get("burner_device")?.as_str()?;
    devices().iter().find(|d| d.id == id && d.purpose == purpose)
}

/// A heater or light product that burns a fuel from the table: listed under Our heaters (lights) with
/// its Btu an hour, fuel an hour and hours a day from the product page. One that burns no fuel, or no
/// fuel the table knows, is not.
fn sync_burner(conn: &Connection, product_id: &str, name: &str, purpose: &str, a: &serde_json::Value, r: Option<&Row>, linked: Option<String>) -> Result<(), InvError> {
    let now = db::now_iso();
    let burns = a.get("burns_fuel").and_then(|v| v.as_bool()) != Some(false);
    let Some(r) = r.filter(|_| burns) else {
        if let Some(id) = linked {
            conn.execute("UPDATE household_stove SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
        }
        return Ok(());
    };
    // Its rate: the Btu on its label when entered; else the burner picked from the list (stoves::fill_rate).
    // Nobody types a fuel an hour (author, 2026-12-08).
    let btu = num(a, "btu_per_hour").filter(|v| *v > 0.0);
    let device = picked_device(a, purpose).filter(|d| d.row == r.id || row(&d.row).and_then(|x| x.fuel_type.clone()) == r.fuel_type);
    let setting = device.and_then(|d| setting_of(d, a.get("burner_setting").and_then(|v| v.as_str()))).map(|x| x.name.clone());
    let device = device.map(|d| d.id.clone());
    let (unit, per): (Option<String>, Option<f64>) = (None, None);
    let hours = num(a, "hours_per_day").filter(|h| *h > 0.0 && *h <= 24.0);
    match linked {
        Some(id) => {
            conn.execute(
                "UPDATE household_stove SET name = ?2, row_id = ?3, fuel_per_meal = NULL, fuel_unit = ?4, purpose = ?5, btu_per_hour = ?6, fuel_per_hour = ?7, hours_per_day = ?8, modified_at = ?9, device_id = ?10, setting = ?11 WHERE id = ?1",
                params![id, name, r.id, unit, purpose, btu, per, hours, now, device, setting],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO household_stove (id, name, row_id, fuel_unit, product_id, purpose, btu_per_hour, fuel_per_hour, hours_per_day, created_at, modified_at, device_id, setting)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11, ?12)",
                params![db::new_id(), name, r.id, unit, product_id, purpose, btu, per, hours, now, device, setting],
            )?;
        }
    }
    Ok(())
}

/// Meals one container gives with the household's stoves: the container's fuel ÷ fuel per meal.
/// With more than one stove for the same fuel, the hungriest one is used (the safer figure).
/// None when no stove for this fuel has a fuel-per-meal figure in a matching unit.
pub fn meals_per_container(stoves: &[Stove], fuel_type: &str, amount: f64, unit: &str) -> Option<(f64, String)> {
    stoves
        .iter()
        .filter(|s| s.purpose == "cook" && s.fuel_type.as_deref() == Some(fuel_type))
        .filter_map(|s| {
            let per = convert(s.fuel_per_meal?, s.fuel_unit.as_deref()?, unit)?;
            (per > 0.0).then(|| (amount / per, s.name.clone()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Meals per container for a cooking product: the household's own count first, then its stoves.
pub fn product_meals(attrs: &serde_json::Value, stoves: &[Stove]) -> Option<f64> {
    if is_stove(attrs) {
        return None; // a stove is not fuel
    }
    if let Some(m) = num(attrs, "meals_per_canister") {
        return Some(m);
    }
    let fuel = attrs.get("fuel_type")?.as_str()?;
    let unit = attrs.get("fuel_amount_unit")?.as_str()?;
    meals_per_container(stoves, fuel, num(attrs, "fuel_amount")?, unit).map(|m| m.0)
}

// ------------------------------------------------------------------ the page

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StovesView {
    pub rows: Vec<Row>,
    pub sources: BTreeMap<String, Source>,
    /// Burners.
    pub stoves: Vec<Stove>,
    /// Each fuel product, explained: what one container holds and gives on each burner.
    pub fuel: Vec<super::fuel::Container>,
    /// Each fuel: on hand, burned a day, and days it lasts with everything running.
    pub lines: Vec<super::fuel::FuelLine>,
    /// Heaters and lights from named sources.
    pub devices: Vec<Device>,
    /// Add-on packs of stove rows this household added.
    pub packs: Vec<super::addons::PackInfo>,
    pub weight_units: Vec<String>,
    pub volume_units: Vec<String>,
    /// People in the household, and the worked-out fuel for one meal on each row that has one.
    pub people: usize,
    pub meal_estimates: BTreeMap<String, MealEstimate>,
    /// The days the household plans for (Readiness goal), which each fuel's answer is measured against.
    pub plan_days: i64,
    /// Home elevation from the ZIP, and what it changes.
    pub altitude: Option<Altitude>,
    /// Generators, small engines and vehicles: what burns fuel without being a stove, heater or light.
    pub engines: Vec<Engine>,
    /// For each fuel an engine burns (gasoline, mostly): its uses as a tree and the order it goes in when short.
    pub trees: Vec<FuelTree>,
    /// For each burner with a Low and a High (by burner id): how long its fuel lasts at Low, Medium and High.
    pub levels: BTreeMap<String, Vec<LevelDays>>,
    /// Every fuel a burner can be combined with: the table's rows that burn a fuel.
    pub fuel_choices: Vec<(String, String, Option<String>)>,
    /// Places, tiers, sources and the rules for every household (Safe combinations).
    pub safety: super::safety::Reference,
}

/// A generator, small engine or vehicle (Fuel & Heating, 2026-12-10). Vehicles stay in Inventory › Kits.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub name: String,
    /// generator, engine (a small engine: chainsaw, mower, pump) or vehicle.
    pub kind: String,
    pub fuel_type: Option<String>,
    pub product_id: Option<String>,
    pub per_hour_gal: Option<f64>,
    /// Vehicles: gallons kept for leaving.
    pub reserve_gal: f64,
    pub safety: super::safety::Verdict,
}

/// One fuel's uses (author, 2026-12-10: "a process tree ... a use for it (non-burner)(burner) and then the
/// non-burner has sub-uses"), and the order it goes in when it runs short, with "Protect the fuel for leaving"
/// on and off.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FuelTree {
    pub fuel_type: String,
    pub unit: String,
    /// On hand in all, before anything is kept back.
    pub total: f64,
    pub reserve: f64,
    /// Burner uses: stoves, heaters and lights (optional for gasoline).
    pub burners: Vec<String>,
    /// Non-burner uses, by kind.
    pub vehicles: Vec<String>,
    pub generators: Vec<String>,
    pub small_engines: Vec<String>,
    /// When short, in order: with the fuel for leaving protected, and not.
    pub protected: Vec<String>,
    pub unprotected: Vec<String>,
}

/// Generators (Utilities › Power) and small engines (Tools › Power tools) with a fuel type, and the vehicles.
pub fn engines(conn: &Connection) -> Result<Vec<Engine>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.attributes, c.code FROM product p JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1 AND ((c.code = 3 AND s.name = 'Power') OR (c.code = 4 AND s.name = 'Power tools')) ORDER BY p.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?.collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for (id, name, attrs, code) in rows {
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let Some(fuel) = a.get("fuel_type").and_then(|v| v.as_str()).map(String::from) else { continue };
        let kind = if code == 3 { "generator" } else { "engine" };
        let safety = super::safety::check(&super::safety::Burner { purpose: kind.into(), fuel: Some(fuel.clone()), ..Default::default() });
        out.push(Engine { name, kind: kind.into(), fuel_type: Some(fuel), product_id: Some(id), per_hour_gal: crate::readiness::num(&a, "fuel_per_hour_gal").filter(|g| *g > 0.0), reserve_gal: 0.0, safety });
    }
    for v in crate::bugout::vehicles::vehicles(conn)? {
        let safety = super::safety::check(&super::safety::Burner { purpose: "vehicle".into(), fuel: Some(v.fuel_type.clone()), ..Default::default() });
        out.push(Engine { name: v.name, kind: "vehicle".into(), fuel_type: Some(v.fuel_type), product_id: None, per_hour_gal: None, reserve_gal: v.reserve_gal, safety });
    }
    Ok(out)
}

/// The tree for each fuel an engine burns.
pub fn trees(lines: &[super::fuel::FuelLine], burners: &[Stove], engines: &[Engine]) -> Vec<FuelTree> {
    use super::fuel::say;
    let mut fuels: Vec<String> = engines.iter().filter_map(|e| e.fuel_type.clone()).collect();
    fuels.sort();
    fuels.dedup();
    fuels
        .into_iter()
        .map(|f| {
            let l = lines.iter().find(|l| l.fuel_type == f);
            let unit = l.map(|l| l.unit.clone()).unwrap_or_else(|| "gal".into());
            let (total, reserve) = l.map(|l| (l.stock + l.reserve, l.reserve)).unwrap_or((0.0, 0.0));
            let of = |k: &str| engines.iter().filter(|e| e.kind == k && e.fuel_type.as_deref() == Some(f.as_str())).collect::<Vec<_>>();
            let vehicles: Vec<String> = of("vehicle").iter().map(|e| if e.reserve_gal > 0.0 { format!("{}: {} gal kept for leaving", e.name, say(e.reserve_gal)) } else { format!("{}: nothing kept for leaving yet", e.name) }).collect();
            let generators: Vec<String> = of("generator").iter().map(|e| format!("{}{}", e.name, e.per_hour_gal.map(|g| format!(": {} gal an hour", say(g))).unwrap_or_default())).collect();
            let small: Vec<String> = of("engine").iter().map(|e| e.name.clone()).collect();
            let burns: Vec<String> = burners.iter().filter(|b| b.fuel_type.as_deref() == Some(f.as_str())).map(|b| b.name.clone()).collect();
            let leaving = if reserve > 0.0 { format!("Fuel kept for leaving: {} {unit}", say(reserve)) } else { "Fuel kept for leaving (none set yet)".into() };
            let home = if burns.is_empty() { "The generator".to_string() } else { format!("The generator and {}", burns.join(", ")) };
            let last = if small.is_empty() { "Small engines (none yet): the first to go without".to_string() } else { format!("Small engines ({}): the first to go without", small.join(", ")) };
            FuelTree {
                protected: vec![leaving.clone(), home.clone(), last.clone()],
                unprotected: vec![home, leaving.replacen("Fuel kept for leaving", "The vehicles' fuel for leaving", 1), last],
                fuel_type: f,
                unit,
                total,
                reserve,
                burners: burns,
                vehicles,
                generators,
                small_engines: small,
            }
        })
        .collect()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Altitude {
    pub zip: String,
    pub feet: f64,
    /// The household entered its own elevation (the ZIP's is that of its area's center).
    pub own: bool,
    /// Water's boiling point there, °F (USDA FSIS: just under 1 °F lower each 500 ft).
    pub boil_f: f64,
    /// At or above the elevation USDA FSIS calls high (3,000 ft).
    pub high: bool,
    pub notes: Vec<String>,
    pub sources: Vec<String>,
}

/// The household's own elevation, when entered (a ZIP area in the mountains can span thousands of feet).
pub fn own_elevation(conn: &Connection) -> Result<Option<f64>, InvError> {
    use rusqlite::OptionalExtension;
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'home_elevation_ft'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.parse().ok()))
}

pub fn set_own_elevation(conn: &Connection, feet: Option<f64>) -> Result<(), InvError> {
    match feet {
        Some(f) if !(-300.0..=15000.0).contains(&f) => Err(InvError::Invalid("Enter your elevation in feet, between -300 and 15,000.".into())),
        Some(f) => {
            conn.execute(
                "INSERT INTO household_setting (key, value, modified_at) VALUES ('home_elevation_ft', ?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
                params![f.round().to_string(), db::now_iso()],
            )?;
            Ok(())
        }
        None => {
            conn.execute("DELETE FROM household_setting WHERE key = 'home_elevation_ft'", [])?;
            Ok(())
        }
    }
}

/// What the home's elevation changes for these burners. None with no home ZIP or no elevation for it.
pub fn altitude(conn: &Connection, burners: &[Stove]) -> Result<Option<Altitude>, InvError> {
    let zip = crate::bugout::towns::home_zip(conn)?.unwrap_or_default();
    let own = own_elevation(conn)?;
    let Some(feet) = own.or_else(|| crate::location::elevation_ft(&zip)) else { return Ok(None) };
    let rule = &file().altitude;
    let boil_f = (212.0 - feet.max(0.0) / 500.0).min(212.0);
    let high = feet >= rule.high_feet;
    let mut notes = vec![];
    let mut sources = vec![rule.elevation.source.clone()];
    if high {
        notes.push(format!(
            "At about {} ft, water boils at about {:.0} °F, not 212 °F. Food that simmers (rice, beans, pasta) takes longer to cook, and turning up the flame does not help: count on more fuel for those meals than the figures here.",
            thousands(feet), boil_f
        ));
        sources.push(rule.boil.source.clone());
    } else {
        notes.push(format!("About {} ft above sea level: too low for altitude to change cooking time or fuel.", thousands(feet)));
    }
    for b in burners {
        if let Some((d, _)) = device_for(b) {
            if let (Some(max), Some(said)) = (d.max_feet, d.altitude.as_ref()) {
                if feet > max {
                    notes.push(format!("{}: \"{}\" and your home is about {} ft. It may shut itself off; keep another way to stay warm.", b.name, said.text, thousands(feet)));
                    sources.push(said.source.clone());
                }
            }
        }
    }
    sources.dedup();
    Ok(Some(Altitude { zip, own: own.is_some(), feet: feet.round(), boil_f: (boil_f * 10.0).round() / 10.0, high, notes, sources }))
}

/// Fuel products on hand: Utilities › Cooking (not stoves) and › Fuel, with a fuel type.
pub fn fuel_stock(conn: &Connection) -> Result<Vec<super::fuel::Stock>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.attributes FROM product p JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1 AND c.code = 3 AND s.name IN ('Cooking', 'Fuel') ORDER BY p.name COLLATE NOCASE",
    )?;
    let products = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for (id, name, attrs) in products {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        if is_stove(&attrs) || (attrs.get("fuel_type").is_none() && attrs.get("meals_per_canister").is_none()) {
            continue; // a stove is listed under Our stoves; a product with no fuel type is not fuel we can count
        }
        out.push((id.clone(), name, attrs, super::on_hand(conn, &id)?));
    }
    Ok(out)
}

/// Every use of a fuel in one place (author, 2026-12-08: "be sure we have place recorded to hold gasoline for
/// as many purposes as it can serve"): fuel each vehicle keeps for leaving is taken out of stock first, so the
/// stoves, heaters, lights and the generator draw on the rest; a generator, small engines and vehicles that keep
/// nothing are named under `also`. Call after fuel::summarize and before fuel::answer_all.
pub fn hold_back(conn: &Connection, t: &Table, lines: &mut [super::fuel::FuelLine]) -> Result<(), InvError> {
    use super::fuel::{amount_in, btu, fuel_row, say};
    let reserves = crate::bugout::vehicles::reserves(conn)?;
    let vehicles = crate::bugout::vehicles::vehicles(conn)?;
    // Generators (Utilities › Power) and small engines (Tools › Power tools) with a fuel type.
    let mut stmt = conn.prepare(
        "SELECT p.name, p.attributes, c.code, s.name FROM product p JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1 AND ((c.code = 3 AND s.name = 'Power') OR (c.code = 4 AND s.name = 'Power tools')) ORDER BY p.name COLLATE NOCASE",
    )?;
    let engines = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for l in lines.iter_mut() {
        let r = fuel_row(t, &serde_json::Value::Null, &l.fuel_type);
        for res in reserves.iter().filter(|x| x.fuel_type == l.fuel_type) {
            let Some(want) = amount_in(r, res.gal, "gal", &l.unit) else { continue };
            let take = want.min(l.stock.max(0.0));
            l.stock -= take;
            l.reserve += take;
            let short = if take + 1e-9 < want { format!(" (short {} {}: not enough stored)", say(want - take), l.unit) } else { String::new() };
            l.kept.push(format!("{} {} {}{short}", say(want), l.unit, res.what));
        }
        if l.reserve > 0.0 {
            l.btu = r.and_then(|r| btu(r, l.stock, &l.unit)).filter(|_| l.stock > 0.0);
            l.recount();
        }
        for (name, attrs, code) in &engines {
            let a: serde_json::Value = serde_json::from_str(attrs).unwrap_or_default();
            if a.get("fuel_type").and_then(|v| v.as_str()) != Some(l.fuel_type.as_str()) {
                continue;
            }
            let per = crate::readiness::num(&a, "fuel_per_hour_gal").filter(|g| *g > 0.0).map(|g| format!(", {} gal an hour", say(g))).unwrap_or_default();
            l.also.push(if *code == 3 {
                format!("{name} (generator{per}): runs on what is left after the stoves, heaters and lights; the Hunker-Down Test works out its hours from what must stay powered")
            } else {
                format!("{name} (small engine{per}): not counted in the days")
            });
        }
        for v in vehicles.iter().filter(|v| v.fuel_type == l.fuel_type && v.reserve_gal <= 1e-9) {
            match v.reserve.as_str() {
                "none" => l.also.push(format!("{} (vehicle): no fuel kept for leaving yet; set Fuel to keep for leaving in Bug-out › Vehicles", v.name)),
                "fill" if v.tank_gal.is_none() => l.also.push(format!("{} (vehicle): enter its tank size in Bug-out › Vehicles to keep fuel for leaving", v.name)),
                "miles" if v.mpg.is_none() => l.also.push(format!("{} (vehicle): enter its miles per gallon in Bug-out › Vehicles to keep fuel for leaving", v.name)),
                _ => {} // its tank already holds what leaving takes
            }
        }
    }
    Ok(())
}

pub fn view(conn: &Connection) -> Result<StovesView, InvError> {
    let stoves = stoves(conn)?;
    let t = table(conn)?;
    let stock = fuel_stock(conn)?;
    let (fuel, mut lines) = super::fuel::summarize(&t, &stoves, &stock);
    hold_back(conn, &t, &mut lines)?;
    let levels = level_days(&t, &stoves, &stock, conn)?;
    let fuel_choices = t.rows.iter().map(|r| (r.id.clone(), r.name.clone(), r.fuel_type.clone())).collect();
    let plan_days = crate::readiness::target_days(conn)?;
    super::fuel::answer_all(&mut lines, &fuel, &stoves, plan_days);
    let altitude = altitude(conn, &stoves)?;
    let people = household_people(conn)?;
    let engines = engines(conn)?;
    let trees = trees(&lines, &stoves, &engines);
    let meal_estimates = t.rows.iter().filter_map(|r| meal_estimate(&t, r, people).map(|e| (r.id.clone(), e))).collect();
    Ok(StovesView {
        levels,
        fuel_choices,
        plan_days,
        altitude,
        people,
        meal_estimates,
        rows: t.rows,
        sources: t.sources,
        packs: super::addons::list(conn)?,
        devices: devices().to_vec(),
        trees,
        engines,
        safety: super::safety::reference(),
        stoves,
        fuel,
        lines,
        weight_units: units_for(Some("weight")).into_iter().map(String::from).collect(),
        volume_units: units_for(Some("volume")).into_iter().map(String::from).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fuel for one meal, worked out (author, 2026-12-07): every efficiency statement gives its number;
    /// a row with a tested fuel per liter uses it; propane uses its lowest efficiency and its Btu a pound.
    #[test]
    fn works_out_the_fuel_one_meal_takes() {
        for r in rows() {
            for e in &r.efficiency {
                assert!(percent(&e.text).is_some(), "{}: no percent in {:?}", r.id, e.text);
            }
        }
        assert_eq!(percent("LPG cookstoves 51% ± 6%"), Some(51.0));
        let t = Table { rows: rows().to_vec(), sources: file().sources.clone() };
        // Isobutane: MSR's 0.5 oz a liter × 3 people = 1.5 oz.
        let e = meal_estimate(&t, t.row("isobutane").unwrap(), 3).unwrap();
        assert!((e.amount - 1.5).abs() < 1e-9 && e.unit == "oz" && e.liters == 3.0, "{e:?}");
        assert!(e.how.contains("Cascade Designs"), "{}", e.how);
        // Propane: 2 L × 396.8 Btu ÷ 0.51 ÷ 21,597 Btu a lb = 0.0721 lb = 1.15 oz.
        let e = meal_estimate(&t, t.row("propane").unwrap(), 2).unwrap();
        let want = 2.0 * BTU_TO_BOIL_A_LITER / 0.51 / 21597.0 * 16.0;
        assert!((e.amount - want).abs() < 1e-9 && e.unit == "oz", "{e:?}");
        assert!(e.how.contains("51%") && e.how.contains("Btu"), "{}", e.how);
        // Kerosene is liquid: fluid ounces.
        assert_eq!(meal_estimate(&t, t.row("kerosene").unwrap(), 1).unwrap().unit, "fl oz");
        // Nobody in the household, or no sourced figures: no guess.
        assert!(meal_estimate(&t, t.row("propane").unwrap(), 0).is_none());
        assert!(meal_estimate(&t, t.row("charcoal").unwrap(), 4).is_none());
        assert!(meal_estimate(&t, t.row("solar").unwrap(), 4).is_none());
    }

    /// Named sources only (author, 2026-12-05): every statement names a source that is listed, every
    /// listed source is used, and every fuel type a row burns is one the product form offers.
    #[test]
    fn every_figure_names_a_listed_source() {
        let f = file();
        let mut used = std::collections::BTreeSet::new();
        let tmpl = include_str!("../../../data/reference/category-templates.json");
        for r in rows() {
            let mut said: Vec<&str> = r.energy.iter().chain(&r.efficiency).chain(&r.boil).chain(&r.hazards).map(|s| s.source.as_str()).collect();
            said.extend([&r.burner, &r.bulk, &r.cold, &r.storage].into_iter().flatten().map(|s| s.source.as_str()));
            said.push(&r.indoor.source);
            said.extend(r.fill.iter().map(|s| s.source.as_str()));
            said.extend(r.per_liter.iter().map(|s| s.source.as_str()));
            said.extend(r.heat.iter().map(|h| h.source.as_str()));
            for h in &r.heat {
                assert!(["lb", "gal"].contains(&h.per.as_str()) && h.btu > 0.0, "{}: heat per {}", r.id, h.per);
                assert!(r.energy.iter().any(|e| e.source == h.source), "{}: a heat figure comes from one of the row's energy statements", r.id);
            }
            for s in said {
                assert!(f.sources.contains_key(s), "{}: source {s} is not listed", r.id);
                used.insert(s);
            }
            assert!(["standard", "lesser", "homestead"].contains(&r.group.as_str()), "{}", r.id);
            if let Some(ft) = &r.fuel_type {
                assert!(tmpl.contains(&format!("\"{ft}\"")), "{}: fuel type {ft} is not a product choice", r.id);
                assert!(r.unit_family.is_some(), "{}", r.id);
            }
            if let Some(fill) = &r.fill {
                assert!(base(&fill.unit).is_some(), "{}", r.id);
            }
        }
        // Heaters and lights: a known row, heat or light, every statement sourced, valid units.
        for d in devices() {
            assert!(row(&d.row).is_some(), "{}: row {}", d.id, d.row);
            assert!(["cook", "heat", "light"].contains(&d.purpose.as_str()), "{}", d.id);
            assert_eq!(d.max_feet.is_some(), d.altitude.is_some(), "{}: a height limit comes with its statement", d.id);
            let mut said: Vec<&str> = d.said.iter().map(|s| s.source.as_str()).collect();
            said.extend(d.indoor.iter().map(|s| s.source.as_str()));
            said.extend(d.fill.iter().map(|s| s.source.as_str()));
            said.extend(d.altitude.iter().map(|s| s.source.as_str()));
            for s in said {
                assert!(f.sources.contains_key(s), "{}: source {s} is not listed", d.id);
                used.insert(s);
            }
            for x in &d.settings {
                assert!(x.btu_per_hour.is_some() || x.fuel_per_hour.is_some(), "{}", d.id);
                assert!(x.fuel_per_hour.as_ref().is_none_or(|a| base(&a.unit).is_some()), "{}", d.id);
            }
            assert!(d.fill.as_ref().is_none_or(|x| base(&x.unit).is_some() && x.hours > 0.0), "{}", d.id);
        }
        used.insert(f.meal.source.as_str());
        used.insert(f.altitude.boil.source.as_str());
        used.insert(f.altitude.elevation.source.as_str());
        used.insert(f.btu_definition.source.as_str());
        for k in f.sources.keys() {
            assert!(used.contains(k.as_str()), "source {k} is listed but never used");
        }
        // The author's addition: survivalist and homesteader fuels are covered.
        for id in ["pellets", "corn", "dung", "coal", "gasoline", "diesel", "wood_gas", "veg_oil", "wax", "methanol", "peat", "paper"] {
            assert!(row(id).is_some(), "{id}");
        }
    }

    #[test]
    fn meals_per_container_uses_the_hungriest_matching_stove() {
        let stove = |name: &str, per: f64, unit: &str| Stove {
            id: name.into(), name: name.into(), row_id: "propane".into(), row_name: "Propane".into(), fuel_type: Some("Propane".into()),
            fuel_per_meal: Some(per), fuel_unit: Some(unit.into()), purpose: "cook".into(), ..Default::default()
        };
        // A 16.4-oz cylinder at 1.5 oz a meal: about 10.9 meals; a 2-oz-a-meal stove sets 8.2.
        let one = [stove("Camp stove", 1.5, "oz")];
        assert!((meals_per_container(&one, "Propane", 16.4, "oz").unwrap().0 - 10.933).abs() < 0.01);
        let two = [stove("Camp stove", 1.5, "oz"), stove("Grill", 2.0, "oz")];
        let (m, by) = meals_per_container(&two, "Propane", 16.4, "oz").unwrap();
        assert!((m - 8.2).abs() < 1e-9);
        assert_eq!(by, "Grill");
        // Units convert within weight; volume can't be weighed.
        assert!((meals_per_container(&one, "Propane", 1.0, "lb").unwrap().0 - 16.0 / 1.5).abs() < 1e-6);
        assert!(meals_per_container(&one, "Propane", 1.0, "gal").is_none());
        assert!(meals_per_container(&one, "Butane", 8.0, "oz").is_none());
        // The household's own count wins.
        let attrs = serde_json::json!({ "meals_per_canister": 6, "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" });
        assert_eq!(product_meals(&attrs, &one), Some(6.0));
        let attrs = serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" });
        assert!(product_meals(&attrs, &one).is_some());
    }

    /// Readiness counts cooking fuel from the household's stove when no meals per canister is entered.
    #[test]
    fn readiness_counts_meals_from_the_households_stove() {
        use crate::crypto::DbKey;
        use crate::inventory::{create_entry, LotInput, ProductInput};
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        create_entry(
            &c,
            &ProductInput {
                name: "Propane cylinder".into(),
                category_id: "ca000000-0000-4000-8000-000000000003".into(),
                subcategory_id: Some(crate::templates::subcategory_id(3, "Cooking")),
                attributes: Some(serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" })),
                ..Default::default()
            },
            Some(&LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), ..Default::default() }),
            &[],
        )
        .unwrap();
        assert_eq!(crate::readiness::compute(&c, "2026-12-05").unwrap().cooking.meals, 0.0);
        let v = view(&c).unwrap();
        assert!(v.fuel[0].how.starts_with("Add a stove that burns propane"), "{}", v.fuel[0].how);
        save(&c, None, &StoveInput { name: "Camp stove".into(), row_id: "propane".into(), fuel_per_meal: Some(1.64), fuel_unit: Some("oz".into()), notes: None, ..Default::default() }).unwrap();
        let r = crate::readiness::compute(&c, "2026-12-05").unwrap();
        assert!((r.cooking.meals - 20.0).abs() < 1e-9, "{}", r.cooking.meals);
        assert_eq!(view(&c).unwrap().fuel[0].how, "From Camp stove");
        assert!(save(&c, None, &StoveInput { name: "X".into(), row_id: "propane".into(), fuel_per_meal: Some(1.0), fuel_unit: Some("gal".into()), notes: None, ..Default::default() }).is_err());
    }

    /// Author, 2026-12-07: a stove chosen from the table on Create new entry is an Inventory product
    /// and one of Our stoves; it is never counted as fuel, and it follows the product's edits and removal.
    #[test]
    fn a_stove_product_is_one_of_our_stoves() {
        use crate::crypto::DbKey;
        use crate::inventory::{create_entry, views, LotInput, ProductInput};
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let product = |name: &str, attrs: serde_json::Value| ProductInput {
            name: name.into(),
            category_id: "ca000000-0000-4000-8000-000000000003".into(),
            subcategory_id: Some(crate::templates::subcategory_id(3, "Cooking")),
            attributes: Some(attrs),
            ..Default::default()
        };
        let lot = LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), ..Default::default() };
        let stove_attrs = serde_json::json!({ "cooking_kind": "stove", "stove_row": "propane", "fuel_type": "Propane", "fuel_per_meal": 1.64, "fuel_per_meal_unit": "oz" });
        let id = create_entry(&c, &product("Camp stove", stove_attrs.clone()), Some(&lot), &[]).unwrap();
        let s = stoves(&c).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].name.as_str(), s[0].fuel_per_meal, s[0].product_id.as_deref()), ("Camp stove", Some(1.64), Some(id.as_str())));
        // Not fuel: no cooking-fuel days and not in Cooking fuel on hand.
        assert!(view(&c).unwrap().fuel.is_empty());
        assert_eq!(crate::readiness::compute(&c, "2026-12-07").unwrap().cooking.days, None);
        // Its fuel now counts by this stove.
        create_entry(&c, &product("Propane cylinder", serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" })), Some(&lot), &[]).unwrap();
        assert!((crate::readiness::compute(&c, "2026-12-07").unwrap().cooking.meals - 10.0).abs() < 1e-9);
        // A unit the fuel isn't measured in is dropped, not saved.
        let mut odd = stove_attrs.clone();
        odd["fuel_per_meal_unit"] = "gal".into();
        views::update_product(&c, &id, &product("Big stove", odd)).unwrap();
        let s = stoves(&c).unwrap();
        assert_eq!((s.len(), s[0].name.as_str(), s[0].fuel_per_meal), (1, "Big stove", None));
        // No longer a stove, then back, then removed with the product.
        views::update_product(&c, &id, &product("Big stove", serde_json::json!({}))).unwrap();
        assert!(stoves(&c).unwrap().is_empty());
        views::update_product(&c, &id, &product("Big stove", stove_attrs)).unwrap();
        assert_eq!(stoves(&c).unwrap().len(), 1);
        views::delete_product(&c, &id).unwrap();
        assert!(stoves(&c).unwrap().is_empty());
    }

    /// Author, 2026-12-07: "My Propane Fueled Stove I think shows up but not my propane fueled heater in
    /// the readiness module." A fuel-burning heater kept under Utilities › Heating and cooling is one of
    /// Our heaters, and Readiness counts its days; until its fuel type is chosen, Readiness names it.
    #[test]
    fn a_heater_product_is_one_of_our_heaters() {
        use crate::crypto::DbKey;
        use crate::inventory::{create_entry, views, LotInput, ProductInput};
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let product = |name: &str, sub: &str, attrs: serde_json::Value| ProductInput {
            name: name.into(),
            category_id: "ca000000-0000-4000-8000-000000000003".into(),
            subcategory_id: Some(crate::templates::subcategory_id(3, sub)),
            attributes: Some(attrs),
            ..Default::default()
        };
        let lot = LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), ..Default::default() };
        // Entered the old way: Output and Burns fuel, no fuel type. Not counted, and Readiness says why.
        let id = create_entry(&c, &product("Buddy heater", "Heating and cooling", serde_json::json!({ "burns_fuel": true, "btu_per_hour": 4000 })), Some(&lot), &[]).unwrap();
        assert!(stoves(&c).unwrap().is_empty());
        let r = crate::readiness::compute(&c, "2026-12-08").unwrap();
        assert_eq!(r.cooking.heating_days, None);
        let note = r.cooking.heating_note.unwrap();
        assert!(note.starts_with("Buddy heater is in Inventory but not counted"), "{note}");
        // Fuel type and hours a day chosen: one of Our heaters, and with propane on hand, days of heat.
        let heater = serde_json::json!({ "burns_fuel": true, "btu_per_hour": 4000, "fuel_type": "Propane", "hours_per_day": 4 });
        views::update_product(&c, &id, &product("Buddy heater", "Heating and cooling", heater)).unwrap();
        let s = stoves(&c).unwrap();
        assert_eq!((s.len(), s[0].purpose.as_str(), s[0].btu_per_hour, s[0].hours_per_day), (1, "heat", Some(4000.0), Some(4.0)));
        create_entry(&c, &product("Propane cylinder", "Fuel", serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" })), Some(&LotInput { quantity: 6.0, ..lot.clone() }), &[]).unwrap();
        let r = crate::readiness::compute(&c, "2026-12-08").unwrap();
        // Six cylinders, about 132,800 Btu; 4 h × 4,000 Btu = 16,000 Btu a day: about 8.3 days.
        let d = r.cooking.heating_days.unwrap();
        assert!((d - 8.3).abs() < 0.1, "{d}");
        assert_eq!(r.cooking.heating_note, None);
        // The Hunker-Down Test counts the same heat, at the heater's own 4 hours a day: about 8.3 days.
        let (inp, _) = crate::testrun::gather(&c, "2026-12-08").unwrap();
        assert!((inp.heat_days - 8.3).abs() < 0.1 && inp.heater_fuel_hours == 0.0, "{} {}", inp.heat_days, inp.heater_fuel_hours);
        // One calculation, not two (author's hand-test, 2026-12-09): the Test's days are Readiness's days.
        assert_eq!(Some(inp.heat_days), r.cooking.heating_days);
        assert!(inp.heat_parts[0].starts_with("Propane: ") && inp.heat_parts[0].contains("with Buddy heater 4 h a day"), "{:?}", inp.heat_parts);
        // An electric heater (burns no fuel) is not a burner; removing the product removes the heater.
        views::update_product(&c, &id, &product("Buddy heater", "Heating and cooling", serde_json::json!({ "burns_fuel": false, "fuel_type": "Propane" }))).unwrap();
        assert!(stoves(&c).unwrap().is_empty());
    }

    /// The simpler fuel (author, 2026-12-08: "Lets go with what you said"): a burner picked from the list needs only
    /// its hours a day; one not picked counts as a typical one of its fuel; each fuel gets one sentence against the
    /// days the household plans for; a cooked meal takes its fuel; the ZIP gives the elevation.
    #[test]
    fn a_burner_from_the_list_needs_only_its_hours_and_each_fuel_gets_one_answer() {
        use crate::crypto::DbKey;
        use crate::inventory::{create_entry, LotInput, ProductInput};
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let product = |name: &str, sub: &str, attrs: serde_json::Value| ProductInput {
            name: name.into(),
            category_id: "ca000000-0000-4000-8000-000000000003".into(),
            subcategory_id: Some(crate::templates::subcategory_id(3, sub)),
            attributes: Some(attrs),
            ..Default::default()
        };
        let lot = |n: f64| LotInput { quantity: n, acquired_on: "2026-11-01".into(), ..Default::default() };
        // A Big Buddy picked from the list, on Medium, 8 hours a day: no fuel type, no Btu, no burn rate typed.
        create_entry(&c, &product("Big Buddy", "Heating and cooling", serde_json::json!({ "burner_device": "mrheater_big_buddy", "burner_setting": "Medium", "hours_per_day": 8 })), Some(&lot(1.0)), &[]).unwrap();
        // A kerosene lantern with only its fuel type: counted as a typical one (the Dietz #80, 31 fl oz in 27 hours).
        create_entry(&c, &product("Lantern", "Lighting", serde_json::json!({ "burns_fuel": true, "fuel_type": "Kerosene", "hours_per_day": 5 })), Some(&lot(1.0)), &[]).unwrap();
        let s = stoves(&c).unwrap();
        let heater = s.iter().find(|x| x.name == "Big Buddy").unwrap();
        assert_eq!((heater.fuel_type.as_deref(), heater.btu_per_hour, heater.setting.as_deref()), (Some("Propane"), Some(9000.0), Some("Medium")));
        assert!(heater.rate_from.as_deref().unwrap().contains("from the list of common burners"), "{:?}", heater.rate_from);
        let lantern = s.iter().find(|x| x.name == "Lantern").unwrap();
        assert_eq!((lantern.fuel_per_hour, lantern.fuel_unit.as_deref()), (Some(1.148), Some("fl oz")));
        assert!(lantern.rate_from.as_deref().unwrap().starts_with("Counted as a typical one, Kerosene hurricane lantern"), "{:?}", lantern.rate_from);

        // Two 20-lb tanks: 40 lb of propane at 21,597 Btu a lb (the table) = 863,880 Btu; 9,000 × 8 = 72,000 a day: 12 days.
        create_entry(&c, &product("Propane tank", "Fuel", serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 20, "fuel_amount_unit": "lb" })), Some(&lot(2.0)), &[]).unwrap();
        let v = view(&c).unwrap();
        let l = v.lines.iter().find(|l| l.fuel_type == "Propane").unwrap();
        let days = l.days.unwrap();
        assert!((days - 863_880.0 / 72_000.0).abs() < 0.2, "{days}");
        // The household plans for its Readiness goal; short of it, the answer names the tanks to buy.
        let a = l.answer.as_deref().unwrap();
        assert_eq!(v.plan_days, crate::readiness::target_days(&c).unwrap());
        assert!(a.starts_with("2 × Propane tank (40 lb) lasts 12 days: heating with Big Buddy, 8 hours a day ("), "{a}");
        if v.plan_days > 12 {
            assert!(a.contains("days short") && a.contains("more × Propane tank"), "{a}");
        } else {
            assert!(a.contains("to spare"), "{a}");
        }
        // Readiness says the same sentence.
        let r = crate::readiness::compute(&c, "2026-12-08").unwrap();
        assert!(r.cooking.answers.iter().any(|x| x == a), "{:?}", r.cooking.answers);

        // Elevation from the ZIP: Des Moines is low; downtown Denver is high, where water boils near 201.6 °F.
        assert!((crate::location::elevation_ft("50309").unwrap() - 801.0).abs() < 50.0);
        crate::bugout::towns::set_home_zip(&c, "50309").unwrap();
        let alt = view(&c).unwrap().altitude.unwrap();
        assert!(!alt.high && alt.notes[0].contains("too low for altitude"), "{:?}", alt.notes);
        crate::bugout::towns::set_home_zip(&c, "80202").unwrap();
        let alt = view(&c).unwrap().altitude.unwrap();
        assert!(alt.high && (alt.boil_f - (212.0 - alt.feet / 500.0)).abs() < 0.1 && alt.notes[0].contains("takes longer"), "{alt:?}");
        // The household's own figure wins; above 7,000 ft the Buddy's maker's limit is named.
        set_own_elevation(&c, Some(8000.0)).unwrap();
        create_entry(&c, &product("Buddy", "Heating and cooling", serde_json::json!({ "burner_device": "mrheater_buddy", "hours_per_day": 4 })), Some(&lot(1.0)), &[]).unwrap();
        let alt = view(&c).unwrap().altitude.unwrap();
        assert!(alt.own && alt.feet == 8000.0 && alt.notes.iter().any(|n| n.starts_with("Buddy: \"Not designed for use above an altitude of 7,000 ft\"")), "{alt:?}");
        assert!(set_own_elevation(&c, Some(40000.0)).is_err());
        set_own_elevation(&c, None).unwrap();
        assert!(!view(&c).unwrap().altitude.unwrap().own);
    }

    /// Gasoline serves many uses (author, 2026-12-08): fuel each vehicle keeps for leaving is held back, the
    /// lantern draws on the rest, and the generator, the chainsaw and a vehicle with nothing kept are named.
    #[test]
    fn fuel_kept_for_leaving_is_held_back_and_every_use_is_named() {
        use crate::bugout::vehicles::{add_vehicle, VehicleInput};
        use crate::crypto::DbKey;
        use crate::inventory::{create_entry, LotInput, ProductInput};
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let product = |name: &str, code: u8, sub: &str, attrs: serde_json::Value| ProductInput {
            name: name.into(),
            category_id: format!("ca000000-0000-4000-8000-00000000000{code}"),
            subcategory_id: Some(crate::templates::subcategory_id(code as i64, sub)),
            attributes: Some(attrs),
            ..Default::default()
        };
        let lot = |n: f64| LotInput { quantity: n, acquired_on: "2026-11-01".into(), ..Default::default() };
        // Three 5-gallon cans: 15 gal.
        create_entry(&c, &product("Gas can", 3, "Fuel", serde_json::json!({ "fuel_type": "Gasoline", "fuel_amount": 5, "fuel_amount_unit": "gal" })), Some(&lot(3.0)), &[]).unwrap();
        create_entry(&c, &product("Generator", 3, "Power", serde_json::json!({ "fuel_type": "Gasoline", "fuel_per_hour_gal": 0.75, "output_watts": 3000 })), Some(&lot(1.0)), &[]).unwrap();
        create_entry(&c, &product("Chainsaw", 4, "Power tools", serde_json::json!({ "fuel_type": "Gasoline" })), Some(&lot(1.0)), &[]).unwrap();
        // The car keeps enough to fill its 16-gal tank from half full: 8 gal. The truck keeps nothing.
        add_vehicle(&c, "Car", &VehicleInput { mpg: Some(30.0), tank_gal: Some(16.0), fill: Some(0.5), reserve: Some("fill".into()), ..Default::default() }).unwrap();
        add_vehicle(&c, "Truck", &VehicleInput { mpg: Some(18.0), tank_gal: Some(20.0), ..Default::default() }).unwrap();

        let v = view(&c).unwrap();
        let l = v.lines.iter().find(|l| l.fuel_type == "Gasoline").unwrap();
        assert_eq!((l.reserve, l.stock), (8.0, 7.0));
        assert_eq!(l.kept, ["8 gal kept to fill the Car to leave (about 480 miles with what is in the tank)"]);
        assert_eq!(l.also.len(), 3, "{:?}", l.also);
        assert!(l.also[0].starts_with("Chainsaw (small engine)") && l.also[1].starts_with("Generator (generator, 0.75 gal an hour)") && l.also[2].starts_with("Truck (vehicle): no fuel kept"), "{:?}", l.also);
        assert!(l.answer.as_deref().unwrap().contains("(15 gal: 8 kept for leaving, 7 for everyday use)"), "{:?}", l.answer);

        add_vehicle(&c, "Van", &VehicleInput { mpg: Some(20.0), tank_gal: Some(10.0), fill: Some(0.5), reserve: Some("miles".into()), reserve_miles: Some(300.0), ..Default::default() }).unwrap();
        let l = view(&c).unwrap().lines.into_iter().find(|l| l.fuel_type == "Gasoline").unwrap();
        // Van: 300 ÷ 20 = 15 gal, less 5 in the tank = 10; only 7 left after the car: short 3.
        assert_eq!((l.reserve, l.stock), (15.0, 0.0));
        assert!(l.kept[1].contains("short 3 gal"), "{:?}", l.kept);
        // A choice that is not one of the three is refused; miles need a number.
        assert!(add_vehicle(&c, "Bike", &VehicleInput { reserve: Some("half".into()), ..Default::default() }).is_err());
        assert!(add_vehicle(&c, "Bus", &VehicleInput { reserve: Some("miles".into()), ..Default::default() }).is_err());
    }
}

#[cfg(test)]
mod fuel_and_heating_tests {
    use super::*;
    use crate::crypto::DbKey;

    fn open() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        (dir, c)
    }

    /// Author, 2026-12-10: burners "land on in the Inventory>Products section"; an unsafe combination is refused,
    /// and saved only with the risk acknowledged; the red verdict stays with it.
    #[test]
    fn a_burner_added_here_is_a_product_and_unsafe_ones_are_refused() {
        let (_d, c) = open();
        let heater = StoveInput { name: "Buddy heater".into(), row_id: "propane".into(), purpose: Some("heat".into()), device_id: Some("mrheater_buddy".into()), setting: Some("Low".into()), hours_per_day: Some(4.0), place: Some("indoors".into()), ..Default::default() };
        let pid = add_as_product(&c, &heater, "2026-12-10").unwrap();
        let s = stoves(&c).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].product_id.as_deref(), s[0].place.as_deref(), s[0].safety.level.as_str()), (Some(pid.as_str()), Some("indoors"), "caution"));
        assert_eq!(on_hand_count(&c, &pid), 1.0);
        // A charcoal grill indoors: refused, and nothing saved.
        let grill = StoveInput { name: "Grill".into(), row_id: "charcoal".into(), purpose: Some("cook".into()), place: Some("indoors".into()), ..Default::default() };
        let e = add_as_product(&c, &grill, "2026-12-10").unwrap_err().to_string();
        assert!(e.starts_with(super::super::safety::REFUSED), "{e}");
        assert_eq!(stoves(&c).unwrap().len(), 1);
        // Acknowledged twice on the screen: saved, with the date and the red verdict.
        add_as_product(&c, &StoveInput { accept_risk: true, ..grill.clone() }, "2026-12-10").unwrap();
        let g = stoves(&c).unwrap().into_iter().find(|s| s.name == "Grill").unwrap();
        assert!(g.risk_accepted_at.is_some() && g.safety.level == "unsafe");
        // Changing the product to outdoors: safe, and the acknowledgment is cleared.
        let gp = g.product_id.unwrap();
        let mut attrs: serde_json::Value = c.query_row("SELECT attributes FROM product WHERE id = ?1", [&gp], |r| r.get::<_, String>(0)).map(|a| serde_json::from_str(&a).unwrap()).unwrap();
        attrs["burner_where"] = serde_json::json!("outdoors");
        sync_product(&c, &gp, "Grill", Some(&attrs)).unwrap();
        let g = stoves(&c).unwrap().into_iter().find(|s| s.name == "Grill").unwrap();
        assert!(g.risk_accepted_at.is_none() && g.safety.level == "caution", "{:?}", g.safety);
        // Back indoors from the product page: the acknowledgment was given for exactly this combination, so it
        // holds (the red verdict shows wherever it is counted); a combination not acknowledged is refused again.
        attrs["burner_where"] = serde_json::json!("indoors");
        sync_product(&c, &gp, "Grill", Some(&attrs)).unwrap();
        attrs["burner_where"] = serde_json::json!("vented");
        let e = sync_product(&c, &gp, "Grill", Some(&attrs)).unwrap_err().to_string();
        assert!(e.starts_with(super::super::safety::REFUSED), "{e}");
    }

    /// Author, 2026-12-13: "Medium is the middle ground between low and high"; Low and High are the maker's.
    #[test]
    fn medium_is_the_middle_of_low_and_high() {
        let buddy = devices().iter().find(|d| d.id == "mrheater_buddy").unwrap();
        let lv = levels(buddy);
        assert_eq!(lv.iter().map(|(x, e)| (x.name.as_str(), *e)).collect::<Vec<_>>(), vec![("Low", false), ("Medium", true), ("High", false)]);
        assert_eq!(lv[1].0.btu_per_hour, Some(6500.0));
        assert!((lv[1].0.fuel_per_hour.as_ref().unwrap().amount - 0.0715).abs() < 1e-9);
        // A maker's own Medium is kept as theirs.
        let big = devices().iter().find(|d| d.id == "mrheater_big_buddy").unwrap();
        assert_eq!(levels(big)[1], (Setting { name: "Medium".into(), btu_per_hour: Some(9000.0), fuel_per_hour: None }, false));
        // One setting: no Low, Medium and High.
        assert!(levels(devices().iter().find(|d| d.id == "mrheater_little_buddy").unwrap()).is_empty());
        assert_eq!(setting_of(buddy, Some("Medium")).unwrap().btu_per_hour, Some(6500.0));
    }

    /// 3. Stock and Use (author, 2026-12-13): a burner added on 2. Burners waits, stored; combining it with its fuel,
    /// where it runs and a setting is checked as on adding, and the days at Low, Medium and High are shown.
    #[test]
    fn stock_and_use_combines_a_burner_with_its_fuel() {
        let (_d, c) = open();
        let heater = StoveInput { name: "Buddy heater".into(), row_id: "propane".into(), purpose: Some("heat".into()), device_id: Some("mrheater_buddy".into()), hours_per_day: Some(4.0), start_stored: true, ..Default::default() };
        add_as_product(&c, &heater, "2026-12-13").unwrap();
        let s = stoves(&c).unwrap().remove(0);
        assert!(s.stored && s.place.is_none());
        // Its maker lists propane only.
        let e = set_combo(&c, &s.id, "kerosene", Some("indoors"), None, false).unwrap_err().to_string();
        assert!(e.contains("burns propane only"), "{e}");
        // A setting it doesn't have.
        assert!(set_combo(&c, &s.id, "propane", Some("indoors"), Some("Turbo"), false).is_err());
        let v = set_combo(&c, &s.id, "propane", Some("indoors"), Some("Medium"), false).unwrap();
        assert_eq!(v.level, "caution");
        set_use(&c, &s.id, false, None, Some(4.0)).unwrap();
        let s = stoves(&c).unwrap().remove(0);
        assert_eq!((s.place.as_deref(), s.setting.as_deref(), s.fuel_per_hour, s.fuel_unit.as_deref()), (Some("indoors"), Some("Medium"), Some(0.0715), Some("gal")));
        assert!(s.rate_from.as_deref().unwrap().contains("the middle of low and high"), "{:?}", s.rate_from);
        // The product page keeps the same combination.
        let pid = s.product_id.clone().unwrap();
        let a: serde_json::Value = c.query_row("SELECT attributes FROM product WHERE id = ?1", [&pid], |r| r.get::<_, String>(0)).map(|a| serde_json::from_str(&a).unwrap()).unwrap();
        assert_eq!((a["burner_where"].as_str(), a["burner_setting"].as_str()), (Some("indoors"), Some("Medium")));
        sync_product(&c, &pid, "Buddy heater", Some(&a)).unwrap();
        assert_eq!(stoves(&c).unwrap()[0].setting.as_deref(), Some("Medium"));
        // A charcoal grill combined indoors: refused; acknowledged twice, kept in red.
        let grill = StoveInput { name: "Grill".into(), row_id: "charcoal".into(), purpose: Some("cook".into()), start_stored: true, ..Default::default() };
        add_as_product(&c, &grill, "2026-12-13").unwrap();
        let g = stoves(&c).unwrap().into_iter().find(|s| s.name == "Grill").unwrap();
        let e = set_combo(&c, &g.id, "charcoal", Some("indoors"), None, false).unwrap_err().to_string();
        assert!(e.starts_with(super::super::safety::REFUSED), "{e}");
        set_combo(&c, &g.id, "charcoal", Some("indoors"), None, true).unwrap();
        let g = stoves(&c).unwrap().into_iter().find(|s| s.name == "Grill").unwrap();
        assert!(g.risk_accepted_at.is_some() && g.safety.level == "unsafe");
        // Days at each setting: Low lasts longest. A 20 lb tank of propane.
        let t = table(&c).unwrap();
        let stock = vec![("p".to_string(), "Tank".to_string(), serde_json::json!({"fuel_type": "Propane", "fuel_amount": 20.0, "fuel_amount_unit": "lb"}), 1.0)];
        let burners = stoves(&c).unwrap();
        let lv = level_days(&t, &burners, &stock, &c).unwrap();
        let h = &lv[&burners.iter().find(|s| s.name == "Buddy heater").unwrap().id];
        assert_eq!(h.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["Low", "Medium", "High"]);
        let d: Vec<f64> = h.iter().map(|x| x.days.unwrap()).collect();
        assert!(d[0] > d[1] && d[1] > d[2], "{d:?}");
        assert!(h[1].estimate && !h[0].estimate);
    }

    /// Meals › 2. Burner (author, 2026-12-13): the fuel a meal's minutes on the flame take, and its heat.
    #[test]
    fn a_meals_cooking_takes_minutes_times_the_rate() {
        let (_d, c) = open();
        // Coleman Classic, both burners on high: 16.4 oz an hour, so 30 minutes take 8.2 oz.
        let stove = StoveInput { name: "Camp stove".into(), row_id: "propane".into(), purpose: Some("cook".into()), device_id: Some("coleman_classic".into()), ..Default::default() };
        add_as_product(&c, &stove, "2026-12-13").unwrap();
        let s = stoves(&c).unwrap().remove(0);
        let f = cook_fuel(&c, &s.id, 30.0).unwrap();
        assert_eq!((f.amount, f.unit.as_deref()), (Some(8.2), Some("oz")), "{f:?}");
        assert!(f.btu.unwrap() > 10_000.0 && f.how.contains("Coleman"), "{f:?}");
        assert!(cook_fuel(&c, &s.id, 0.0).is_err());
        assert!(cook_fuel(&c, "nope", 10.0).is_err());
    }

    /// 1. Fuel (author, 2026-12-13): fuel added on Fuel & Heating is an Inventory product, counted as fuel.
    #[test]
    fn fuel_added_here_is_an_inventory_product() {
        let (_d, c) = open();
        let f = FuelInput { name: "1-lb propane cylinder".into(), fuel_type: "Propane".into(), amount: 16.4, unit: "oz".into(), containers: 6.0, location_id: None };
        let id = add_fuel(&c, &f, "2026-12-13").unwrap();
        assert_eq!(on_hand_count(&c, &id), 6.0);
        let stock = fuel_stock(&c).unwrap();
        assert!(stock.iter().any(|s| s.0 == id && s.2["fuel_type"] == "Propane" && s.2["fuel_amount"] == 16.4), "{stock:?}");
        // Propane is weighed, not poured.
        assert!(add_fuel(&c, &FuelInput { unit: "gal".into(), ..f.clone() }, "2026-12-13").unwrap_err().to_string().contains("Measure propane in"));
        assert!(add_fuel(&c, &FuelInput { containers: 0.0, ..f.clone() }, "2026-12-13").is_err());
    }

    fn on_hand_count(c: &Connection, id: &str) -> f64 {
        super::super::on_hand(c, id).unwrap()
    }

    /// The tree for gasoline: burner optional, vehicles, generator, small engines; the order with and without
    /// "Protect the fuel for leaving" (author, 2026-12-10: generator after the leaving reserve, small engines first to go).
    #[test]
    fn gasoline_tree_orders_its_uses() {
        let lines = vec![];
        let engines = vec![
            Engine { name: "Generator".into(), kind: "generator".into(), fuel_type: Some("Gasoline".into()), product_id: None, per_hour_gal: Some(0.75), reserve_gal: 0.0, safety: Default::default() },
            Engine { name: "Chainsaw".into(), kind: "engine".into(), fuel_type: Some("Gasoline".into()), product_id: None, per_hour_gal: None, reserve_gal: 0.0, safety: Default::default() },
            Engine { name: "Truck".into(), kind: "vehicle".into(), fuel_type: Some("Gasoline".into()), product_id: None, per_hour_gal: None, reserve_gal: 10.0, safety: Default::default() },
        ];
        let t = trees(&lines, &[], &engines);
        assert_eq!(t.len(), 1);
        let t = &t[0];
        assert!(t.burners.is_empty() && t.vehicles[0].contains("10 gal kept for leaving") && t.generators[0].contains("0.75 gal an hour"));
        assert!(t.protected[0].starts_with("Fuel kept for leaving") && t.protected[1].starts_with("The generator") && t.protected[2].starts_with("Small engines (Chainsaw)"));
        assert!(t.unprotected[0].starts_with("The generator") && t.unprotected[1].starts_with("The vehicles' fuel for leaving") && t.unprotected[2].starts_with("Small engines"));
    }
}
