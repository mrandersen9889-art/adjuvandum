//! Inventory › Meals (author, 2026-12-05).
//!
//! ```text
//!   a plate ─► parts: a food from stock + a portion (½ cup, 1 serving, 40 g)
//!          ─► servings of each food ─► nutrition of the plate (label first, then USDA, as Readiness)
//!          ─► each person's share of their daily need
//!   log it  ─► who ate (a whole plate, half a plate) + guests
//!          ─► the food comes out of stock ("used", tied to the meal; undo puts it back)
//!          ─► the day: each person's calories against their need and the decided 2/3 floor
//! ```
//!
//! A portion is free to choose (the author's example: ½ cup of beans instead of the label's 1 cup,
//! so a 5-serving can gives 10 portions). Readiness keeps counting at full need and at the decided
//! 2/3: a day's logged meals below 2/3 of a person's energy need are flagged, never blocked.

use super::{parse_date, InvError};
use crate::db;
use crate::readiness::{self, num, Member};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The four meal slots of a day.
pub const SLOTS: &[(&str, &str)] = &[("breakfast", "Breakfast"), ("lunch", "Lunch"), ("supper", "Supper"), ("snack", "Snack")];

/// Household volume measures, in teaspoons (U.S. customary: 1 cup = 16 tbsp = 48 tsp; 1 fl oz = 2 tbsp).
const VOLUMES: &[(&str, f64)] = &[("cup", 48.0), ("tbsp", 3.0), ("tsp", 1.0), ("fl oz", 6.0)];
const GRAMS_PER_OZ: f64 = 28.349523125;

fn bad(msg: impl Into<String>) -> InvError {
    InvError::Invalid(msg.into())
}

// ------------------------------------------------------------------ measures

/// A volume word as the app writes it: "cups" → "cup", "Tbsp" → "tbsp", "teaspoon" → "tsp".
fn volume_word(w: &str) -> Option<&'static str> {
    let w = w.trim().trim_end_matches('.').to_lowercase();
    Some(match w.as_str() {
        "cup" | "cups" | "c" => "cup",
        "tbsp" | "tbsps" | "tablespoon" | "tablespoons" | "tbs" | "tbl" => "tbsp",
        "tsp" | "tsps" | "teaspoon" | "teaspoons" => "tsp",
        "fl oz" | "fl. oz" | "fluid ounce" | "fluid ounces" | "fl.oz" => "fl oz",
        _ => return None,
    })
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    let vulgar = [('½', 0.5), ('⅓', 1.0 / 3.0), ('⅔', 2.0 / 3.0), ('¼', 0.25), ('¾', 0.75), ('⅛', 0.125)];
    if let Some((_, v)) = vulgar.iter().find(|(c, _)| s.ends_with(*c)) {
        let whole = s.trim_end_matches(|c: char| !c.is_ascii_digit()).trim();
        return Some(whole.parse::<f64>().unwrap_or(0.0) + v);
    }
    if let Some((a, b)) = s.split_once('/') {
        let (a, b): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        return (b > 0.0).then_some(a / b);
    }
    s.parse().ok()
}

/// The household measure printed before the grams: "1/2 cup" → (0.5, "cup"), "1 1/2 cups" → (1.5, "cup"),
/// "2 crackers" → (2, "cracker"), "½ cup (130g)" → (0.5, "cup"). None when it doesn't start with a number.
pub fn parse_measure(s: &str) -> Option<(f64, String)> {
    let s = s.split('(').next()?.trim();
    let mut words: Vec<&str> = s.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    // A mixed number: "1 1/2 cups".
    let mut qty = number(words[0])?;
    words.remove(0);
    if let Some(w) = words.first() {
        if w.contains('/') {
            if let Some(f) = number(w) {
                qty += f;
                words.remove(0);
            }
        }
    }
    if qty <= 0.0 || words.is_empty() {
        return None;
    }
    let rest = words.join(" ");
    if let Some(v) = volume_word(&rest) {
        return Some((qty, v.to_string()));
    }
    let lower = rest.to_lowercase();
    let word = if lower.ends_with("ies") { format!("{}y", &lower[..lower.len() - 3]) } else if lower.ends_with('s') && !lower.ends_with("ss") { lower[..lower.len() - 1].to_string() } else { lower };
    Some((qty, word))
}

// ------------------------------------------------------------------ foods

/// A food from stock, as Meals sees it.
#[derive(Debug, Clone)]
pub struct Food {
    pub product_id: String,
    pub name: String,
    /// What one container is called ("can", "bag", "each").
    pub container: String,
    pub servings_per_container: Option<f64>,
    pub serving_g: Option<f64>,
    pub measure: Option<(f64, String)>,
    pub per_serving: HashMap<String, f64>,
    pub allergens: Vec<String>,
    pub needs_heat: bool,
    pub water_floz_per_serving: f64,
    /// Containers on hand (every lot, as Take from stock draws them).
    pub on_hand: f64,
    pub supplement: bool,
}

impl Food {
    /// Servings in `amount` of `unit`.
    pub fn servings(&self, amount: f64, unit: &str) -> Result<f64, InvError> {
        if !(amount > 0.0) {
            return Err(bad(format!("Enter how much {} goes on one plate.", self.name)));
        }
        let need_g = || self.serving_g.ok_or_else(|| bad(format!("{} has no serving size in grams yet: measure it in servings, or enter the grams from the label.", self.name)));
        Ok(match unit {
            "serving" => amount,
            "container" => amount * self.servings_per_container.ok_or_else(|| bad(format!("Enter servings per container for {} first.", self.name)))?,
            "g" => amount / need_g()?,
            "oz" => amount * GRAMS_PER_OZ / need_g()?,
            u => {
                let (qty, word) = self.measure.clone().ok_or_else(|| bad(format!("{} has no household measure on its label yet: measure it in servings or grams.", self.name)))?;
                let tsp = |w: &str| VOLUMES.iter().find(|(v, _)| *v == w).map(|(_, t)| *t);
                if u == word {
                    amount / qty
                } else if let (Some(a), Some(b)) = (tsp(u), tsp(&word)) {
                    amount * a / (qty * b)
                } else {
                    return Err(bad(format!("{} can't be measured in {u}.", self.name)));
                }
            }
        })
    }

