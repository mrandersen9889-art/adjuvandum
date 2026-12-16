//! Batch C (2026-11-24): medicines and supplements, each for one person or
//! shared (the household cabinet), with dose, times, prescriber, pharmacy,
//! refills and notes; days of supply from the stock on hand; and a dosing
//! reference for infants, children and teens (data/reference/dosing.json).
//!
//! The household's rules: a PRESCRIPTION under 7 days of supply is critical
//! (refills take time); 7 to 30 days, or a refill date within 7 days, is a
//! caution. Supplements and other non-prescription medicines are never more
//! than a caution.
//!
//! Dosing: only published figures (American Academy of Pediatrics tables,
//! WHO, the FDA label). Where no source gives a dose for an age, the app says
//! so and gives none; it never scales an adult dose down (Clark's and Young's
//! rules are shown only as history).

#[cfg(test)]
mod tests;

use crate::db::{self, now_iso};
use crate::inventory::{self, parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Under this many days of a prescription is critical.
pub const RX_CRITICAL_DAYS: f64 = 7.0;
/// Up to this many days is a caution.
pub const CAUTION_DAYS: f64 = 30.0;
/// A refill date within this many days is a caution.
pub const REFILL_SOON_DAYS: i64 = 7;

pub const TIMES: [&str; 4] = ["morning", "noon", "evening", "bedtime"];

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct MedInput {
    pub product_id: String,
    /// None = shared (the household cabinet).
    pub person_id: Option<String>,
    pub dose: Option<f64>,
    pub dose_unit: Option<String>,
    pub times: Vec<String>,
    pub as_needed: bool,
    pub purpose: Option<String>,
    pub start_on: Option<String>,
    pub stop_on: Option<String>,
    pub prescriber: Option<String>,
    pub pharmacy: Option<String>,
    pub rx_number: Option<String>,
    pub refills_left: Option<i64>,
    pub next_refill: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MedPlan {
    pub id: String,
    pub product_id: String,
    pub product: String,
    pub person_id: Option<String>,
    /// "Shared" for the household cabinet.
    pub person: String,
    /// "prescription", "otc", "supplement", "herb" or "other".
    pub kind: String,
    pub strength: Option<String>,
    pub active_ingredient: Option<String>,
    pub dose: Option<f64>,
    pub dose_unit: Option<String>,
    pub times: Vec<String>,
    pub as_needed: bool,
    pub purpose: Option<String>,
    pub start_on: Option<String>,
    pub stop_on: Option<String>,
    pub prescriber: Option<String>,
    pub pharmacy: Option<String>,
    pub rx_number: Option<String>,
    pub refills_left: Option<i64>,
    pub next_refill: Option<String>,
    pub notes: Option<String>,
    /// Taken now (started, not stopped).
    pub active: bool,
    /// How many package units (tablets, mL...) one dose uses: a 100 mg dose
    /// of a 200 mg tablet is 0.5. None when it cannot be worked out.
    pub units_per_dose: Option<f64>,
    /// Package units a day (None when as needed, not set, or not convertible).
    pub per_day: Option<f64>,
    /// On hand in package units (packages x units per package).
    pub on_hand: f64,
    /// Days left, sharing the stock with everyone else on the same product.
    pub days_left: Option<f64>,
    /// "critical", "caution", "ok" or "unknown".
    pub status: String,
    pub status_note: String,
}

fn kind_of(sub: Option<&str>) -> &'static str {
    match sub {
        Some("Prescription medications") => "prescription",
        Some("Over-the-counter medications") => "otc",
        Some("Supplements") => "supplement",
        Some("Herbs and teas") => "herb",
        _ => "other",
    }
}

fn check(conn: &Connection, m: &MedInput) -> Result<(), InvError> {
    let cat: Option<i64> = conn
        .query_row("SELECT c.code FROM product p JOIN category c ON c.id = p.category_id WHERE p.id = ?1 AND p.deleted = 0", [&m.product_id], |r| r.get(0))
        .optional()?;
    match cat {
        None => return Err(bad("That product no longer exists.")),
        Some(c) if c != 2 && c != 7 => return Err(bad("Choose a medicine or supplement (Medicine, or Baby and Child).")),
        _ => {}
    }
    if let Some(p) = &m.person_id {
        let ok: i64 = conn.query_row("SELECT COUNT(*) FROM person WHERE id = ?1 AND deleted = 0", [p], |r| r.get(0))?;
        if ok == 0 {
            return Err(bad("That person no longer exists."));
        }
    }
    if m.dose.is_some_and(|d| !(d > 0.0)) {
        return Err(bad("A dose must be more than zero."));
    }
    if let Some(t) = m.times.iter().find(|t| !TIMES.contains(&t.as_str())) {
        return Err(bad(&format!("\"{t}\" is not a time of day (morning, noon, evening or bedtime).")));
    }
    for d in [&m.start_on, &m.stop_on, &m.next_refill].into_iter().flatten() {
        parse_date(d)?;
    }
    if let (Some(a), Some(b)) = (&m.start_on, &m.stop_on) {
        if b < a {
            return Err(bad("The stop date is before the start date."));
        }
    }
    if m.refills_left.is_some_and(|r| r < 0) {
        return Err(bad("Refills left cannot be below zero."));
    }
    Ok(())
}

pub fn save_med(conn: &Connection, id: Option<&str>, m: &MedInput) -> Result<String, InvError> {
    check(conn, m)?;
    let times: Vec<&str> = TIMES.iter().copied().filter(|t| m.times.iter().any(|x| x == t)).collect();
    let times = serde_json::to_string(&times).unwrap_or_else(|_| "[]".into());
    let now = now_iso();
    let id = match id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE med_plan SET product_id=?2, person_id=?3, dose=?4, dose_unit=?5, times=?6, as_needed=?7, purpose=?8, start_on=?9, stop_on=?10,
                   prescriber=?11, pharmacy=?12, rx_number=?13, refills_left=?14, next_refill=?15, notes=?16, modified_at=?17 WHERE id=?1 AND deleted=0",
                params![
                    id, m.product_id, m.person_id, m.dose, clean(&m.dose_unit), times, m.as_needed, clean(&m.purpose), clean(&m.start_on), clean(&m.stop_on),
                    clean(&m.prescriber), clean(&m.pharmacy), clean(&m.rx_number), m.refills_left, clean(&m.next_refill), clean(&m.notes), now
                ],
            )?;
            if n == 0 {
                return Err(bad("That medicine record no longer exists."));
            }
            id.to_string()
        }
        None => {
            let id = db::new_id();
            conn.execute(
                "INSERT INTO med_plan (id, product_id, person_id, dose, dose_unit, times, as_needed, purpose, start_on, stop_on, prescriber, pharmacy,
                   rx_number, refills_left, next_refill, notes, created_at, modified_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?17)",
                params![
                    id, m.product_id, m.person_id, m.dose, clean(&m.dose_unit), times, m.as_needed, clean(&m.purpose), clean(&m.start_on), clean(&m.stop_on),
                    clean(&m.prescriber), clean(&m.pharmacy), clean(&m.rx_number), m.refills_left, clean(&m.next_refill), clean(&m.notes), now
                ],
            )?;
            id
        }
    };
    db::log_change(conn, "med_plan", Some(&id), "saved", "Medicine or supplement for a person")?;
    Ok(id)
}

