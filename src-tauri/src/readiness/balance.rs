//! Nutrition balance (author, 2026-12-07): "a report that lays out nutrition thresholds for baseline
//! requirements for the households and what our food inventory has brought in, so we can pinpoint
//! deficiencies and excesses, and then ... what this might cause and what food sources from our
//! inventory library we should have to rescue the deficiency from or cut down or better space out to
//! reduce excess on." Answer to the four parts: "All four, a b c and d".
//!
//! ```text
//!   eating from storage at each person's energy need:
//!     the store's nutrient per kcal × the person's kcal a day = what the person takes in a day
//!   against the person's RDA or AI (data/reference/dri-rda-ai.tsv) ─► short when under 100%   (d)
//!   against the person's UL (data/reference/dri-ul.tsv)             ─► over when above it       (b)
//!   short ─► the foods on hand richest in it, and USDA foods to buy                              (a)
//!   over  ─► the foods on hand that supply most of it: eat less of them, or spread them out      (b)
//!   each  ─► what too little or too much can cause (data/reference/nutrient-effects.json)        (c)
//! ```
//!
//! Supplements are left out: they are taken by the dose, not eaten with the food (folic acid from
//! supplements is in Limits). A UL that applies to one form only (vitamin A, E, niacin, folate,
//! magnesium) is shown with its form but not compared, since labels do not split the forms.