    /// The units a portion of this food can be measured in.
    pub fn units(&self) -> Vec<String> {
        let mut u = vec!["serving".to_string()];
        if let Some((_, word)) = &self.measure {
            if VOLUMES.iter().any(|(v, _)| v == word) {
                u.extend(VOLUMES.iter().map(|(v, _)| v.to_string()));
            } else {
                u.push(word.clone());
            }
        }
        if self.serving_g.is_some() {
            u.push("g".into());
            u.push("oz".into());
        }
        if self.servings_per_container.is_some() {
            u.push("container".into());
        }
        // Once each: a label serving of "2 oz" and a weight in grams both offer oz (walk-through,
        // 2026-12-08: the repeat broke the plate list, and the food never reached the plate).
        let mut seen = std::collections::HashSet::new();
        u.retain(|x| seen.insert(x.clone()));
        u
    }

    fn label_serving(&self) -> String {
        match (&self.measure, self.serving_g) {
            (Some((q, w)), Some(g)) => format!("{} {w} ({:.0} g)", fmt_qty(*q), g),
            (Some((q, w)), None) => format!("{} {w}", fmt_qty(*q)),
            (None, Some(g)) => format!("{g:.0} g"),
            (None, None) => "not on file".into(),
        }
    }
}

fn fmt_qty(q: f64) -> String {
    for (v, s) in [(0.25, "1/4"), (0.5, "1/2"), (0.75, "3/4"), (1.0 / 3.0, "1/3"), (2.0 / 3.0, "2/3")] {
        let whole = q.trunc();
        if ((q - whole) - v).abs() < 1e-6 {
            return if whole > 0.0 { format!("{whole:.0} {s}") } else { s.to_string() };
        }
    }
    let r = (q * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// Every food and supplement that can go on a plate, by product id.
pub fn foods(conn: &Connection) -> Result<HashMap<String, Food>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.brand, p.unit, c.code, s.name, p.attributes
         FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1 AND ((c.code = 1 AND COALESCE(s.name, '') NOT IN ('Water', 'Filters')) OR (c.code = 2 AND s.name = 'Supplements'))",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, String>(6)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = HashMap::new();
    for (id, name, brand, unit, code, attrs) in rows {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let supplement = code == 2;
        let spc = if supplement { num(&attrs, "units_per_package").or(Some(1.0)) } else { num(&attrs, "servings_per_container") }.filter(|v| *v > 0.0);
        let per_serving = crate::usda::nutrition(&attrs).per_serving.into_iter().filter_map(|v| v.amount.map(|a| (v.key, a))).collect();
        let on_hand = super::on_hand(conn, &id)?;
        out.insert(
            id.clone(),
            Food {
                product_id: id,
                name: brand.map(|b| format!("{b} {name}")).unwrap_or(name),
                container: unit,
                servings_per_container: spc,
                serving_g: num(&attrs, "serving_size_g").filter(|g| *g > 0.0),
                measure: attrs.get("serving_size_measure").and_then(|v| v.as_str()).and_then(parse_measure),
                per_serving,
                allergens: attrs.get("allergens").and_then(|v| v.as_str()).map(readiness::tokens).unwrap_or_default(),
                needs_heat: attrs.get("needs_heat").and_then(|v| v.as_bool()).unwrap_or(false),
                water_floz_per_serving: num(&attrs, "water_per_serving_floz").unwrap_or(0.0),
                on_hand,
                supplement,
            },
        );
    }
    Ok(out)
}

// ------------------------------------------------------------------ a plate

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PartInput {
    pub product_id: String,
    pub amount: f64,
    pub unit: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PartLine {
    pub product_id: String,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    /// Servings on one plate.
    pub servings: f64,
    /// The label's serving, in words: "1 cup (250 g)".
    pub label_serving: String,
    pub servings_per_container: Option<f64>,
    /// Portions of this size in one container: a 5-serving can at ½ serving gives 10.
    pub portions_per_container: Option<f64>,
    pub container: String,
    pub on_hand_containers: f64,
    /// Plates this food alone could make from stock.
    pub plates_from_stock: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Nutrient {
    pub key: String,
    pub name: String,
    pub unit: String,
    pub amount: f64,
    /// Every food on the plate has a figure for it (label or USDA).
    pub complete: bool,
    /// Foods without a figure, when not complete.
    pub missing: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonShare {
    pub person_id: String,
    pub name: String,
    /// Share of the day's need one plate gives, by nutrient key (0.25 = a quarter).
    pub shares: Vec<(String, f64)>,
    /// Foods on the plate that match this person's allergies.
    pub cannot_eat: Vec<String>,
    /// No energy figure yet (profile incomplete).
    pub no_needs: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plate {
    pub parts: Vec<PartLine>,
    pub nutrients: Vec<Nutrient>,
    pub people: Vec<PersonShare>,
    pub needs_heat: Vec<String>,
    /// Water to prepare one plate (fl oz).
    pub water_floz: f64,
    /// Whole plates the stock can make (the scarcest food sets it).
    pub plates_from_stock: Option<f64>,
}

/// Headline nutrients first (label order), then vitamins and minerals.
pub fn nutrient_list() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut v: Vec<(&str, &str, &str)> = readiness::MACROS.to_vec();
    v.insert(4, ("total_sugars_g", "Total sugars", "g"));
    v.extend(crate::profile::dri::NUTRIENTS.iter().copied());
    v
}

fn amount_of(f: &Food, key: &str) -> Option<f64> {
    if key == "folate_ug" {
        let (a, b) = (f.per_serving.get("folate_food_ug"), f.per_serving.get("folic_acid_ug"));
        if a.is_none() && b.is_none() {
            return None;
        }
        return Some(a.unwrap_or(&0.0) + 1.7 * b.unwrap_or(&0.0));
    }
    f.per_serving.get(key).copied()
}

/// One plate: its parts, nutrition, and each eater's share. `eaters` = the members it is for.
pub fn plate(foods: &HashMap<String, Food>, parts: &[PartInput], eaters: &[Member], names: &[(String, String)]) -> Result<Plate, InvError> {
    let mut lines = vec![];
    let mut on_plate: Vec<(&Food, f64)> = vec![];
    for p in parts {
        let f = foods.get(&p.product_id).ok_or_else(|| bad("That food is no longer in stock records."))?;
        let s = f.servings(p.amount, &p.unit)?;
        let spc = f.servings_per_container;
        let plates = spc.map(|c| f.on_hand * c / s);
        lines.push(PartLine {
            product_id: f.product_id.clone(),
            name: f.name.clone(),
            amount: p.amount,
            unit: p.unit.clone(),
            servings: s,
            label_serving: f.label_serving(),
            servings_per_container: spc,
            portions_per_container: spc.map(|c| c / s),
            container: f.container.clone(),
            on_hand_containers: f.on_hand,
            plates_from_stock: plates,
        });
        on_plate.push((f, s));
    }
    let nutrients: Vec<Nutrient> = nutrient_list()
        .into_iter()
        .filter_map(|(key, name, unit)| {
            let mut total = 0.0;
            let mut missing = vec![];
            let mut any = false;
            for (f, s) in &on_plate {
                match amount_of(f, key) {
                    Some(a) => {
                        total += a * s;
                        any = true;
                    }
                    // Supplements count toward vitamins and minerals only, and are silent elsewhere.
                    None if !f.supplement => missing.push(f.name.clone()),
                    None => {}
                }
            }
            any.then(|| Nutrient { key: key.into(), name: name.into(), unit: unit.into(), amount: total, complete: missing.is_empty(), missing })
        })
        .collect();
    let by_key: HashMap<&str, f64> = nutrients.iter().map(|n| (n.key.as_str(), n.amount)).collect();
    let mut people = vec![];
    for (id, name) in names {
        let m = eaters.iter().find(|m| &m.id == id);
        let cannot_eat = m
            .map(|m| on_plate.iter().filter(|(f, _)| !m.allergies.is_empty() && m.allergies.iter().any(|a| f.allergens.iter().any(|b| a == b || a.contains(b.as_str()) || b.contains(a.as_str())))).map(|(f, _)| f.name.clone()).collect())
            .unwrap_or_default();
        let shares = m
            .map(|m| nutrient_list().into_iter().filter_map(|(k, _, _)| Some((k.to_string(), by_key.get(k)? / m.needs.get(k).filter(|n| **n > 0.0)?))).collect())
            .unwrap_or_default();
        people.push(PersonShare { person_id: id.clone(), name: name.clone(), shares, cannot_eat, no_needs: m.is_none() });
    }
    let plates_from_stock = lines.iter().map(|l| l.plates_from_stock).collect::<Option<Vec<f64>>>().and_then(|v| v.into_iter().reduce(f64::min));
    Ok(Plate {
        needs_heat: on_plate.iter().filter(|(f, _)| f.needs_heat).map(|(f, _)| f.name.clone()).collect(),
        water_floz: on_plate.iter().map(|(f, s)| f.water_floz_per_serving * s).sum(),
        plates_from_stock: if lines.is_empty() { None } else { plates_from_stock },
        parts: lines,
        nutrients,
        people,
    })
}

/// Household members by id and name, and the ones with needs on file.
fn household(conn: &Connection, today: &str) -> Result<(Vec<(String, String)>, Vec<Member>), InvError> {
    let people = crate::household::list(conn, today).map_err(|e| bad(e.to_string()))?;
    let (members, _) = readiness::load_members(conn, today)?;
    Ok((people.into_iter().map(|p| (p.id, p.name)).collect(), members))
}

fn chosen(all: &[(String, String)], ids: &[String]) -> Vec<(String, String)> {
    if ids.is_empty() {
        all.to_vec()
    } else {
        all.iter().filter(|(id, _)| ids.contains(id)).cloned().collect()
    }
}

/// A plate worked out before it is saved or eaten.
pub fn preview(conn: &Connection, parts: &[PartInput], person_ids: &[String], today: &str) -> Result<Plate, InvError> {
    let (all, members) = household(conn, today)?;
    plate(&foods(conn)?, parts, &members, &chosen(&all, person_ids))
}

// ------------------------------------------------------------------ saved meals

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MealInput {
    pub name: String,
    pub notes: Option<String>,
    /// Empty: the whole household.
    #[serde(default)]
    pub person_ids: Vec<String>,
    pub parts: Vec<PartInput>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedMeal {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub person_ids: Vec<String>,
    pub parts: Vec<PartInput>,
    /// Calories on one plate, when every food has a figure.
    pub kcal: Option<f64>,
    pub plates_from_stock: Option<f64>,
    /// A food on it is gone from the records, or can no longer be measured that way.
    pub problem: Option<String>,
}

fn check(conn: &Connection, m: &MealInput) -> Result<HashMap<String, Food>, InvError> {
    if m.name.trim().is_empty() {
        return Err(bad("Give the meal a name."));
    }
    if m.parts.is_empty() {
        return Err(bad("Add at least one food to the plate."));
    }
    let foods = foods(conn)?;
    for p in &m.parts {
        foods.get(&p.product_id).ok_or_else(|| bad("That food is no longer in stock records."))?.servings(p.amount, &p.unit)?;
    }
    Ok(foods)
}

pub fn save(conn: &Connection, id: Option<&str>, m: &MealInput) -> Result<String, InvError> {
    check(conn, m)?;
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let id = match id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE meal SET name = ?2, notes = ?3, person_ids = ?4, modified_at = ?5 WHERE id = ?1 AND deleted = 0",
                params![id, m.name.trim(), m.notes.as_deref().filter(|s| !s.trim().is_empty()), serde_json::to_string(&m.person_ids).unwrap(), now],
            )?;
            if n == 0 {
                return Err(bad("That meal is no longer saved."));
            }
            tx.execute("DELETE FROM meal_part WHERE meal_id = ?1", [id])?;
            id.to_string()
        }
        None => {
            let id = db::new_id();
            tx.execute(
                "INSERT INTO meal (id, name, notes, person_ids, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![id, m.name.trim(), m.notes.as_deref().filter(|s| !s.trim().is_empty()), serde_json::to_string(&m.person_ids).unwrap(), now],
            )?;
            id
        }
    };
    for (i, p) in m.parts.iter().enumerate() {
        tx.execute(
            "INSERT INTO meal_part (id, meal_id, product_id, amount, unit, position) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![db::new_id(), id, p.product_id, p.amount, p.unit, i as i64],
        )?;
    }
    db::log_change(&tx, "meal", Some(&id), "saved", &format!("Meal saved: {}", m.name.trim()))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE meal SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, db::now_iso()])?;
    db::log_change(conn, "meal", Some(id), "deleted", "Saved meal removed")?;
    Ok(())
}

