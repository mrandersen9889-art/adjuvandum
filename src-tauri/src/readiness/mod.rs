//! Readiness (spec: "Readiness scoring", "Goals", Phase 2).
//!
//! Nothing here is stored: every figure is computed from inventory and
//! household profiles when asked, so it can never go stale.
//!
//! **Days of supply, per nutrient** (the spec's formula):
//!
//! ```text
//!   days_n = Σ (servings on hand × amount of n per serving) ÷ Σ_members daily need for n
//! ```
//!
//! with three adjustments the spec builds in:
//!
//! * **Allergies.** A member's share can come only from food they can eat. The
//!   exact answer with shared food is the smallest, over every group S of
//!   members, of (food at least one of them can eat) ÷ (their combined need).
//!   With no allergies this is the plain formula above.
//! * **Food needing heat** counts only while cooking fuel lasts (F days):
//!   days = min(all food ÷ need, F + food needing no heat ÷ need).
//! * **Expiry.** Best-by lots count through their grace period; use-by lots
//!   drop on their date. Giving-reserve lots are held for others and never count.
//!
//! Headline A (calories and macros) is set by whichever of calories, protein,
//! fat, carbohydrate and fiber runs out first; Headline B by the first
//! micronutrient to run out among those with data for at least half the food.
//! Each is shown shelf-stable only and with power (refrigerated and frozen
//! food), at normal intake and at reduced rations (2/3, decided 2026-11-17).

use crate::inventory::{self, parse_date, InvError};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The milestone ladder (spec, Goals): days and name.
pub const RUNGS: &[(i64, &str)] = &[(3, "72 hours"), (14, "2 weeks"), (90, "3 months"), (365, "1 year"), (1825, "5 years")];
/// Default target rung until the household picks one.
pub const DEFAULT_TARGET_DAYS: i64 = 14;
/// Reduced rations: 2/3 of daily energy need (decided 2026-11-17).
pub const REDUCED_RATION: f64 = 2.0 / 3.0;
/// Ready.gov: "one gallon of water per person per day, for drinking and sanitation".
pub const WATER_GAL_PER_PERSON_DAY: f64 = 1.0;
/// Cooking fuel: a "meal" on a stove canister is one cooked meal for the household; two a day assumed.
pub const COOKED_MEALS_PER_DAY: f64 = 2.0;
/// A micronutrient sets Headline B only when at least this share of the food has data for it.
pub const MIN_DATA_SHARE: f64 = 0.5;
/// Fiber Adequate Intake: 14 g per 1,000 kcal (DRI macronutrient report, 2002/2005), from age 1.
pub const FIBER_G_PER_1000_KCAL: f64 = 14.0;

/// Headline A nutrients: (key, name, unit).
pub const MACROS: &[(&str, &str, &str)] = &[
    ("calories", "Calories", "kcal"),
    ("protein_g", "Protein", "g"),
    ("total_fat_g", "Fat", "g"),
    ("carbs_g", "Carbohydrate", "g"),
    ("fiber_g", "Fiber", "g"),
];

// ------------------------------------------------------------------ inputs

/// A household member as readiness sees them: daily needs by nutrient key.
#[derive(Debug, Clone, Default)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub age_years: Option<i32>,
    pub needs: HashMap<String, f64>,
    pub allergies: Vec<String>,
    /// Life-stage group of the DRI tables (profile::dri::GROUPS), when known.
    pub life_stage: Option<String>,
    /// Tolerable Upper Intake Levels by nutrient key (data/reference/dri-ul.tsv).
    pub ul: HashMap<String, f64>,
}

/// One food product's countable stock.
#[derive(Debug, Clone, Default)]
pub struct FoodItem {
    pub product_id: String,
    pub name: String,
    /// Servings on hand (eligible lots × servings per unit); None when servings per unit is unknown.
    pub servings: Option<f64>,
    /// Amount per serving, by nutrient key (label value or USDA estimate).
    pub per_serving: HashMap<String, f64>,
    /// Refrigerated or frozen: counts only while power holds.
    pub needs_power: bool,
    pub needs_heat: bool,
    pub allergens: Vec<String>,
    /// Water needed to prepare one serving, in gallons.
    pub water_gal_per_serving: f64,
    /// A supplement (Category 2): counts toward micronutrients only.
    pub supplement: bool,
}

impl FoodItem {
    /// Total amount of a nutrient on hand. Folate is scored as DFE:
    /// natural folate + 1.7 × folic acid (the DRI definition).
    pub fn total(&self, key: &str) -> Option<f64> {
        let s = self.servings?;
        let per = if key == "folate_ug" {
            let food = self.per_serving.get("folate_food_ug");
            let added = self.per_serving.get("folic_acid_ug");
            if food.is_none() && added.is_none() {
                return None;
            }
            food.unwrap_or(&0.0) + 1.7 * added.unwrap_or(&0.0)
        } else {
            *self.per_serving.get(key)?
        };
        Some(s * per)
    }
}

pub(crate) fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| c == ',' || c == ';' || c == '/' || c == '\n')
        .flat_map(|p| p.split(" and "))
        .map(|t| t.trim().trim_end_matches('s').to_string())
        .filter(|t| t.len() >= 3 && t != "none")
        .collect()
}

/// Can this member eat this food? A member's allergy matches a listed allergen
/// when either names the other ("peanut" / "peanuts", "tree nut" / "nut").
pub fn edible(m: &Member, f: &FoodItem) -> bool {
    !m.allergies.iter().any(|a| f.allergens.iter().any(|b| a == b || a.contains(b.as_str()) || b.contains(a.as_str())))
}

// ------------------------------------------------------------ pure figures