pub fn delete_med(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE med_plan SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "med_plan", Some(id), "deleted", "Medicine record removed")?;
    Ok(())
}

const COUNT_WORDS: &[&str] = &[
    "tablet", "tab", "capsule", "cap", "pill", "caplet", "softgel", "gummy", "gummies", "chewable", "lozenge", "puff", "spray", "drop",
    "patch", "each", "unit", "packet", "sachet", "scoop", "piece", "dose", "suppository", "injection", "pen", "vial",
];

/// A mass in mg, or a volume in mL, or international units: (kind, factor).
fn measure(unit: &str) -> Option<(&'static str, f64)> {
    match unit.trim().trim_end_matches('.').to_lowercase().as_str() {
        "mcg" | "µg" | "ug" | "microgram" | "micrograms" => Some(("mass", 0.001)),
        "mg" | "milligram" | "milligrams" => Some(("mass", 1.0)),
        "g" | "gram" | "grams" => Some(("mass", 1000.0)),
        "ml" | "milliliter" | "milliliters" | "cc" => Some(("volume", 1.0)),
        "tsp" | "teaspoon" | "teaspoons" => Some(("volume", 5.0)),
        "iu" | "units iu" => Some(("iu", 1.0)),
        _ => None,
    }
}

/// Reads a strength like "200 mg", "160 mg/5 mL", "160 mg per 5 mL" or
/// "1,000 IU": the amount and its measure, and the volume it is in, if any.
fn parse_strength(s: &str) -> Option<(f64, (&'static str, f64), Option<f64>)> {
    let s = s.replace(',', "").to_lowercase();
    let mut parts = s.splitn(2, |c| c == '/').collect::<Vec<_>>();
    if parts.len() == 1 {
        if let Some(i) = s.find(" per ") {
            parts = vec![&s[..i], &s[i + 5..]];
        }
    }
    let num_unit = |t: &str| -> Option<(f64, String)> {
        let t = t.trim();
        let end = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
        let n: f64 = if end == 0 { 1.0 } else { t[..end].parse().ok()? };
        Some((n, t[end..].trim().split_whitespace().next().unwrap_or("").to_string()))
    };
    let (amount, unit) = num_unit(parts[0])?;
    let m = measure(&unit)?;
    let per = match parts.get(1) {
        Some(p) => {
            let (n, u) = num_unit(p)?;
            match measure(&u) {
                Some(("volume", f)) => Some(n * f),
                _ => None,
            }
        }
        None => None,
    };
    (amount > 0.0).then_some((amount, m, per))
}

/// How many package units one dose uses. A dose in tablets (or no unit) is
/// itself; a dose in mg is divided by the strength; a liquid dose in mL is
/// counted in mL. None when the units cannot be matched.
pub fn units_per_dose(dose: f64, dose_unit: Option<&str>, strength: Option<&str>) -> Option<f64> {
    let unit = dose_unit.map(str::trim).filter(|u| !u.is_empty());
    let Some(unit) = unit else { return Some(dose) };
    let low = unit.to_lowercase();
    let singular = low.trim_end_matches('s');
    if COUNT_WORDS.contains(&low.as_str()) || COUNT_WORDS.contains(&singular) {
        return Some(dose);
    }
    let (kind, f) = measure(unit)?;
    let strength = strength.and_then(parse_strength);
    match (kind, strength) {
        // A liquid: the package is counted in mL.
        ("volume", _) => Some(dose * f),
        (k, Some((amount, (sk, sf), per))) if k == sk => {
            let doses = dose * f / (amount * sf);
            Some(match per {
                Some(ml) => doses * ml,
                None => doses,
            })
        }
        _ => None,
    }
}

fn days_text(d: f64) -> String {
    let d = (d * 10.0).floor() / 10.0;
    if d.fract() == 0.0 { format!("{d:.0}") } else { format!("{d:.1}") }
}

/// Every medicine and supplement record, people in household order and the
/// shared cabinet last, with days of supply and the household's status.
/// Units a week taken of one product on its active, scheduled dose plans (not as-needed), in the
/// product's inner units (tablets); None when no plan sets a countable dose.
pub fn scheduled_per_week(conn: &Connection, product_id: &str, today: &str) -> Result<Option<f64>, InvError> {
    let attrs: Option<String> = conn.query_row("SELECT attributes FROM product WHERE id = ?1", [product_id], |r| r.get(0)).optional()?.flatten();
    let attrs: serde_json::Value = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let strength = attrs.get("strength").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let mut stmt = conn.prepare("SELECT dose, dose_unit, times, as_needed, start_on, stop_on FROM med_plan WHERE product_id = ?1 AND deleted = 0")?;
    let rows = stmt
        .query_map([product_id], |r| Ok((r.get::<_, Option<f64>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<String>>(5)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut total = None;
    for (dose, unit, times, as_needed, start, stop) in rows {
        let active = start.as_deref().is_none_or(|s| s <= today) && stop.as_deref().is_none_or(|s| s >= today);
        let times: Vec<String> = serde_json::from_str(&times).unwrap_or_default();
        if !active || as_needed || times.is_empty() {
            continue;
        }
        if let Some(u) = dose.and_then(|d| units_per_dose(d, unit.as_deref(), strength.as_deref())) {
            *total.get_or_insert(0.0) += u * times.len() as f64 * 7.0;
        }
    }
    Ok(total)
}

pub fn meds(conn: &Connection, today: &str) -> Result<Vec<MedPlan>, InvError> {
    let today_d = parse_date(today)?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<f64>, Option<String>, String, bool)> = conn
        .prepare(
            "SELECT m.id, m.product_id, COALESCE(p.brand || ' ', '') || p.name, s.name, p.attributes, m.person_id, pe.name, m.dose, m.dose_unit, m.times, m.as_needed
             FROM med_plan m JOIN product p ON p.id = m.product_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
             LEFT JOIN person pe ON pe.id = m.person_id
             WHERE m.deleted = 0 AND p.deleted = 0
             ORDER BY m.person_id IS NULL, pe.birth_date IS NULL, pe.birth_date, pe.name, p.name COLLATE NOCASE",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, pid, product, sub, attrs, person_id, person, dose, dose_unit, times, as_needed) in rows {
        #[allow(clippy::type_complexity)]
        let (purpose, start_on, stop_on, prescriber, pharmacy, rx_number, refills_left, next_refill, notes): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<i64>,
            Option<String>,
            Option<String>,
        ) = conn.query_row(
            "SELECT purpose, start_on, stop_on, prescriber, pharmacy, rx_number, refills_left, next_refill, notes FROM med_plan WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )?;
        let attrs: serde_json::Value = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
        let txt = |k: &str| attrs.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let times: Vec<String> = serde_json::from_str(&times).unwrap_or_default();
        let active = start_on.as_deref().is_none_or(|s| s <= today) && stop_on.as_deref().is_none_or(|s| s >= today);
        let strength = txt("strength");
        let units_per_dose = dose.and_then(|d| units_per_dose(d, dose_unit.as_deref(), strength.as_deref()));
        let per_day = match units_per_dose {
            Some(u) if !as_needed && !times.is_empty() => Some(u * times.len() as f64),
            _ => None,
        };
        let (upp, _) = inventory::inner_units(&attrs);
        let packages: f64 = conn.query_row("SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1", [&pid], |r| r.get(0))?;
        out.push(MedPlan {
            id,
            product_id: pid,
            product,
            person_id,
            person: person.unwrap_or_else(|| "Shared".into()),
            kind: kind_of(sub.as_deref()).into(),
            strength,
            active_ingredient: txt("active_ingredient"),
            dose,
            dose_unit,
            times,
            as_needed,
            purpose: purpose.or_else(|| txt("purpose")),
            start_on,
            stop_on,
            prescriber: prescriber.or_else(|| txt("prescriber")),
            pharmacy: pharmacy.or_else(|| txt("pharmacy")),
            rx_number: rx_number.or_else(|| txt("rx_number")),
            refills_left: refills_left.or_else(|| attrs.get("refills_left").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))),
            next_refill,
            notes,
            active,
            units_per_dose,
            per_day,
            on_hand: packages * upp.unwrap_or(1.0),
            days_left: None,
            status: "unknown".into(),
            status_note: String::new(),
        });
    }
    // Stock is shared by everyone on the same product.
    let mut daily: HashMap<String, f64> = HashMap::new();
    for m in out.iter().filter(|m| m.active) {
        if let Some(d) = m.per_day {
            *daily.entry(m.product_id.clone()).or_default() += d;
        }
    }
    for m in out.iter_mut() {
        if !m.active {
            m.status = "ok".into();
            m.status_note = if m.stop_on.as_deref().is_some_and(|s| s < today) { "Stopped.".into() } else { "Not started yet.".into() };
            continue;
        }
        let rx = m.kind == "prescription";
        m.days_left = m.per_day.and_then(|_| daily.get(&m.product_id)).filter(|d| **d > 0.0).map(|d| m.on_hand / d);
        let refill_in = m.next_refill.as_deref().and_then(|r| parse_date(r).ok()).map(|r| (r - today_d).whole_days());
        let (status, note) = match m.days_left {
            Some(d) if rx && d < RX_CRITICAL_DAYS => ("critical", format!("{} days left: refill now; refills take time.", days_text(d))),
            Some(d) if d < RX_CRITICAL_DAYS => ("caution", format!("{} days left. Red is kept for prescriptions; this one is not.", days_text(d))),
            Some(d) if d <= CAUTION_DAYS => ("caution", format!("{} days left.", days_text(d))),
            Some(d) => ("ok", format!("{} days left.", days_text(d))),
            None if m.as_needed => ("ok", "As needed.".to_string()),
            None if m.dose.is_some() && !m.times.is_empty() && m.units_per_dose.is_none() => (
                "unknown",
                format!(
                    "A dose in {} cannot be counted against the package yet: set the product's strength (like 200 mg per tablet) to see days left.",
                    m.dose_unit.as_deref().unwrap_or("that unit")
                ),
            ),
            None => ("unknown", "Set the dose and times to see days left.".to_string()),
        };
        let (status, note) = match refill_in {
            Some(r) if r < 0 && status != "critical" => ("caution", format!("{note} Refill date passed ({}).", m.next_refill.as_deref().unwrap_or(""))),
            Some(r) if r <= REFILL_SOON_DAYS && status != "critical" => ("caution", format!("{note} Refill due {}.", m.next_refill.as_deref().unwrap_or(""))),
            _ => (status, note),
        };
        m.status = status.into();
        m.status_note = note;
    }
    Ok(out)
}

// ------------------------------------------------------------- dosing guide

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DoseSource {
    pub title: String,
    pub org: String,
    pub country: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Clone)]