pub fn saved(conn: &Connection, foods: &HashMap<String, Food>) -> Result<Vec<SavedMeal>, InvError> {
    let mut stmt = conn.prepare("SELECT id, name, notes, person_ids FROM meal WHERE deleted = 0 ORDER BY name COLLATE NOCASE")?;
    let meals = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut parts_q = conn.prepare("SELECT product_id, amount, unit FROM meal_part WHERE meal_id = ?1 ORDER BY position")?;
    let mut out = vec![];
    for (id, name, notes, people) in meals {
        let parts: Vec<PartInput> = parts_q.query_map([&id], |r| Ok(PartInput { product_id: r.get(0)?, amount: r.get(1)?, unit: r.get(2)? }))?.collect::<Result<_, _>>()?;
        let (kcal, plates, problem) = match plate(foods, &parts, &[], &[]) {
            Ok(p) => (p.nutrients.iter().find(|n| n.key == "calories" && n.complete).map(|n| n.amount), p.plates_from_stock, None),
            Err(e) => (None, None, Some(e.to_string())),
        };
        out.push(SavedMeal { id, name, notes, person_ids: serde_json::from_str(&people).unwrap_or_default(), parts, kcal, plates_from_stock: plates, problem });
    }
    Ok(out)
}

// ------------------------------------------------------------------ eating

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlateShare {
    pub person_id: String,
    /// 1 = the plate as built; 0.5 = half of it.
    pub share: f64,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LogInput {
    pub meal_id: Option<String>,
    pub name: String,
    pub parts: Vec<PartInput>,
    pub eaten_on: String,
    pub slot: String,
    pub plates: Vec<PlateShare>,
    #[serde(default)]
    pub guests: f64,
    pub notes: Option<String>,
    /// Cooked on a burner, with its fuel taken out of stock (author, 2026-12-14: "an option to click on rather than
    /// something forced"; a cold or dry meal has none).
    #[serde(default)]
    pub fuel: Option<MealFuel>,
    /// Cooked on a burner without taking its fuel out of stock: kept so "Modify this meal" reopens it as it was.
    #[serde(default)]
    pub cooked: Option<Cooked>,
}

/// The stove, the minutes on the flame and the fuel container it burned from.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MealFuel {
    pub burner_id: String,
    pub minutes: f64,
    pub product_id: String,
}