use super::{FoodItem, Member};
use crate::inventory::InvError;
use crate::profile::dri;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct EffectSource {
    pub title: String,
    pub publisher: String,
    pub url: String,
    pub reviewed: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Effect {
    pub too_little: Option<String>,
    pub too_much: Option<String>,
    pub source: EffectSource,
}

#[derive(Deserialize)]
struct EffectsFile {
    nutrients: HashMap<String, Effect>,
}

pub fn effects() -> &'static HashMap<String, Effect> {
    static F: OnceLock<HashMap<String, Effect>> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str::<EffectsFile>(include_str!("../../../data/reference/nutrient-effects.json")).expect("nutrient-effects.json").nutrients)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonLine {
    pub name: String,
    pub need: Option<f64>,
    pub intake: f64,
    /// Intake as a percent of need.
    pub pct: Option<f64>,
    pub ul: Option<f64>,
    pub over: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoodAmount {
    pub name: String,
    /// Per serving (foods on hand) or per 100 g (USDA foods to buy).
    pub amount: f64,
    /// Per serving, as a percent of the household's daily need.
    pub pct_of_need: Option<f64>,
    /// Share of the store's total of this nutrient, percent.
    pub share: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NutrientBalance {
    pub key: String,
    pub name: String,
    pub unit: String,
    pub need: f64,
    pub intake: f64,
    pub pct: Option<f64>,
    /// Under 100% of the household's need.
    pub short: bool,
    /// People whose intake is over their UL.
    pub over: Vec<String>,
    /// Why the UL is not compared (one form only).
    pub ul_form: Option<String>,
    pub people: Vec<PersonLine>,
    pub richest_on_hand: Vec<FoodAmount>,
    pub biggest_sources: Vec<FoodAmount>,
    pub to_buy: Vec<FoodAmount>,
    pub effect: Option<Effect>,
    pub foods_with_data: usize,
    pub foods: usize,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub people: Vec<String>,
    /// People left out: no energy need yet (Household).
    pub left_out: Vec<String>,
    pub nutrients: Vec<NutrientBalance>,
}

/// Amount of a nutrient in one serving; folate as DFE (food folate + 1.7 × folic acid).
fn per_serving(f: &FoodItem, key: &str) -> Option<f64> {
    if key == "folate_ug" {
        let a = f.per_serving.get("folate_food_ug");
        let b = f.per_serving.get("folic_acid_ug");
        return (a.is_some() || b.is_some()).then(|| a.unwrap_or(&0.0) + 1.7 * b.unwrap_or(&0.0));
    }
    f.per_serving.get(key).copied()
}

/// USDA foods richest in a nutrient per 100 g: something to buy. Spices, herbs and baby foods are left
/// out (no one stores them to eat by the plate).
fn to_buy(key: &str, n: usize) -> Vec<FoodAmount> {
    let t = crate::usda::table();
    let col = |k: &str| t.keys.iter().position(|x| x == k);
    let (a, b) = if key == "folate_ug" { (col("folate_food_ug"), col("folic_acid_ug")) } else { (col(key), None) };
    let Some(a) = a else { return vec![] };
    let mut v: Vec<(&str, f64)> = t
        .foods
        .iter()
        .filter(|f| !f.category.contains("Spices") && !f.category.contains("Baby"))
        .filter_map(|f| {
            let x = f.values.get(a).copied().flatten()? + b.and_then(|b| f.values.get(b).copied().flatten()).unwrap_or(0.0) * 1.7;
            (x > 0.0).then_some((f.description.as_str(), x))
        })
        .collect();
    v.sort_by(|x, y| y.1.total_cmp(&x.1));
    v.into_iter().take(n).map(|(d, x)| FoodAmount { name: d.to_string(), amount: x, pct_of_need: None, share: None }).collect()
}

/// The balance of the store against the people, nutrient by nutrient. Pure, for the tests.
pub fn balance(items: &[&FoodItem], members: &[Member], with_usda: bool) -> Vec<NutrientBalance> {
    let foods: Vec<&FoodItem> = items.iter().copied().filter(|f| !f.supplement && f.servings.unwrap_or(0.0) > 0.0).collect();
    let kcal_store: f64 = foods.iter().filter_map(|f| f.total("calories")).sum();
    let eaters: Vec<&Member> = members.iter().filter(|m| m.needs.contains_key("calories")).collect();
    if kcal_store <= 0.0 || eaters.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for (key, name, unit) in dri::NUTRIENTS {
        let with: Vec<&FoodItem> = foods.iter().copied().filter(|f| per_serving(f, key).is_some()).collect();
        let total: f64 = with.iter().filter_map(|f| f.total(key)).sum();
        let per_kcal = total / kcal_store;
        let form = dri::ul_form(key);
        let people: Vec<PersonLine> = eaters
            .iter()
            .map(|m| {
                let intake = per_kcal * m.needs["calories"];
                let need = m.needs.get(*key).copied();
                let ul = m.ul.get(*key).copied();
                PersonLine {
                    name: m.name.clone(),
                    pct: need.filter(|n| *n > 0.0).map(|n| intake / n * 100.0),
                    over: form.is_none() && ul.is_some_and(|u| intake > u),
                    need,
                    intake,
                    ul,
                }
            })
            .collect();
        let need: f64 = people.iter().filter_map(|p| p.need).sum();
        let intake: f64 = people.iter().map(|p| p.intake).sum();
        let pct = (need > 0.0).then(|| intake / need * 100.0);
        let mut richest: Vec<FoodAmount> = with
            .iter()
            .filter_map(|f| {
                let a = per_serving(f, key)?;
                (a > 0.0).then(|| FoodAmount { name: f.name.clone(), amount: a, pct_of_need: (need > 0.0).then(|| a / need * 100.0), share: None })
            })
            .collect();
        richest.sort_by(|a, b| b.amount.total_cmp(&a.amount));
        richest.truncate(3);
        let mut biggest: Vec<FoodAmount> = with
            .iter()
            .filter_map(|f| {
                let t = f.total(key)?;
                (t > 0.0 && total > 0.0).then(|| FoodAmount { name: f.name.clone(), amount: per_serving(f, key).unwrap_or(0.0), pct_of_need: None, share: Some(t / total * 100.0) })
            })
            .collect();
        biggest.sort_by(|a, b| b.share.unwrap_or(0.0).total_cmp(&a.share.unwrap_or(0.0)));
        biggest.truncate(3);
        let short = pct.is_some_and(|p| p < 100.0);
        out.push(NutrientBalance {
            key: key.to_string(),
            name: name.to_string(),
            unit: unit.to_string(),
            need,
            intake,
            pct,
            short,
            over: people.iter().filter(|p| p.over).map(|p| p.name.clone()).collect(),
            ul_form: form.map(String::from),
            to_buy: if short && with_usda { to_buy(key, 5) } else { vec![] },
            people,
            richest_on_hand: richest,
            biggest_sources: biggest,
            effect: effects().get(*key).cloned(),
            foods_with_data: with.len(),
            foods: foods.len(),
        });
    }
    out
}

pub fn compute(conn: &Connection, today: &str) -> Result<Balance, InvError> {
    let date = time::Date::parse(today, &time::format_description::well_known::Iso8601::DATE).map_err(|e| InvError::Invalid(e.to_string()))?;
    let (members, left_out) = super::load_members(conn, today)?;
    let items: Vec<FoodItem> = super::stocked(conn, date)?.iter().filter(|s| super::is_food(s)).map(super::food_item).collect();
    let refs: Vec<&FoodItem> = items.iter().collect();
    Ok(Balance { people: members.iter().map(|m| m.name.clone()).collect(), left_out, nutrients: balance(&refs, &members, true) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn food(name: &str, servings: f64, per: &[(&str, f64)]) -> FoodItem {
        FoodItem { product_id: name.into(), name: name.into(), servings: Some(servings), per_serving: per.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Default::default() }
    }
    fn person(name: &str, kcal: f64, stage: &str, needs: &[(&str, f64)]) -> Member {
        let mut n: HashMap<String, f64> = needs.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        n.insert("calories".into(), kcal);
        Member { id: name.into(), name: name.into(), needs: n, life_stage: Some(stage.into()), ul: dri::upper_limits(stage), ..Default::default() }
    }

    #[test]
    fn the_upper_limits_table_reads_by_life_stage() {
        let a = dri::upper_limits("male_19_30");
        assert_eq!(a["vitamin_d_ug"], 100.0);
        assert_eq!(a["iron_mg"], 45.0);
        assert!(!a.contains_key("vitamin_k_ug")); // no UL set
        let baby = dri::upper_limits("infant_0_6m");
        assert_eq!(baby["zinc_mg"], 4.0);
        assert!(!baby.contains_key("vitamin_c_mg")); // ND
        for (g, _) in dri::GROUPS {
            assert!(!dri::upper_limits(g).is_empty(), "{g}");
        }
        assert!(effects().values().all(|e| e.source.url.starts_with("https://medlineplus.gov/")));
    }

    /// Short and over, per person: a child's iron limit (40 mg) is reached before an adult's (45 mg),
    /// and the foods that fix or cause each are named.
    #[test]
    fn short_and_over_per_person_with_the_foods_behind_them() {
        // 10 servings of beans (200 kcal, 2 mg iron, 0 vitamin C) and 10 of fortified cereal (200 kcal, 18 mg iron, 6 mg C).
        let beans = food("Beans", 10.0, &[("calories", 200.0), ("iron_mg", 2.0), ("vitamin_c_mg", 0.0)]);
        let cereal = food("Fortified cereal", 10.0, &[("calories", 200.0), ("iron_mg", 18.0), ("vitamin_c_mg", 6.0)]);
        let adult = person("Ann", 2000.0, "female_31_50", &[("iron_mg", 18.0), ("vitamin_c_mg", 75.0)]);
        let child = person("Ben", 1800.0, "child_4_8", &[("iron_mg", 10.0), ("vitamin_c_mg", 25.0)]);
        let b = balance(&[&beans, &cereal], &[adult, child], false);
        // Per kcal: 200 mg iron / 4000 kcal = 0.05 mg; Ann 100 mg, Ben 90 mg a day.
        let iron = b.iter().find(|n| n.key == "iron_mg").unwrap();
        assert!((iron.people[0].intake - 100.0).abs() < 1e-9 && (iron.people[1].intake - 90.0).abs() < 1e-9);
        assert_eq!(iron.over, vec!["Ann".to_string(), "Ben".to_string()]);
        assert_eq!(iron.biggest_sources[0].name, "Fortified cereal");
        assert!((iron.biggest_sources[0].share.unwrap() - 90.0).abs() < 1e-9);
        // Vitamin C: 60 mg / 4000 kcal; Ann gets 30 mg of 75 (40%), short; the cereal is the only source.
        let c = b.iter().find(|n| n.key == "vitamin_c_mg").unwrap();
        assert!(c.short && (c.people[0].pct.unwrap() - 40.0).abs() < 1e-9);
        assert_eq!(c.richest_on_hand.len(), 1);
        assert!(c.effect.as_ref().unwrap().too_little.as_deref().unwrap().contains("scurvy"));
        // A form-only limit is not compared.
        let a = b.iter().find(|n| n.key == "vitamin_a_ug").unwrap();
        assert!(a.ul_form.is_some() && a.over.is_empty());
    }
}