struct Band {
    min_lb: f64,
    max_lb: f64,
    min_months: i64,
    max_months: i64,
    dose: String,
    note: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
struct ByAge {
    min_months: i64,
    max_months: i64,
    text: String,
}

#[derive(Debug, Deserialize, Clone)]
struct Ingredient {
    key: String,
    name: String,
    aliases: Vec<String>,
    purpose: String,
    adult: String,
    child_rule: Option<String>,
    child_strength: Option<String>,
    #[serde(default)]
    bands: Vec<Band>,
    #[serde(default)]
    by_age: Vec<ByAge>,
    under2: String,
    cautions: Vec<String>,
    sources: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
struct Never {
    text: String,
    source: String,
}

#[derive(Debug, Deserialize)]
struct DosingFile {
    about: String,
    old_rules: String,
    sources: HashMap<String, DoseSource>,
    never: Vec<Never>,
    ingredients: Vec<Ingredient>,
}

fn dosing_file() -> DosingFile {
    serde_json::from_str(include_str!("../../../data/reference/dosing.json")).expect("data/reference/dosing.json")
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DoseGuide {
    pub key: String,
    pub name: String,
    pub purpose: String,
    pub adult: String,
    pub child_rule: Option<String>,
    pub child_strength: Option<String>,
    /// For a given person: the line that fits their weight (or age).
    pub for_person: Option<String>,
    /// How that line was chosen ("by weight, 30 lb" or "by age, 3 years").
    pub chosen_by: Option<String>,
    pub under2: String,
    pub cautions: Vec<String>,
    /// The whole table, for the reference page: (who, dose).
    pub table: Vec<(String, String)>,
    pub sources: Vec<DoseSource>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DosingReference {
    pub about: String,
    pub old_rules: String,
    pub never: Vec<(String, DoseSource)>,
    pub guides: Vec<DoseGuide>,
}

fn months_text(lo: i64, hi: i64) -> String {
    let y = |m: i64| m / 12;
    match (lo, hi) {
        (_, h) if h >= 9999 => if lo >= 12 { format!("{} years and over", y(lo)) } else { format!("{lo} months and over") },
        (l, h) if h < 24 => format!("{l} to {h} months"),
        (l, h) => format!("{} to {} years", y(l), y(h + 1) - 1),
    }
}

fn guide(i: &Ingredient, sources: &HashMap<String, DoseSource>, who: Option<(Option<i64>, Option<f64>)>) -> DoseGuide {
    let mut table: Vec<(String, String)> = i
        .bands
        .iter()
        .map(|b| {
            let lb = if b.max_lb >= 9999.0 { format!("{} lb and over", b.min_lb) } else { format!("{} to {} lb", b.min_lb, b.max_lb) };
            (format!("{lb} ({})", months_text(b.min_months, b.max_months)), b.dose.clone() + &b.note.as_ref().map(|n| format!(" {n}")).unwrap_or_default())
        })
        .collect();
    table.extend(i.by_age.iter().map(|a| (months_text(a.min_months, a.max_months), a.text.clone())));
    let (mut for_person, mut chosen_by) = (None, None);
    if let Some((months, kg)) = who {
        let lb = kg.map(|k| k * 2.204_622_6);
        // Weight first (the AAP tables are by weight), then age.
        let by_weight = lb.and_then(|lb| i.bands.iter().find(|b| lb + 1e-9 >= b.min_lb && lb < b.max_lb + 1.0));
        let by_age = months.and_then(|m| i.bands.iter().find(|b| m >= b.min_months && m <= b.max_months));
        // Too young for the table at any weight (ibuprofen under 6 months).
        let too_young = months.is_some_and(|m| i.bands.iter().map(|b| b.min_months).min().is_some_and(|lo| m < lo));
        if too_young {
            for_person = Some(i.under2.clone());
            chosen_by = Some("By age: younger than the table".into());
        } else if let Some(b) = by_weight {
            for_person = Some(b.dose.clone() + &b.note.as_ref().map(|n| format!(" {n}")).unwrap_or_default());
            chosen_by = Some(format!("By weight: {:.0} lb", lb.unwrap_or_default()));
        } else if let Some(b) = by_age {
            for_person = Some(b.dose.clone() + &b.note.as_ref().map(|n| format!(" {n}")).unwrap_or_default());
            chosen_by = Some("By age (no weight recorded: weigh the child if you can)".into());
        } else if let Some(a) = months.and_then(|m| i.by_age.iter().find(|a| m >= a.min_months && m <= a.max_months)) {
            for_person = Some(a.text.clone());
            chosen_by = Some("By age".into());
        } else if months.is_some_and(|m| m < 24) {
            for_person = Some(i.under2.clone());
            chosen_by = Some("Under 2".into());
        } else if !i.bands.is_empty() && lb.is_some_and(|lb| lb < i.bands[0].min_lb) {
            for_person = Some("Below the lightest weight in the table: ask a doctor or pharmacist.".into());
            chosen_by = Some("By weight".into());
        }
    }
    DoseGuide {
        key: i.key.clone(),
        name: i.name.clone(),
        purpose: i.purpose.clone(),
        adult: i.adult.clone(),
        child_rule: i.child_rule.clone(),
        child_strength: i.child_strength.clone(),
        for_person,
        chosen_by,
        under2: i.under2.clone(),
        cautions: i.cautions.clone(),
        table,
        sources: i.sources.iter().filter_map(|k| sources.get(k).cloned()).collect(),
    }
}

/// The whole reference: the "never" list and every ingredient's table.
pub fn dosing_reference() -> DosingReference {
    let f = dosing_file();
    DosingReference {
        never: f.never.iter().filter_map(|n| f.sources.get(&n.source).map(|s| (n.text.clone(), s.clone()))).collect(),
        guides: f.ingredients.iter().map(|i| guide(i, &f.sources, None)).collect(),
        about: f.about,
        old_rules: f.old_rules,
    }
}

/// The guides that match a medicine (by active ingredient or name), with the
/// line for one person picked by their weight or age.
pub fn dosing_for(conn: &Connection, med_id: &str, today: &str) -> Result<Vec<DoseGuide>, InvError> {
    let row: Option<(String, Option<String>, Option<String>, Option<String>, Option<f64>)> = conn
        .query_row(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, p.attributes, m.person_id, pe.birth_date, pe.weight_kg
             FROM med_plan m JOIN product p ON p.id = m.product_id LEFT JOIN person pe ON pe.id = m.person_id WHERE m.id = ?1",
            [med_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((name, attrs, person, birth, kg)) = row else { return Err(bad("That medicine record no longer exists.")) };
    let attrs: serde_json::Value = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let ingredient = attrs.get("active_ingredient").and_then(|v| v.as_str()).unwrap_or("");
    let hay = format!("{} {}", ingredient, name).to_lowercase();
    let months = match birth {
        Some(b) => {
            let (b, t) = (parse_date(&b)?, parse_date(today)?);
            let mut m = (t.year() - b.year()) as i64 * 12 + (t.month() as i64 - b.month() as i64);
            if t.day() < b.day() {
                m -= 1;
            }
            Some(m.max(0))
        }
        None => None,
    };
    let f = dosing_file();
    let who = person.map(|_| (months, kg));
    Ok(f.ingredients.iter().filter(|i| i.aliases.iter().any(|a| hay.contains(a.as_str()))).map(|i| guide(i, &f.sources, who)).collect())
}