/// The stove and the minutes on the flame.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cooked {
    pub burner_id: String,
    pub minutes: f64,
}

/// How a logged meal was cooked, as kept with it (meal_log.cooking).
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cooking {
    pub burner_id: String,
    pub minutes: f64,
    /// The fuel taken out of stock with the meal; None when it was not ticked.
    pub fuel_product_id: Option<String>,
}

impl LogInput {
    fn cooking(&self) -> Option<Cooking> {
        match (&self.fuel, &self.cooked) {
            (Some(f), _) => Some(Cooking { burner_id: f.burner_id.clone(), minutes: f.minutes, fuel_product_id: Some(f.product_id.clone()) }),
            (None, Some(c)) => Some(Cooking { burner_id: c.burner_id.clone(), minutes: c.minutes, fuel_product_id: None }),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
struct EatenPart {
    product_id: String,
    name: String,
    amount: f64,
    unit: String,
    servings: f64,
}

/// Eat a meal: every food comes out of stock together, or none does.
pub fn log(conn: &Connection, m: &LogInput) -> Result<String, InvError> {
    parse_date(&m.eaten_on)?;
    if !SLOTS.iter().any(|(s, _)| *s == m.slot) {
        return Err(bad("Choose breakfast, lunch, supper or a snack."));
    }
    if m.plates.iter().any(|p| !(p.share > 0.0)) || !(m.guests >= 0.0) {
        return Err(bad("Each share of a plate must be more than zero."));
    }
    let plates: f64 = m.plates.iter().map(|p| p.share).sum::<f64>() + m.guests;
    if !(plates > 0.0) {
        return Err(bad("Choose who ate."));
    }
    let foods = check(conn, &MealInput { name: m.name.clone(), notes: None, person_ids: vec![], parts: m.parts.clone() })?;
    let p = plate(&foods, &m.parts, &[], &[])?;
    let per_plate: HashMap<String, f64> = p.nutrients.iter().map(|n| (n.key.clone(), n.amount)).collect();
    let eaten: Vec<EatenPart> = p.parts.iter().map(|l| EatenPart { product_id: l.product_id.clone(), name: l.name.clone(), amount: l.amount, unit: l.unit.clone(), servings: l.servings }).collect();

    let fuel = match &m.fuel {
        Some(f) => Some((f, super::stoves::cook_take(conn, &f.burner_id, f.minutes, &f.product_id)?)),
        None => None,
    };

    let id = db::new_id();
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO meal_log (id, meal_id, name, eaten_on, slot, parts, per_plate, guests, notes, created_at, modified_at, cooking)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11)",
        params![
            id, m.meal_id, m.name.trim(), m.eaten_on, m.slot, serde_json::to_string(&eaten).unwrap(), serde_json::to_string(&per_plate).unwrap(),
            m.guests, m.notes.as_deref().filter(|s| !s.trim().is_empty()), now, m.cooking().map(|c| serde_json::to_string(&c).unwrap())
        ],
    )?;
    for s in &m.plates {
        tx.execute("INSERT INTO meal_log_plate (log_id, person_id, share) VALUES (?1, ?2, ?3)", params![id, s.person_id, s.share])?;
    }
    for l in &p.parts {
        let f = &foods[&l.product_id];
        let spc = f.servings_per_container.ok_or_else(|| bad(format!("Enter servings per container for {} so the app knows how much to take from stock.", f.name)))?;
        let containers = l.servings * plates / spc;
        super::reduce_for_meal(&tx, &l.product_id, containers, &m.eaten_on, Some(&format!("Meal: {}", m.name.trim())), &id).map_err(|e| match e {
            InvError::NotEnough { have, want } => bad(format!("Not enough {}: {} {} on hand, the meal takes {}.", f.name, fmt_qty(have), f.container, fmt_qty(want))),
            e => e,
        })?;
    }
    // The cooking's fuel, tied to the meal like the food, so undoing the meal puts it back.
    if let Some((f, (containers, c))) = &fuel {
        super::reduce_for_meal(&tx, &f.product_id, *containers, &m.eaten_on, Some(&format!("Cooking for the meal {} on {}", m.name.trim(), c.burner)), &id).map_err(|e| match e {
            InvError::NotEnough { have, want } => bad(format!("Not enough fuel: {} containers on hand, the cooking takes {}.", fmt_qty(have), fmt_qty(want))),
            e => e,
        })?;
    }
    db::log_change(&tx, "meal", Some(&id), "eaten", &format!("Meal eaten: {} ({} plates)", m.name.trim(), fmt_qty(plates)))?;
    tx.commit()?;
    Ok(id)
}

/// Undo a logged meal: the food goes back into stock.
pub fn undo(conn: &Connection, log_id: &str) -> Result<(), InvError> {
    undo_as(conn, log_id, "undone", "Logged meal undone; the food (and any cooking fuel taken) is back in stock")
}

fn undo_as(conn: &Connection, log_id: &str, action: &str, summary: &str) -> Result<(), InvError> {
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let n = tx.execute("UPDATE meal_log SET deleted = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![log_id, now])?;
    if n == 0 {
        return Err(bad("That meal is no longer logged."));
    }
    tx.execute("UPDATE stock_reduction SET deleted = 1, modified_at = ?2 WHERE meal_log_id = ?1", params![log_id, now])?;
    db::log_change(&tx, "meal", Some(log_id), action, summary)?;
    tx.commit()?;
    Ok(())
}

/// A logged meal as it was entered, so "Modify this meal" can reopen it in the builder.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Logged {
    pub id: String,
    pub meal_id: Option<String>,
    pub name: String,
    pub eaten_on: String,
    pub slot: String,
    pub parts: Vec<PartInput>,
    pub plates: Vec<PlateShare>,
    pub guests: f64,
    pub notes: Option<String>,
    pub cooking: Option<Cooking>,
}

pub fn logged(conn: &Connection, log_id: &str) -> Result<Logged, InvError> {
    let row = conn
        .query_row(
            "SELECT meal_id, name, eaten_on, slot, parts, guests, notes, cooking FROM meal_log WHERE id = ?1 AND deleted = 0",
            [log_id],
            |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, f64>(5)?, r.get::<_, Option<String>>(6)?, r.get::<_, Option<String>>(7)?)),
        )
        .optional()?
        .ok_or_else(|| bad("That meal is no longer logged."))?;
    let (meal_id, name, eaten_on, slot, parts, guests, notes, cooking) = row;
    let eaten: Vec<EatenPart> = serde_json::from_str(&parts).unwrap_or_default();
    let mut q = conn.prepare("SELECT person_id, share FROM meal_log_plate WHERE log_id = ?1")?;
    let plates = q.query_map([log_id], |r| Ok(PlateShare { person_id: r.get(0)?, share: r.get(1)? }))?.collect::<Result<_, _>>()?;
    Ok(Logged {
        id: log_id.into(),
        meal_id,
        name,
        eaten_on,
        slot,
        parts: eaten.into_iter().map(|p| PartInput { product_id: p.product_id, amount: p.amount, unit: p.unit }).collect(),
        plates,
        guests,
        notes,
        cooking: cooking.and_then(|c| serde_json::from_str(&c).ok()),
    })
}