/// Days a nutrient lasts. `cooking_days` is how long cooking fuel lasts.
/// None when no member has a need for it.
pub fn days_for(key: &str, items: &[&FoodItem], members: &[Member], cooking_days: f64) -> Option<f64> {
    days_at(key, items, members, cooking_days, 1.0)
}

/// Days a nutrient lasts when each person eats `share` of their need (REDUCED_RATION for
/// reduced rations). Cooking fuel lasts `cooking_days` whatever the ration: a smaller meal is
/// assumed to take no less fuel (author, 2026-12-04, review finding 3), so at reduced rations
/// food lasts longer but the fuel does not.
pub fn days_at(key: &str, items: &[&FoodItem], members: &[Member], cooking_days: f64, share: f64) -> Option<f64> {
    let with_need: Vec<(&Member, f64)> = members.iter().filter_map(|m| m.needs.get(key).filter(|d| **d > 0.0).map(|d| (m, *d * share))).collect();
    if with_need.is_empty() {
        return None;
    }
    let amounts: Vec<(&FoodItem, f64)> = items.iter().filter_map(|f| f.total(key).map(|a| (*f, a))).collect();
    let figure = |group: &[(&Member, f64)]| -> f64 {
        let need: f64 = group.iter().map(|(_, d)| d).sum();
        let edible_by_group = |f: &FoodItem| group.iter().any(|(m, _)| edible(m, f));
        let all: f64 = amounts.iter().filter(|(f, _)| edible_by_group(f)).map(|(_, a)| a).sum();
        let no_heat: f64 = amounts.iter().filter(|(f, _)| !f.needs_heat && edible_by_group(f)).map(|(_, a)| a).sum();
        (all / need).min(cooking_days + no_heat / need)
    };
    // Every group of members (Hall's condition). Households are small; past
    // 12 people only the whole household and each person alone are checked.
    let n = with_need.len();
    let mut best = f64::INFINITY;
    if n <= 12 {
        for mask in 1u32..(1 << n) {
            let group: Vec<(&Member, f64)> = (0..n).filter(|i| mask & (1 << i) != 0).map(|i| with_need[i]).collect();
            best = best.min(figure(&group));
        }
    } else {
        best = figure(&with_need);
        for one in &with_need {
            best = best.min(figure(std::slice::from_ref(one)));
        }
    }
    Some(best)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NutrientDays {
    pub key: String,
    pub name: String,
    pub unit: String,
    pub days: Option<f64>,
    /// At reduced rations (2/3 of energy need): food lasts 1.5 times as long, cooking fuel no longer.
    pub reduced_days: Option<f64>,
    /// Foods with no data for this nutrient, of how many.
    pub no_data: usize,
    pub of: usize,
    /// Whether it can set the headline (enough of the food has data).
    pub scored: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    pub days: Option<f64>,
    pub reduced_days: Option<f64>,
    /// The nutrient that runs out first: the shortfall.
    pub limiting: Option<String>,
    pub no_data: usize,
    pub of: usize,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoodFigures {
    pub calories_and_macros: Headline,
    pub micros: Headline,
    pub nutrients: Vec<NutrientDays>,
    /// Micronutrients with too little data to score, named for the household.
    pub too_little_data: Vec<String>,
}

fn headline(rows: &[&NutrientDays]) -> Headline {
    let scored: Vec<&&NutrientDays> = rows.iter().filter(|r| r.scored && r.days.is_some()).collect();
    match scored.iter().min_by(|a, b| a.days.partial_cmp(&b.days).unwrap()) {
        Some(r) => {
            // At reduced rations another nutrient can run out first (cooking fuel is not stretched).
            let reduced_days = scored.iter().filter_map(|r| r.reduced_days).min_by(|a, b| a.partial_cmp(b).unwrap());
            Headline { days: r.days, reduced_days, limiting: Some(r.name.clone()), no_data: r.no_data, of: r.of }
        }
        None => Headline { days: None, reduced_days: None, limiting: None, no_data: 0, of: 0 },
    }
}

/// Headlines A and B for one set of food (shelf-stable, or with power).
pub fn food_figures(items: &[&FoodItem], members: &[Member], cooking_days: f64) -> FoodFigures {
    let foods: Vec<&FoodItem> = items.iter().copied().filter(|f| !f.supplement).collect();
    let row = |key: &str, name: &str, unit: &str, micro: bool| {
        let pool: Vec<&FoodItem> = if micro { items.to_vec() } else { foods.clone() };
        let days = days_for(key, &pool, members, cooking_days);
        let no_data = foods.iter().filter(|f| f.total(key).is_none()).count();
        let of = foods.len();
        let share = if of == 0 { 0.0 } else { (of - no_data) as f64 / of as f64 };
        NutrientDays {
            key: key.into(),
            name: name.into(),
            unit: unit.into(),
            days,
            reduced_days: days_at(key, &pool, members, cooking_days, REDUCED_RATION),
            no_data,
            of,
            scored: of > 0 && (!micro || share >= MIN_DATA_SHARE),
        }
    };
    let mut nutrients: Vec<NutrientDays> = MACROS.iter().map(|(k, n, u)| row(k, n, u, false)).collect();
    for (k, n, u) in crate::profile::dri::NUTRIENTS {
        if *k == "sodium_mg" {
            continue; // a limit, not a need (spec: limit warnings)
        }
        nutrients.push(row(k, n, u, true));
    }
    let a: Vec<&NutrientDays> = nutrients.iter().filter(|r| MACROS.iter().any(|(k, _, _)| *k == r.key)).collect();
    let b: Vec<&NutrientDays> = nutrients.iter().filter(|r| !MACROS.iter().any(|(k, _, _)| *k == r.key)).collect();
    let too_little_data = b.iter().filter(|r| !r.scored && r.of > 0).map(|r| r.name.clone()).collect();
    FoodFigures { calories_and_macros: headline(&a), micros: headline(&b), nutrients, too_little_data }
}

// ------------------------------------------------------------------ limits

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LimitWarning {
    pub key: String,
    pub name: String,
    /// Household intake per day if it eats from storage at its energy need.
    pub per_day: f64,
    pub unit: String,
    /// The household's combined limit per day, where one is set.
    pub limit: Option<f64>,
    pub over: bool,
    pub basis: String,
}

/// Sodium Chronic Disease Risk Reduction intake (NASEM 2019), mg/day by age.
fn sodium_cdrr(age: i32) -> f64 {
    match age {
        i32::MIN..=0 => 0.0, // no CDRR for infants
        1..=3 => 1200.0,
        4..=8 => 1500.0,
        9..=13 => 1800.0,
        _ => 2300.0,
    }
}

/// Folic acid Tolerable Upper Intake Level (IOM 1998), mcg/day by age.
fn folic_acid_ul(age: i32) -> f64 {
    match age {
        i32::MIN..=0 => 0.0,
        1..=3 => 300.0,
        4..=8 => 400.0,
        9..=13 => 600.0,
        14..=18 => 800.0,
        _ => 1000.0,
    }
}

/// Spec "Limit warnings (no days figure)": sodium, trans fat, cholesterol, folic acid.
pub fn limit_warnings(items: &[&FoodItem], members: &[Member]) -> Vec<LimitWarning> {
    let foods: Vec<&FoodItem> = items.iter().copied().filter(|f| !f.supplement).collect();
    let kcal_store: f64 = foods.iter().filter_map(|f| f.total("calories")).sum();
    let kcal_need: f64 = members.iter().filter_map(|m| m.needs.get("calories")).sum();
    if kcal_store <= 0.0 || kcal_need <= 0.0 {
        return vec![];
    }
    // Eating through the store at the household's energy need: each day uses this share of it.
    let share_per_day = kcal_need / kcal_store;
    let per_day = |key: &str, pool: &[&FoodItem]| -> f64 { pool.iter().filter_map(|f| f.total(key)).sum::<f64>() * share_per_day };
    let ages = || members.iter().filter_map(|m| m.age_years);
    let mut out = vec![];
    let na = per_day("sodium_mg", &foods);
    let na_limit: f64 = ages().map(sodium_cdrr).sum();
    out.push(LimitWarning {
        key: "sodium_mg".into(),
        name: "Sodium".into(),
        per_day: na,
        unit: "mg".into(),
        limit: (na_limit > 0.0).then_some(na_limit),
        over: na_limit > 0.0 && na > na_limit,
        basis: "Chronic Disease Risk Reduction intake (NASEM 2019)".into(),
    });
    let trans = per_day("trans_fat_g", &foods);
    let trans_limit = kcal_need * 0.01 / 9.0; // under 1% of energy (WHO 2018)
    out.push(LimitWarning {
        key: "trans_fat_g".into(),
        name: "Trans fat".into(),
        per_day: trans,
        unit: "g".into(),
        limit: Some(trans_limit),
        over: trans > trans_limit,
        basis: "Keep under 1% of calories (WHO 2018); the DRIs say as low as possible".into(),
    });
    out.push(LimitWarning {
        key: "cholesterol_mg".into(),
        name: "Cholesterol".into(),
        per_day: per_day("cholesterol_mg", &foods),
        unit: "mg".into(),
        limit: None,
        over: false,
        basis: "No set limit; the DRIs say as low as possible while eating a nutritious diet".into(),
    });
    // Folic acid includes supplements, taken as labeled (one serving per person a day).
    let fa_food = per_day("folic_acid_ug", &foods);
    let fa_supp: f64 = items.iter().filter(|f| f.supplement).filter_map(|f| f.per_serving.get("folic_acid_ug")).sum::<f64>() * members.len() as f64;
    let fa_limit: f64 = ages().map(folic_acid_ul).sum();
    out.push(LimitWarning {
        key: "folic_acid_ug".into(),
        name: "Folic acid (added)".into(),
        per_day: fa_food + fa_supp,
        unit: "mcg".into(),
        limit: (fa_limit > 0.0).then_some(fa_limit),
        over: fa_limit > 0.0 && fa_food + fa_supp > fa_limit,
        basis: "Tolerable Upper Intake Level (IOM 1998); natural folate has no limit".into(),
    });
    out
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FatQuality {
    /// Saturated fat as a percent of calories (Dietary Guidelines: under 10%).
    pub saturated_pct: Option<f64>,
    /// Omega-6 to omega-3.
    pub omega6_to_3: Option<f64>,
    /// Foods with fat data, of how many.
    pub with_data: usize,
    pub of: usize,
}

pub fn fat_quality(items: &[&FoodItem]) -> FatQuality {
    let foods: Vec<&&FoodItem> = items.iter().filter(|f| !f.supplement).collect();
    let sum = |k: &str| -> f64 { foods.iter().filter_map(|f| f.total(k)).sum() };
    let kcal = sum("calories");
    let sat = sum("saturated_fat_g");
    let n3 = sum("omega3_ala_g") + (sum("omega3_epa_mg") + sum("omega3_dha_mg")) / 1000.0;
    let n6 = sum("omega6_la_g");
    FatQuality {
        saturated_pct: (kcal > 0.0).then(|| sat * 9.0 / kcal * 100.0),
        omega6_to_3: (n3 > 0.0).then(|| n6 / n3),
        with_data: foods.iter().filter(|f| f.total("saturated_fat_g").is_some()).count(),
        of: foods.len(),
    }
}

// ------------------------------------------------------------------- water

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Water {
    pub stored_gal: f64,
    /// Empty capacity counts as capacity, never as water.
    pub capacity_gal: f64,
    /// Water needed to prepare the food on hand.
    pub prep_gal: f64,
    pub days: Option<f64>,
    /// Filter capacity left, shown separately (spec).
    pub filter_gal: f64,
    pub filter_days: Option<f64>,
    pub per_person_day_gal: f64,
}

pub fn water(stored_gal: f64, capacity_gal: f64, filter_gal: f64, foods: &[&FoodItem], members: usize) -> Water {
    let prep: f64 = foods.iter().filter_map(|f| f.servings.map(|s| s * f.water_gal_per_serving)).sum();
    let need = members as f64 * WATER_GAL_PER_PERSON_DAY;
    Water {
        stored_gal,
        capacity_gal,
        prep_gal: prep,
        days: (need > 0.0).then(|| (stored_gal - prep).max(0.0) / need),
        filter_gal,
        filter_days: (need > 0.0).then(|| filter_gal / need),
        per_person_day_gal: WATER_GAL_PER_PERSON_DAY,
    }
}

/// The highest rung a number of days reaches.
pub fn rung_for(days: f64) -> Option<&'static str> {
    RUNGS.iter().rev().find(|(d, _)| days + 1e-9 >= *d as f64).map(|(_, n)| *n)
}

// --------------------------------------------------------------- lifelines

#[derive(Deserialize)]
struct LifelineFile {
    lifelines: Vec<LifelineSpec>,
}

#[derive(Deserialize, Clone)]
pub struct LifelineSpec {
    pub id: String,
    pub name: String,
    pub maslow_tier: i64,
    #[serde(default)]
    pub computed: Vec<String>,
    #[serde(rename = "match")]
    pub rules: Vec<Rule>,
}

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub category: i64,
    #[serde(default)]
    pub sub: Option<Vec<String>>,
    #[serde(default)]
    pub field: Option<FieldRule>,
}

#[derive(Deserialize, Clone)]
pub struct FieldRule {
    pub key: String,
    #[serde(rename = "in")]
    pub values: Vec<String>,
}

pub fn lifeline_specs() -> Vec<LifelineSpec> {
    static JSON: &str = include_str!("../../../data/reference/lifelines.json");
    serde_json::from_str::<LifelineFile>(JSON).expect("data/reference/lifelines.json").lifelines
}

impl Rule {
    pub fn matches(&self, category: i64, sub: Option<&str>, attrs: &serde_json::Value) -> bool {
        if category != self.category {
            return false;
        }
        if let Some(subs) = &self.sub {
            if !sub.is_some_and(|s| subs.iter().any(|x| x == s)) {
                return false;
            }
        }
        if let Some(f) = &self.field {
            let v = attrs.get(&f.key).and_then(|v| v.as_str()).unwrap_or("");
            if !f.values.iter().any(|x| x == v) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LifelineItem {
    pub product_id: String,
    pub name: String,
    pub critical: bool,
    pub on_hand: f64,
    pub days: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lifeline {
    pub id: String,
    pub name: String,
    pub maslow_tier: i64,
    pub days: Option<f64>,
    /// What sets the figure.
    pub limiting: Option<String>,
    /// The worked-out figures behind it (Energy: cooking, heating and lighting fuel), each with
    /// its days or what is still needed, so none goes unseen.
    pub figures: Vec<Figure>,
    pub rung: Option<String>,
    /// "ok", "low" (under the target rung), "out" (under 72 hours) or "unmeasured".
    pub status: String,
    /// Critical products with no use rate: they can't be counted in days yet.
    pub critical_unrated: Vec<String>,
    pub items: Vec<LifelineItem>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Figure {
    pub name: String,
    pub days: Option<f64>,
    pub note: Option<String>,
}

pub fn status_for(days: Option<f64>, target_days: i64) -> &'static str {
    match days {
        None => "unmeasured",
        Some(d) if d < 3.0 => "out",
        Some(d) if d + 1e-9 < target_days as f64 => "low",
        Some(_) => "ok",
    }
}

/// A lifeline's figure: the fewest days among critical items with a rate and the computed figures.
pub fn lifeline(spec: &LifelineSpec, items: Vec<LifelineItem>, computed: &[(String, Option<f64>)], target_days: i64) -> Lifeline {
    let mut candidates: Vec<(String, f64)> = computed.iter().filter_map(|(n, d)| d.map(|d| (n.clone(), d))).collect();
    for i in items.iter().filter(|i| i.critical) {
        if let Some(d) = i.days {
            candidates.push((i.name.clone(), d));
        }
    }
    let low = candidates.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).cloned();
    let days = low.as_ref().map(|l| l.1);
    Lifeline {
        id: spec.id.clone(),
        name: spec.name.clone(),
        maslow_tier: spec.maslow_tier,
        days,
        limiting: low.map(|l| l.0),
        figures: vec![],
        rung: days.and_then(rung_for).map(String::from),
        status: status_for(days, target_days).into(),
        critical_unrated: items.iter().filter(|i| i.critical && i.days.is_none()).map(|i| i.name.clone()).collect(),
        items,
    }
}

// ------------------------------------------------------------ from the database

/// Household members with their daily needs. Members whose profile is too
/// incomplete for an energy figure are returned by name in the second list.
pub fn load_members(conn: &Connection, today: &str) -> Result<(Vec<Member>, Vec<String>), InvError> {
    let people = crate::household::list(conn, today).map_err(|e| InvError::Invalid(e.to_string()))?;
    let (mut members, mut incomplete) = (vec![], vec![]);
    for p in people {
        let n = crate::household::needs(conn, &p.id, today).map_err(|e| InvError::Invalid(e.to_string()))?;
        let Some(kcal) = n.energy.kcal else {
            // Name what is missing, so the household knows what to fill in (walk-through, 2026-12-08).
            incomplete.push(if n.energy.missing.is_empty() { p.name.clone() } else { format!("{} (needs {})", p.name, n.energy.missing.join(", ").to_lowercase()) });
            continue;
        };
        let mut needs = HashMap::from([("calories".to_string(), kcal)]);
        if let Some(m) = &n.macros {
            needs.insert("protein_g".into(), m.protein_g);
            // Fat and carbohydrate: the low end of the acceptable range is the need.
            if let Some((lo, _)) = m.fat_g {
                needs.insert("total_fat_g".into(), lo);
            }
            if let Some((lo, _)) = m.carbs_g {
                needs.insert("carbs_g".into(), lo);
            }
        }
        if p.age_years.unwrap_or(0) >= 1 {
            needs.insert("fiber_g".into(), kcal / 1000.0 * FIBER_G_PER_1000_KCAL);
        }
        if let Some(mi) = &n.micros {
            for need in &mi.needs {
                needs.insert(need.key.clone(), need.amount);
            }
        }
        let life_stage = n.micros.as_ref().map(|m| m.life_stage.clone());
        let ul = life_stage.as_deref().map(crate::profile::dri::upper_limits).unwrap_or_default();
        members.push(Member { id: p.id.clone(), name: p.name.clone(), age_years: p.age_years, needs, allergies: p.allergies.as_deref().map(tokens).unwrap_or_default(), life_stage, ul });
    }
    Ok((members, incomplete))
}

pub(crate) fn num(v: &serde_json::Value, key: &str) -> Option<f64> {
    match v.get(key)? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// One product with its countable on-hand (eligible lots only).
pub(crate) struct Stocked {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) code: i64,
    pub(crate) sub: Option<String>,
    pub(crate) attrs: serde_json::Value,
    pub(crate) critical: bool,
    pub(crate) countable: f64,
    /// Usable stock held as the giving reserve (not counted for the household).
    pub(crate) reserve: f64,
    /// Calories that expire inside a horizon, for the 5-year check: (on hand, latest usable date).
    pub(crate) lots: Vec<(f64, Option<time::Date>)>,
}

/// Every active product, with what can be counted today: lots not held as a
/// giving reserve, not past use-by, not past best-by plus the grace period.
pub(crate) fn stocked(conn: &Connection, today: time::Date) -> Result<Vec<Stocked>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.brand, c.code, s.name, p.attributes, p.critical
         FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1 ORDER BY p.name",
    )?;
    let products = stmt
        .query_map([], |r| {
            let brand: Option<String> = r.get(2)?;
            let name: String = r.get(1)?;
            Ok((
                r.get::<_, String>(0)?,
                brand.map(|b| format!("{b} {name}")).unwrap_or(name),
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)? == 1,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut lots = conn.prepare(
        "SELECT l.on_hand, l.expires_on, l.date_type, COALESCE(l.held_for, p.held_for)
         FROM lot_on_hand l JOIN product p ON p.id = l.product_id WHERE l.product_id = ?1 AND l.on_hand > 1e-9",
    )?;
    let mut out = vec![];
    for (id, name, code, sub, attrs, critical) in products {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let grace = num(&attrs, "grace_days").unwrap_or(0.0) as i64;
        let rows = lots
            .query_map([&id], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut countable = 0.0;
        let mut reserve = 0.0;
        let mut kept = vec![];
        for (on_hand, expires, date_type, held_for) in rows {
            let last_good = match (expires.as_deref().and_then(|e| parse_date(e).ok()), date_type.as_str()) {
                (Some(e), "use_by") => Some(e),
                (Some(e), "best_by") => Some(e + time::Duration::days(grace)),
                _ => None,
            };
            if last_good.is_some_and(|d| d < today) {
                continue;
            }
            if held_for == "giving_reserve" {
                reserve += on_hand;
                continue;
            }
            countable += on_hand;
            kept.push((on_hand, last_good));
        }
        // Set aside for repair: owned, but not ready (user decision 2026-11-20).
        countable = (countable - crate::inventory::repairs::open_quantity(conn, &id)?).max(0.0);
        out.push(Stocked { id, name, code, sub, attrs, critical, countable, reserve, lots: kept });
    }
    Ok(out)
}

/// A food item counting only its giving-reserve stock.
fn reserve_food(s: &Stocked) -> FoodItem {
    let mut f = food_item(s);
    let per_unit = if s.code == 2 { num(&s.attrs, "units_per_package").or(Some(1.0)) } else { num(&s.attrs, "servings_per_container") };
    f.servings = per_unit.map(|u| s.reserve * u);
    f
}

fn is_food(s: &Stocked) -> bool {
    s.code == 1 && !matches!(s.sub.as_deref(), Some("Water") | Some("Filters"))
}

pub(crate) fn food_item(s: &Stocked) -> FoodItem {
    let supplement = s.code == 2;
    let per_unit = if supplement { num(&s.attrs, "units_per_package").or(Some(1.0)) } else { num(&s.attrs, "servings_per_container") };
    let per_serving = crate::usda::nutrition(&s.attrs).per_serving.into_iter().filter_map(|v| v.amount.map(|a| (v.key, a))).collect();
    let yes = |k: &str| s.attrs.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    FoodItem {
        product_id: s.id.clone(),
        name: s.name.clone(),
        servings: per_unit.map(|u| s.countable * u),
        per_serving,
        needs_power: matches!(s.attrs.get("storage_type").and_then(|v| v.as_str()), Some("Refrigerated") | Some("Frozen")),
        needs_heat: yes("needs_heat"),
        allergens: s.attrs.get("allergens").and_then(|v| v.as_str()).map(tokens).unwrap_or_default(),
        water_gal_per_serving: num(&s.attrs, "water_per_serving_floz").unwrap_or(0.0) / 128.0,
        supplement,
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cooking {
    pub meals: f64,
    pub days: Option<f64>,
    pub meals_per_day: f64,
    /// Foods that need heat (they count only while cooking fuel lasts).
    pub foods_needing_heat: usize,
    /// Days of heating and of lighting, from the fuel heaters and lights burn (author, 2026-12-07);
    /// None when no heater (light) has its rate and hours a day.
    pub heating_days: Option<f64>,
    pub lighting_days: Option<f64>,
    /// What is still needed when heating (lighting) has no days figure.
    pub heating_note: Option<String>,
    /// Each fuel's answer in one sentence (inventory::fuel::answer_all).
    pub answers: Vec<String>,
    pub lighting_note: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StockTarget {
    pub name: String,
    pub unit: String,
    /// What the household needs for the target rung.
    pub need: f64,
    /// The giving reserve on top (spec, Compassion budget: 10% for food, water,
    /// hygiene and basic medicine; 0 elsewhere).
    pub reserve: f64,
    /// Household stock (giving reserve not counted).
    pub have: f64,
    /// Stock held as the giving reserve.
    pub reserve_have: f64,
    /// Still to get: need + reserve - everything held.
    pub gap: f64,
}

/// The giving reserve: 10% on top of stock targets for food, water, hygiene and basic medicine.
pub const GIVING_RESERVE_SHARE: f64 = 0.10;

fn stock_target(name: String, unit: String, need: f64, reserve: f64, have: f64, reserve_have: f64) -> StockTarget {
    StockTarget { gap: (need + reserve - have - reserve_have).max(0.0), name, unit, need, reserve, have, reserve_have }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RungStatus {
    pub days: i64,
    pub name: String,
    /// Lifelines that reach this rung, of the measured ones.
    pub reached: usize,
    pub measured: usize,
    pub achieved: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Readiness {
    pub members: usize,
    pub incomplete_profiles: Vec<String>,
    pub shelf_stable: FoodFigures,
    pub with_power: FoodFigures,
    pub water: Water,
    pub cooking: Cooking,
    pub limits: Vec<LimitWarning>,
    pub fat_quality: FatQuality,
    /// Foods counted as unknown because servings per container is missing.
    pub unknown_servings: Vec<String>,
    pub lifelines: Vec<Lifeline>,
    pub target_days: i64,
    pub ladder: Vec<RungStatus>,
    /// The highest rung every measured lifeline reaches.
    pub household_rung: Option<String>,
    pub targets: Vec<StockTarget>,
    /// Share of counted food calories that expire inside 5 years (the 5-year rung counts rotation separately).
    pub expiring_within_5y_pct: Option<f64>,
}

pub fn target_days(conn: &Connection) -> Result<i64, InvError> {
    use rusqlite::OptionalExtension;
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'target_rung_days'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.parse().ok()).filter(|d| RUNGS.iter().any(|(r, _)| r == d)).unwrap_or(DEFAULT_TARGET_DAYS))
}

pub fn compute(conn: &Connection, today_s: &str) -> Result<Readiness, InvError> {
    let today = parse_date(today_s)?;
    let target = target_days(conn)?;
    let (members, incomplete_profiles) = load_members(conn, today_s)?;
    let all = stocked(conn, today)?;

    let foods: Vec<FoodItem> = all.iter().filter(|s| is_food(s) || (s.code == 2 && s.sub.as_deref() == Some("Supplements"))).map(food_item).collect();
    let unknown_servings = foods.iter().filter(|f| !f.supplement && f.servings.is_none()).map(|f| f.name.clone()).collect();

    // Cooking fuel: containers × meals per container ÷ cooked meals a day. Meals per container is
    // the household's own count, or else the fuel in each container ÷ the fuel one meal takes on
    // the household's stove (Inventory › Fuel & Heating, author 2026-12-05).
    // Heaters and lights draw on the same fuel (author, 2026-12-07): a fuel's meals shrink by the
    // share of it that goes to cooking, with everything that burns it running (inventory::fuel).
    let stoves = inventory::stoves::stoves(conn)?;
    let fuel_stock: Vec<inventory::fuel::Stock> = all
        .iter()
        .filter(|s| s.code == 3 && matches!(s.sub.as_deref(), Some("Cooking") | Some("Fuel")) && !inventory::stoves::is_stove(&s.attrs))
        .filter(|s| s.attrs.get("fuel_type").is_some() || s.attrs.get("meals_per_canister").is_some())
        .map(|s| (s.id.clone(), s.name.clone(), s.attrs.clone(), s.countable))
        .collect();
    let (containers, mut fuel_lines) = inventory::fuel::summarize(&inventory::stoves::table(conn)?, &stoves, &fuel_stock);
    inventory::stoves::hold_back(conn, &inventory::stoves::table(conn)?, &mut fuel_lines)?;
    inventory::fuel::answer_all(&mut fuel_lines, &containers, &stoves, target);
    // Fuel kept for leaving is not there for cooking.
    let left = |l: &inventory::fuel::FuelLine| if l.reserve > 0.0 { l.stock.max(0.0) / (l.stock.max(0.0) + l.reserve) } else { 1.0 };
    let share = |f: &Option<String>| fuel_lines.iter().find(|l| Some(&l.fuel_type) == f.as_ref()).map(|l| l.cooking_share() * left(l)).unwrap_or(1.0);
    let meals: f64 = containers.iter().filter_map(|c| c.meals_each.map(|m| m * c.containers * share(&c.fuel_type))).sum();
    // Fuel on hand, not stoves kept as products (author, 2026-12-07).
    // Fuel kept under Utilities › Fuel counts too, when a cooking stove burns it (a stove alone is not fuel).
    let has_cooking = all.iter().any(|s| s.code == 3 && s.sub.as_deref() == Some("Cooking") && s.countable > 0.0 && !inventory::stoves::is_stove(&s.attrs))
        || fuel_stock.iter().any(|(_, _, a, n)| *n > 0.0 && stoves.iter().any(|s| s.purpose == "cook" && s.fuel_type.as_deref() == a.get("fuel_type").and_then(|v| v.as_str())));
    // One engine (author, 2026-12-10): cooking days are the fuel's days on Fuel & Heating (minutes a day ×
    // the stove's rate, with everything that burns the fuel running); a canister counted only by the
    // household's own meals per canister, with no fuel type, falls back to meals ÷ cooked meals a day.
    let cooking_days = inventory::fuel::days_for(&fuel_lines, "cook").unwrap_or(meals / COOKED_MEALS_PER_DAY);
    // A heater or light in Inventory that burns fuel but is not counted yet: say what to fill in.
    let uncounted = |sub: &str| -> (Option<String>, Option<String>) {
        let names: Vec<String> = all
            .iter()
            .filter(|s| s.code == 3 && s.sub.as_deref() == Some(sub))
            .filter(|s| s.attrs.get("burns_fuel").and_then(|v| v.as_bool()) == Some(true) || s.attrs.get("fuel_type").is_some())
            .filter(|s| !stoves.iter().any(|b| b.product_id.as_deref() == Some(s.id.as_str())))
            .map(|s| s.name.clone())
            .collect();
        // Items there with no fuel said at all (an electric heater, or a fuel heater whose fuel was never chosen).
        let unsaid: Vec<String> = all
            .iter()
            .filter(|s| s.code == 3 && s.sub.as_deref() == Some(sub) && s.countable > 0.0)
            .filter(|s| s.attrs.get("burns_fuel").and_then(|v| v.as_bool()) != Some(true) && s.attrs.get("fuel_type").is_none())
            .filter(|s| !stoves.iter().any(|b| b.product_id.as_deref() == Some(s.id.as_str())))
            .map(|s| s.name.clone())
            .collect();
        let a = (!names.is_empty()).then(|| {
            format!("{} {} in Inventory but not counted: open {} and pick it from the list of common burners (or choose its Fuel type), then enter the hours a day you would run it.",
                names.join(", "), if names.len() == 1 { "is" } else { "are" }, if names.len() == 1 { "it" } else { "each" })
        });
        let b = (!unsaid.is_empty()).then(|| {
            format!("Inventory has {} under {sub} with no fuel chosen: any that burns fuel, open it, set Burns fuel to Yes and pick it from the list of common burners.",
                unsaid.join(", "))
        });
        (a, b)
    };
    // With no heater (light) counted at all, the uncounted product is the whole story.
    // Items there with no fuel chosen are added after, so the "add one" help stays.
    let join = |a: Option<String>, (b, c): (Option<String>, Option<String>), purpose: &str| {
        // Heat (light) already measured: items with no fuel chosen are likely electric; say nothing.
        let c = c.filter(|_| a.is_some());
        let main = match (a, b) {
            (Some(_), Some(b)) if !stoves.iter().any(|s| s.purpose == purpose) => Some(b),
            (Some(a), Some(b)) => Some(format!("{b} {a}")),
            (a, b) => a.or(b),
        };
        match (main, c) {
            (Some(m), Some(c)) => Some(format!("{m} {c}")),
            (m, c) => m.or(c),
        }
    };
    let cooking = Cooking {
        meals,
        days: has_cooking.then_some(cooking_days),
        meals_per_day: COOKED_MEALS_PER_DAY,
        foods_needing_heat: foods.iter().filter(|f| f.needs_heat && f.servings.unwrap_or(0.0) > 0.0).count(),
        heating_days: inventory::fuel::days_for(&fuel_lines, "heat"),
        lighting_days: inventory::fuel::days_for(&fuel_lines, "light"),
        answers: fuel_lines.iter().filter_map(|l| l.answer.clone()).collect(),
        heating_note: join(inventory::fuel::why_unmeasured(&stoves, &fuel_lines, "heat"), uncounted("Heating and cooling"), "heat"),
        lighting_note: join(inventory::fuel::why_unmeasured(&stoves, &fuel_lines, "light"), uncounted("Lighting"), "light"),
    };

    let shelf: Vec<&FoodItem> = foods.iter().filter(|f| !f.needs_power).collect();
    let every: Vec<&FoodItem> = foods.iter().collect();
    let shelf_stable = food_figures(&shelf, &members, cooking_days);
    let with_power = food_figures(&every, &members, cooking_days);

    // Water: counted in one place (inventory::water), group by group, so Inventory › Water,
    // Readiness, the bug-out check and the reports always agree. Filters: rated minus used.
    let (stored, capacity) = inventory::water::totals(conn, today_s)?;
    let filters: f64 = all
        .iter()
        .filter(|s| s.code == 1 && s.sub.as_deref() == Some("Filters"))
        .filter_map(|s| num(&s.attrs, "rated_gal").map(|r| (r - num(&s.attrs, "used_gal").unwrap_or(0.0)).max(0.0) * s.countable))
        .sum();
    let water = water(stored, capacity, filters, &shelf, members.len());

    // Lifelines.
    let mut lifelines = vec![];
    for spec in lifeline_specs() {
        let mut items = vec![];
        for s in all.iter().filter(|s| spec.rules.iter().any(|r| r.matches(s.code, s.sub.as_deref(), &s.attrs))) {
            if spec.computed.iter().any(|c| c == "food") && (is_food(s) || s.sub.as_deref() == Some("Water") || s.sub.as_deref() == Some("Filters")) {
                continue; // counted by the food and water figures
            }
            let flow = inventory::flow(conn, &s.id, today_s)?;
            let days = if flow.burn_rate_containers.is_some_and(|b| b > 0.0) {
                Some(s.countable / (flow.burn_rate_containers.unwrap() / 7.0))
            } else if s.critical && s.countable <= 1e-9 {
                Some(0.0) // a critical item that's out is out, rate or not
            } else {
                None
            };
            items.push(LifelineItem { product_id: s.id.clone(), name: s.name.clone(), critical: s.critical, on_hand: s.countable, days });
        }
        let mut computed = vec![];
        for c in &spec.computed {
            match c.as_str() {
                "food" => computed.push(("Food (calories and macros)".to_string(), shelf_stable.calories_and_macros.days)),
                "water" => computed.push(("Water".to_string(), water.days)),
                "cooking_fuel" if cooking.foods_needing_heat > 0 || has_cooking => computed.push(("Cooking fuel".to_string(), Some(cooking_days))),
                "heating_fuel" if cooking.heating_days.is_some() => computed.push(("Heating fuel".to_string(), cooking.heating_days)),
                "lighting_fuel" if cooking.lighting_days.is_some() => computed.push(("Lighting fuel".to_string(), cooking.lighting_days)),
                _ => {}
            }
        }
        let mut l = lifeline(&spec, items, &computed, target);
        for c in &spec.computed {
            let f = |name: &str, days: Option<f64>, note: Option<String>| Figure { name: name.into(), days, note };
            match c.as_str() {
                "cooking_fuel" => l.figures.push(f(
                    "Cooking fuel",
                    has_cooking.then_some(cooking_days),
                    (!has_cooking).then(|| "No cooking fuel or stove entered yet: add one on Fuel & Heating.".to_string()),
                )),
                "heating_fuel" => l.figures.push(f("Heating fuel", cooking.heating_days, cooking.heating_note.clone())),
                "lighting_fuel" => l.figures.push(f("Lighting fuel", cooking.lighting_days, cooking.lighting_note.clone())),
                _ => {}
            }
        }
        lifelines.push(l);
    }

    let measured: Vec<f64> = lifelines.iter().filter_map(|l| l.days).collect();
    let ladder = RUNGS
        .iter()
        .map(|(d, n)| {
            let reached = measured.iter().filter(|x| **x + 1e-9 >= *d as f64).count();
            RungStatus { days: *d, name: n.to_string(), reached, measured: measured.len(), achieved: !measured.is_empty() && reached == measured.len() }
        })
        .collect::<Vec<_>>();
    let household_rung = ladder.iter().rev().find(|r| r.achieved).map(|r| r.name.clone());

    // Stock targets for the target rung.
    let t = target as f64;
    let mut targets = vec![];
    for (key, name, unit) in MACROS {
        let need: f64 = members.iter().filter_map(|m| m.needs.get(*key)).sum::<f64>() * t;
        if need > 0.0 {
            let have: f64 = shelf.iter().filter(|f| !f.supplement).filter_map(|f| f.total(key)).sum();
            let reserve_have: f64 = all.iter().filter(|s| is_food(s) && s.reserve > 0.0).filter_map(|s| reserve_food(s).total(key)).sum();
            targets.push(stock_target(name.to_string(), unit.to_string(), need, need * GIVING_RESERVE_SHARE, have, reserve_have));
        }
    }
    if !members.is_empty() {
        let need = members.len() as f64 * WATER_GAL_PER_PERSON_DAY * t + water.prep_gal;
        let reserve_have: f64 = all.iter().filter(|s| s.code == 1 && s.sub.as_deref() == Some("Water")).filter_map(|s| num(&s.attrs, "filled_gal").map(|g| g * s.reserve)).sum();
        targets.push(stock_target("Water".into(), "gal".into(), need, need * GIVING_RESERVE_SHARE, stored, reserve_have));
    }
    for l in &lifelines {
        for i in l.items.iter().filter(|i| i.critical) {
            if targets.iter().any(|x| x.name == i.name) {
                continue;
            }
            let flow = inventory::flow(conn, &i.product_id, today_s)?;
            if let Some(b) = flow.burn_rate_containers.filter(|b| *b > 0.0) {
                let need = b / 7.0 * t + flow.safety_stock;
                let unit: String = conn.query_row("SELECT unit FROM product WHERE id = ?1", params![i.product_id], |r| r.get(0))?;
                let s = all.iter().find(|s| s.id == i.product_id);
                let basic = s.is_some_and(|s| s.code == 2 || (s.code == 8 && s.sub.as_deref() == Some("Personal hygiene")));
                let share = if basic { GIVING_RESERVE_SHARE } else { 0.0 };
                targets.push(stock_target(i.name.clone(), unit, need, need * share, i.on_hand, s.map(|s| s.reserve).unwrap_or(0.0)));
            }
        }
    }

    // 5-year rung: how much counted food expires inside the horizon.
    let horizon = today + time::Duration::days(1825);
    let (mut kcal_all, mut kcal_soon) = (0.0, 0.0);
    for s in all.iter().filter(|s| is_food(s)) {
        let f = food_item(s);
        let per_unit = num(&s.attrs, "servings_per_container").unwrap_or(0.0) * f.per_serving.get("calories").copied().unwrap_or(0.0);
        for (q, last) in &s.lots {
            kcal_all += q * per_unit;
            if last.is_some_and(|d| d < horizon) {
                kcal_soon += q * per_unit;
            }
        }
    }

    Ok(Readiness {
        members: members.len(),
        incomplete_profiles,
        limits: limit_warnings(&shelf, &members),
        fat_quality: fat_quality(&shelf),
        shelf_stable,
        with_power,
        water,
        cooking,
        unknown_servings,
        lifelines,
        target_days: target,
        ladder,
        household_rung,
        targets,
        expiring_within_5y_pct: (kcal_all > 0.0).then(|| kcal_soon / kcal_all * 100.0),
    })
}

#[cfg(test)]
mod tests;
pub mod balance;