/// Modify a logged meal (author, 2026-12-14: "Modify this meal I think is better"): the old one is undone and the
/// changed one logged in one step, so its food goes back first and the new food comes out; if the new one cannot be
/// logged (not enough stock), nothing changes.
pub fn modify(conn: &Connection, log_id: &str, m: &LogInput) -> Result<String, InvError> {
    let tx = db::Atomic::begin(conn)?;
    undo_as(&tx, log_id, "modified", "Logged meal changed; the old one's food went back to stock and the changed one was logged")?;
    let id = log(&tx, m)?;
    tx.commit()?;
    Ok(id)
}

// ------------------------------------------------------------------ the day

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Eaten {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub plates: f64,
    pub who: Vec<String>,
    pub guests: f64,
    pub kcal_per_plate: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonDay {
    pub person_id: String,
    pub name: String,
    pub kcal: f64,
    pub protein_g: f64,
    pub need_kcal: Option<f64>,
    pub need_protein_g: Option<f64>,
    /// Share of the day's energy need eaten (None: no need on file).
    pub share: Option<f64>,
    /// Below the decided 2/3 floor (reduced rations).
    pub under_floor: bool,
    pub meals: usize,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: String,
    pub meals: Vec<Eaten>,
    pub people: Vec<PersonDay>,
    /// The floor every person's day is checked against: 2/3 of energy need.
    pub floor: f64,
}

pub fn day(conn: &Connection, date: &str, today: &str) -> Result<Day, InvError> {
    parse_date(date)?;
    let (all, members) = household(conn, today)?;
    let mut stmt = conn.prepare("SELECT id, name, slot, per_plate, guests FROM meal_log WHERE eaten_on = ?1 AND deleted = 0 ORDER BY CASE slot WHEN 'breakfast' THEN 0 WHEN 'lunch' THEN 1 WHEN 'supper' THEN 2 ELSE 3 END, created_at")?;
    let logs = stmt
        .query_map([date], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, f64>(4)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut plates_q = conn.prepare("SELECT person_id, share FROM meal_log_plate WHERE log_id = ?1")?;
    let mut totals: HashMap<String, (f64, f64, usize)> = HashMap::new();
    let mut meals = vec![];
    for (id, name, slot, per_plate, guests) in logs {
        let per: HashMap<String, f64> = serde_json::from_str(&per_plate).unwrap_or_default();
        let shares: Vec<(String, f64)> = plates_q.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for (pid, s) in &shares {
            let t = totals.entry(pid.clone()).or_default();
            t.0 += s * per.get("calories").unwrap_or(&0.0);
            t.1 += s * per.get("protein_g").unwrap_or(&0.0);
            t.2 += 1;
        }
        meals.push(Eaten {
            id,
            name,
            slot,
            plates: shares.iter().map(|s| s.1).sum::<f64>() + guests,
            who: shares.iter().filter_map(|(pid, _)| all.iter().find(|(i, _)| i == pid).map(|(_, n)| n.clone())).collect(),
            guests,
            kcal_per_plate: per.get("calories").copied(),
        });
    }
    let people = all
        .iter()
        .map(|(id, name)| {
            let (kcal, protein, n) = totals.get(id).copied().unwrap_or_default();
            let m = members.iter().find(|m| &m.id == id);
            let need = m.and_then(|m| m.needs.get("calories").copied());
            let share = need.filter(|n| *n > 0.0).map(|n| kcal / n);
            PersonDay {
                person_id: id.clone(),
                name: name.clone(),
                kcal,
                protein_g: protein,
                need_kcal: need,
                need_protein_g: m.and_then(|m| m.needs.get("protein_g").copied()),
                share,
                under_floor: share.is_some_and(|s| s + 1e-9 < readiness::REDUCED_RATION),
                meals: n,
            }
        })
        .collect();
    Ok(Day { date: date.into(), meals, people, floor: readiness::REDUCED_RATION })
}

// ------------------------------------------------------------------ day over day

/// One person's day in a stretch: None when nothing they ate was logged that day.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayCell {
    pub kcal: f64,
    pub share: Option<f64>,
    pub under_floor: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonStretch {
    pub person_id: String,
    pub name: String,
    /// One per date of the stretch, oldest first.
    pub days: Vec<Option<DayCell>>,
    pub days_logged: usize,
    pub days_under: usize,
    /// Average share of need over the days logged (None: no need on file, or nothing logged).
    pub average_share: Option<f64>,
}

/// What each person ate, day over day (author, 2026-12-14: "we need to know day-over-day how well we are eating but
/// also for the week too"). Only days with a meal logged count; an unlogged day is unknown, not a day under 2/3.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stretch {
    pub from: String,
    pub to: String,
    pub dates: Vec<String>,
    pub people: Vec<PersonStretch>,
    /// Dates with any meal logged.
    pub days_logged: usize,
    pub floor: f64,
}

/// `from` to `to`, both included. At most a year, so a long emergency still fits one page.
pub fn stretch(conn: &Connection, from: &str, to: &str, today: &str) -> Result<Stretch, InvError> {
    let (a, b) = (parse_date(from)?, parse_date(to)?);
    if b < a {
        return Err(bad("The stretch ends before it starts."));
    }
    let a = a.max(b - time::Duration::days(365));
    let dates: Vec<String> = std::iter::successors(Some(a), |d| d.next_day().filter(|n| *n <= b)).map(|d| d.to_string()).collect();
    let logged: std::collections::HashSet<String> = conn
        .prepare("SELECT DISTINCT eaten_on FROM meal_log WHERE deleted = 0 AND eaten_on BETWEEN ?1 AND ?2")?
        .query_map(params![dates[0], to], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let (all, _) = household(conn, today)?;
    let mut people: Vec<PersonStretch> =
        all.iter().map(|(id, name)| PersonStretch { person_id: id.clone(), name: name.clone(), days: vec![], days_logged: 0, days_under: 0, average_share: None }).collect();
    let mut sums: Vec<(f64, usize)> = vec![(0.0, 0); people.len()];
    for d in &dates {
        let day = if logged.contains(d) { Some(self::day(conn, d, today)?) } else { None };
        for (i, p) in people.iter_mut().enumerate() {
            let cell = day.as_ref().and_then(|x| x.people.iter().find(|q| q.person_id == p.person_id)).filter(|q| q.meals > 0).map(|q| DayCell { kcal: q.kcal, share: q.share, under_floor: q.under_floor });
            if let Some(c) = &cell {
                p.days_logged += 1;
                p.days_under += c.under_floor as usize;
                if let Some(s) = c.share {
                    sums[i].0 += s;
                    sums[i].1 += 1;
                }
            }
            p.days.push(cell);
        }
    }
    for (p, (s, n)) in people.iter_mut().zip(sums) {
        p.average_share = (n > 0).then(|| s / n as f64);
    }
    Ok(Stretch { from: dates[0].clone(), to: to.into(), days_logged: logged.len(), dates, people, floor: readiness::REDUCED_RATION })
}

/// The last seven days, today included: the Dashboard's view.
pub fn week(conn: &Connection, today: &str) -> Result<Stretch, InvError> {
    let from = (parse_date(today)? - time::Duration::days(6)).to_string();
    stretch(conn, &from, today, today)
}

// ------------------------------------------------------------------ the page

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoodChoice {
    pub product_id: String,
    pub name: String,
    pub units: Vec<String>,
    pub label_serving: String,
    pub servings_per_container: Option<f64>,
    pub container: String,
    pub on_hand: f64,
    /// Why it can't go on a plate yet (no servings per container).
    pub missing: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MealsView {
    pub foods: Vec<FoodChoice>,
    pub saved: Vec<SavedMeal>,
    pub people: Vec<(String, String)>,
    pub slots: Vec<(String, String)>,
    pub day: Day,
}

pub fn view(conn: &Connection, date: &str, today: &str) -> Result<MealsView, InvError> {
    let foods = foods(conn)?;
    let mut choices: Vec<FoodChoice> = foods
        .values()
        .map(|f| FoodChoice {
            product_id: f.product_id.clone(),
            name: f.name.clone(),
            units: f.units(),
            label_serving: f.label_serving(),
            servings_per_container: f.servings_per_container,
            container: f.container.clone(),
            on_hand: f.on_hand,
            missing: f.servings_per_container.is_none().then(|| "Enter servings per container on its product page first.".to_string()),
        })
        .collect();
    choices.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let (all, _) = household(conn, today)?;
    Ok(MealsView {
        saved: saved(conn, &foods)?,
        foods: choices,
        people: all,
        slots: SLOTS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        day: day(conn, date, today)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn food(name: &str, spc: f64, measure: &str, kcal: f64) -> Food {
        Food {
            product_id: name.into(),
            name: name.into(),
            container: "can".into(),
            servings_per_container: Some(spc),
            serving_g: Some(130.0),
            measure: parse_measure(measure),
            per_serving: HashMap::from([("calories".to_string(), kcal), ("protein_g".to_string(), 7.0)]),
            allergens: vec![],
            needs_heat: false,
            water_floz_per_serving: 0.0,
            on_hand: 2.0,
            supplement: false,
        }
    }

    #[test]
    fn measures_are_read_from_the_label() {
        assert_eq!(parse_measure("1/2 cup (130g)"), Some((0.5, "cup".into())));
        assert_eq!(parse_measure("1 1/2 cups"), Some((1.5, "cup".into())));
        assert_eq!(parse_measure("½ cup"), Some((0.5, "cup".into())));
        assert_eq!(parse_measure("2 Tbsp"), Some((2.0, "tbsp".into())));
        assert_eq!(parse_measure("6 crackers"), Some((6.0, "cracker".into())));
        assert_eq!(parse_measure("2 patties"), Some((2.0, "patty".into())));
        assert_eq!(parse_measure("about a cup"), None);
    }

    /// The author's example (2026-12-04): a can of beans, 1 cup a serving, 5 servings.
    /// Half a cup is half a serving, and the can gives 10 portions.
    #[test]
    fn half_a_cup_stretches_a_five_serving_can_to_ten() {
        let beans = food("Beans", 5.0, "1 cup", 220.0);
        assert_eq!(beans.servings(0.5, "cup").unwrap(), 0.5);
        assert_eq!(beans.servings(8.0, "tbsp").unwrap(), 0.5);
        assert!((beans.servings(65.0, "g").unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(beans.servings(1.0, "container").unwrap(), 5.0);
        assert!(beans.servings(1.0, "cracker").is_err());
        let foods = HashMap::from([("Beans".to_string(), beans)]);
        let p = plate(&foods, &[PartInput { product_id: "Beans".into(), amount: 0.5, unit: "cup".into() }], &[], &[]).unwrap();
        assert_eq!(p.parts[0].portions_per_container, Some(10.0));
        assert_eq!(p.plates_from_stock, Some(20.0)); // two cans on hand
        assert_eq!(p.nutrients.iter().find(|n| n.key == "calories").unwrap().amount, 110.0);
    }

    /// A label serving in ounces offers oz once, not twice (the repeat broke the plate list).
    #[test]
    fn each_unit_is_offered_once() {
        let chicken = food("Chicken", 2.5, "2 oz", 60.0);
        let u = chicken.units();
        assert_eq!(u.iter().filter(|x| *x == "oz").count(), 1, "{u:?}");
    }

    #[test]
    fn shares_and_allergies_follow_each_person() {
        let mut nuts = food("Peanut butter", 15.0, "2 tbsp", 190.0);
        nuts.allergens = vec!["peanut".into()];
        let foods = HashMap::from([("Peanut butter".to_string(), nuts)]);
        let ann = Member { id: "a".into(), name: "Ann".into(), age_years: Some(30), needs: HashMap::from([("calories".to_string(), 1900.0)]), allergies: vec!["peanut".into()], ..Default::default() };
        let p = plate(&foods, &[PartInput { product_id: "Peanut butter".into(), amount: 1.0, unit: "serving".into() }], &[ann], &[("a".into(), "Ann".into()), ("b".into(), "Bo".into())]).unwrap();
        assert_eq!(p.people[0].cannot_eat, vec!["Peanut butter".to_string()]);
        assert_eq!(p.people[0].shares, vec![("calories".to_string(), 0.1)]);
        assert!(p.people[1].no_needs);
    }

    /// End to end: save a meal, eat it (the food leaves stock), see the day against 2/3, undo it.
    #[test]
    fn eating_takes_from_stock_and_undo_puts_it_back() {
        use crate::crypto::DbKey;
        use crate::household::{self, PersonInput};
        use crate::inventory::{create_entry, on_hand, LotInput, ProductInput};
        const TODAY: &str = "2026-12-05";
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let p = PersonInput { name: "Adult".into(), birth_date: Some("1990-03-01".into()), sex: Some("female".into()), height_feet: Some(5.0), height_inches: Some(6.0), weight_lb: Some(150.0), activity_level: Some("low_active".into()), ..Default::default() };
        let adult = household::save(&c, None, &p, TODAY).unwrap();
        let beans = create_entry(
            &c,
            &ProductInput {
                name: "Black beans".into(),
                category_id: "ca000000-0000-4000-8000-000000000001".into(),
                subcategory_id: Some(crate::templates::subcategory_id(1, "Canned")),
                unit: Some("can".into()),
                attributes: Some(serde_json::json!({ "servings_per_container": 5, "serving_size_measure": "1 cup", "serving_size_g": 250, "calories": 220, "protein_g": 14 })),
                ..Default::default()
            },
            Some(&LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), ..Default::default() }),
            &[],
        )
        .unwrap();
        let parts = vec![PartInput { product_id: beans.clone(), amount: 0.5, unit: "cup".into() }];
        let meal = save(&c, None, &MealInput { name: "Beans".into(), notes: None, person_ids: vec![], parts: parts.clone() }).unwrap();
        let v = view(&c, TODAY, TODAY).unwrap();
        assert_eq!(v.saved[0].kcal, Some(110.0));
        assert_eq!(v.saved[0].plates_from_stock, Some(20.0));
        assert!(v.foods[0].units.contains(&"tbsp".to_string()));

        // Two people's worth (one adult, one guest) of half a cup: 1 cup = 1/5 of a can.
        let id = log(&c, &LogInput { meal_id: Some(meal), name: "Beans".into(), parts: parts.clone(), eaten_on: TODAY.into(), slot: "supper".into(), plates: vec![PlateShare { person_id: adult.clone(), share: 1.0 }], guests: 1.0, notes: None, fuel: None, cooked: None }).unwrap();
        assert!((on_hand(&c, &beans).unwrap() - 1.8).abs() < 1e-9);
        let d = day(&c, TODAY, TODAY).unwrap();
        assert_eq!(d.meals[0].plates, 2.0);
        assert_eq!(d.people[0].kcal, 110.0);
        assert!(d.people[0].under_floor, "110 kcal is well under 2/3 of an adult's need");

        // Too much: the whole meal is refused, and nothing leaves stock.
        let big = vec![PartInput { product_id: beans.clone(), amount: 3.0, unit: "container".into() }];
        let e = log(&c, &LogInput { meal_id: None, name: "Feast".into(), parts: big, eaten_on: TODAY.into(), slot: "lunch".into(), plates: vec![PlateShare { person_id: adult.clone(), share: 1.0 }], guests: 0.0, notes: None, fuel: None, cooked: None }).unwrap_err();
        assert!(e.to_string().starts_with("Not enough Black beans"), "{e}");
        assert!((on_hand(&c, &beans).unwrap() - 1.8).abs() < 1e-9);

        undo(&c, &id).unwrap();
        assert!((on_hand(&c, &beans).unwrap() - 2.0).abs() < 1e-9);
        assert!(day(&c, TODAY, TODAY).unwrap().meals.is_empty());
        // Cooking fuel is planned on Fuel & Heating as minutes a day × the burner's rate (author, 2026-12-10,
        // option a); a meal takes no fuel of its own unless "Take this fuel out of stock" is ticked.
        let util = |name: &str, sub: &str, a: serde_json::Value| ProductInput {
            name: name.into(),
            category_id: "ca000000-0000-4000-8000-000000000003".into(),
            subcategory_id: Some(crate::templates::subcategory_id(3, sub)),
            attributes: Some(a),
            ..Default::default()
        };
        create_entry(&c, &util("Camp stove", "Cooking", serde_json::json!({ "cooking_kind": "stove", "stove_row": "propane", "burner_device": "coleman_classic" })), Some(&LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), ..Default::default() }), &[]).unwrap();
        let cyl = create_entry(&c, &util("Cylinder", "Fuel", serde_json::json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz" })), Some(&LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), ..Default::default() }), &[]).unwrap();
        log(&c, &LogInput { meal_id: None, name: "Hot beans".into(), parts: parts.clone(), eaten_on: TODAY.into(), slot: "supper".into(), plates: vec![PlateShare { person_id: adult.clone(), share: 1.0 }], guests: 1.0, notes: None, fuel: None, cooked: None }).unwrap();
        assert!((on_hand(&c, &cyl).unwrap() - 2.0).abs() < 1e-9);
        // Ticked (author, 2026-12-14): the cooking's fuel leaves with the meal, a part of one cylinder, and comes
        // back when the meal is undone.
        let stove = crate::inventory::stoves::stoves(&c).unwrap().into_iter().find(|s| s.name == "Camp stove").unwrap();
        let (part, _) = crate::inventory::stoves::cook_take(&c, &stove.id, 15.0, &cyl).unwrap();
        assert!(part > 0.0 && part < 1.0, "15 minutes takes part of a cylinder: {part}");
        let fuel = Some(MealFuel { burner_id: stove.id.clone(), minutes: 15.0, product_id: cyl.clone() });
        let hot = log(&c, &LogInput { meal_id: None, name: "Hot beans".into(), parts: parts.clone(), eaten_on: TODAY.into(), slot: "lunch".into(), plates: vec![PlateShare { person_id: adult.clone(), share: 1.0 }], guests: 0.0, notes: None, fuel, cooked: None }).unwrap();
        assert!((on_hand(&c, &cyl).unwrap() - (2.0 - part)).abs() < 1e-9);
        undo(&c, &hot).unwrap();
        assert!((on_hand(&c, &cyl).unwrap() - 2.0).abs() < 1e-9);

        // Modify this meal (author, 2026-12-14): reopen it as it was, change it, and the swap is one step.
        let fuel = Some(MealFuel { burner_id: stove.id.clone(), minutes: 15.0, product_id: cyl.clone() });
        let first = LogInput { meal_id: None, name: "Hot beans".into(), parts: parts.clone(), eaten_on: TODAY.into(), slot: "lunch".into(), plates: vec![PlateShare { person_id: adult.clone(), share: 0.5 }], guests: 0.0, notes: Some("Kept warm".into()), fuel, cooked: None };
        let before = on_hand(&c, &beans).unwrap();
        let lunch = log(&c, &first).unwrap();
        let back = logged(&c, &lunch).unwrap();
        assert_eq!(back.plates, vec![PlateShare { person_id: adult.clone(), share: 0.5 }]);
        assert_eq!(back.parts, parts);
        assert_eq!(back.cooking, Some(Cooking { burner_id: stove.id.clone(), minutes: 15.0, fuel_product_id: Some(cyl.clone()) }));
        // A whole plate instead of half, cold this time: the fuel goes back, twice the beans come out.
        let changed = LogInput { plates: vec![PlateShare { person_id: adult.clone(), share: 1.0 }], fuel: None, ..first.clone() };
        let lunch2 = modify(&c, &lunch, &changed).unwrap();
        assert!((on_hand(&c, &beans).unwrap() - (before - 0.1)).abs() < 1e-9, "one half-cup plate = 1/10 can");
        assert!((on_hand(&c, &cyl).unwrap() - 2.0).abs() < 1e-9);
        assert!(logged(&c, &lunch).is_err());
        assert_eq!(logged(&c, &lunch2).unwrap().cooking, None);
        // Too much: refused, and the logged meal stays as it was.
        let feast = LogInput { parts: vec![PartInput { product_id: beans.clone(), amount: 9.0, unit: "container".into() }], ..changed.clone() };
        assert!(modify(&c, &lunch2, &feast).is_err());
        assert!(logged(&c, &lunch2).is_ok());
        assert!((on_hand(&c, &beans).unwrap() - (before - 0.1)).abs() < 1e-9);

        // Day over day (audit D3): today has meals, the six days before are unknown, not under.
        let w = week(&c, TODAY).unwrap();
        assert_eq!(w.dates.len(), 7);
        assert_eq!(w.dates[6], TODAY);
        assert_eq!(w.days_logged, 1);
        let me = &w.people[0];
        assert!(me.days[..6].iter().all(|d| d.is_none()));
        assert!(me.days[6].as_ref().is_some_and(|d| d.under_floor));
        assert_eq!((me.days_logged, me.days_under), (1, 1));
        // The Meals and rations report flags only finished days, so today alone is not yet a need.
        let rep = crate::reports::build::build(&c, "meals", TODAY).unwrap();
        assert!(rep.exceptions.is_empty(), "{:?}", rep.exceptions);
        let tomorrow = crate::reports::build::build(&c, "meals", "2026-12-06").unwrap();
        assert_eq!(tomorrow.exceptions.len(), 1, "{:?}", tomorrow.exceptions);
    }
}

