//! Household profiles: daily energy and macronutrient needs per person.
//!
//! Energy: National Academies of Sciences, Engineering, and Medicine (2023),
//! *Dietary Reference Intakes for Energy*, doi 10.17226/26818. Equations are
//! copied from Tables 5-15 (children), 5-16 (adults), 5-17 (pregnancy),
//! 5-18 and 5-19 (breastfeeding); standard errors from Table 5-8. Units:
//! age in years, height in cm, weight in kg, result in kcal per day.
//!
//! Macronutrients: Institute of Medicine (2002/2005), *DRI for Energy,
//! Carbohydrate, Fiber, Fat, Fatty Acids, Cholesterol, Protein, and Amino
//! Acids*: protein RDA per kg of body weight and the Acceptable Macronutrient
//! Distribution Ranges (AMDR). The 2023 report did not change these.
//!
//! A figure is a planning estimate for one person, never a prescription. The
//! report stresses wide individual variation, so each result carries its
//! likely range (± one standard error) and the assumptions it made.

pub mod dri;

use serde::{Deserialize, Serialize};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Female,
    Male,
}

/// The report's four physical activity level (PAL) categories (Table 5-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Inactive,
    LowActive,
    Active,
    VeryActive,
}

impl Activity {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "inactive" => Self::Inactive,
            "low_active" => Self::LowActive,
            "active" => Self::Active,
            "very_active" => Self::VeryActive,
            _ => return None,
        })
    }
    fn ix(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Breastfeeding {
    Exclusive,
    Partial,
}

#[derive(Debug, Clone, Default)]
pub struct Inputs {
    pub sex: Option<Sex>,
    pub birth_date: Option<Date>,
    pub height_cm: Option<f64>,
    pub weight_kg: Option<f64>,
    pub activity: Option<Activity>,
    pub due_date: Option<Date>,
    pub prepregnancy_weight_kg: Option<f64>,
    pub breastfeeding: Option<Breastfeeding>,
    pub breastfeeding_since: Option<Date>,
}

// (intercept, age, height, weight) per activity level: inactive, low active, active, very active.
type Eq4 = [(f64, f64, f64, f64); 4];

/// Table 5-15, boys 3–18.99 y.
const BOYS: Eq4 = [(-447.51, 3.68, 13.01, 13.15), (19.12, 3.68, 8.62, 20.28), (-388.19, 3.68, 12.66, 20.46), (-671.75, 3.68, 15.38, 23.25)];
/// Table 5-15, girls 3–18.99 y.
const GIRLS: Eq4 = [(55.59, -22.25, 8.43, 17.07), (-297.54, -22.25, 12.77, 14.73), (-189.55, -22.25, 11.74, 18.34), (-709.59, -22.25, 18.22, 14.25)];
/// Table 5-16, men 19+.
const MEN: Eq4 = [(753.07, -10.83, 6.50, 14.10), (581.47, -10.83, 8.30, 14.94), (1004.82, -10.83, 6.52, 15.91), (-517.88, -10.83, 15.61, 19.11)];
/// Table 5-16, women 19+.
const WOMEN: Eq4 = [(584.90, -7.01, 5.72, 11.71), (575.77, -7.01, 6.60, 12.14), (710.25, -7.01, 6.54, 12.34), (511.83, -7.01, 9.07, 12.56)];
/// Table 5-17, pregnancy (2nd and 3rd trimesters); plus 9.16 × gestation weeks and deposition.
const PREGNANT: Eq4 = [(1131.20, -2.04, 0.34, 12.15), (693.35, -2.04, 5.73, 10.20), (-223.84, -2.04, 13.23, 8.15), (-779.72, -2.04, 18.45, 8.73)];
const GESTATION_COEF: f64 = 9.16;

fn apply(eq: &Eq4, a: Activity, age: f64, h: f64, w: f64) -> f64 {
    let (i, ca, ch, cw) = eq[a.ix()];
    i + ca * age + ch * h + cw * w
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Energy {
    /// Estimated energy requirement, kcal per day (None if inputs are missing).
    pub kcal: Option<f64>,
    /// Likely range: about two in three people fall within ± one standard error.
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// Which equation was used, in words.
    pub basis: String,
    /// Assumptions made and notes for the household.
    pub notes: Vec<String>,
    /// Inputs still needed before a figure can be given.
    pub missing: Vec<String>,
}

const SOURCE: &str = "NASEM 2023, Dietary Reference Intakes for Energy";

fn days(a: Date, b: Date) -> f64 {
    (b - a).whole_days() as f64
}

/// Completed years between two dates.
pub fn age_years(birth: Date, today: Date) -> i32 {
    let mut y = today.year() - birth.year();
    if (today.month() as u8, today.day()) < (birth.month() as u8, birth.day()) {
        y -= 1;
    }
    y
}

pub fn energy(p: &Inputs, today: Date) -> Energy {
    let mut missing = Vec::new();
    let mut notes = Vec::new();
    if p.sex.is_none() {
        missing.push("Sex".to_string());
    }
    if p.birth_date.is_none() {
        missing.push("Birth date".to_string());
    }
    if p.height_cm.is_none() {
        missing.push("Height".to_string());
    }
    if p.weight_kg.is_none() {
        missing.push("Weight".to_string());
    }
    let none = |basis: &str, notes: Vec<String>, missing: Vec<String>| Energy { kcal: None, low: None, high: None, basis: basis.into(), notes, missing };
    let (Some(sex), Some(birth), Some(h), Some(w)) = (p.sex, p.birth_date, p.height_cm, p.weight_kg) else {
        return none("", notes, missing);
    };
    if birth > today {
        return none("", notes, vec!["A birth date that is not in the future".into()]);
    }
    let age_days = days(birth, today);
    let years = age_years(birth, today);

    // ---- Infants and young children, 0–2.99 years (no activity level).
    if years < 3 {
        let age = age_days / 365.25;
        let months = age_days / 30.4375;
        let (tee, growth, se) = match sex {
            Sex::Male => {
                let tee = -716.45 - 1.00 * age + 17.82 * h + 15.06 * w;
                (tee, if months < 3.0 { 200.0 } else if months < 6.0 { 50.0 } else { 20.0 }, 104.0)
            }
            Sex::Female => {
                let tee = -69.15 + 80.0 * age + 2.65 * h + 54.15 * w;
                (tee, if months < 3.0 { 180.0 } else if months < 6.0 { 60.0 } else if months < 12.0 { 20.0 } else { 15.0 }, 96.0)
            }
        };
        let kcal = tee + growth;
        return Energy {
            kcal: Some(kcal),
            low: Some(kcal - se),
            high: Some(kcal + se),
            basis: format!("{SOURCE}, Table 5-15 (ages 0–2), including {growth:.0} kcal/day for growth"),
            notes,
            missing,
        };
    }

    let Some(act) = p.activity else {
        missing.push("Activity level".to_string());
        return none("", notes, missing);
    };

    // ---- Pregnancy: the non-pregnant equation in the 1st trimester; from week 14, Table 5-17.
    if let Some(due) = p.due_date {
        let gest = 40.0 - days(today, due) / 7.0;
        if (0.0..=43.0).contains(&gest) && sex == Sex::Female {
            if gest >= 14.0 {
                let bmi_w = p.prepregnancy_weight_kg.unwrap_or_else(|| {
                    notes.push("Pre-pregnancy weight not given; assumed a normal pre-pregnancy BMI (+200 kcal/day).".into());
                    22.0 * (h / 100.0) * (h / 100.0)
                });
                let bmi = bmi_w / ((h / 100.0) * (h / 100.0));
                let (dep, class) = if bmi < 18.5 {
                    (300.0, "underweight")
                } else if bmi < 25.0 {
                    (200.0, "normal weight")
                } else if bmi < 30.0 {
                    (150.0, "overweight")
                } else {
                    (-50.0, "obese")
                };
                // The report recommends the adult-derived equations for pregnant adolescents too.
                let kcal = apply(&PREGNANT, act, years as f64, h, w) + GESTATION_COEF * gest + dep;
                if years < 19 {
                    notes.push("Pregnant adolescents use the adult-derived pregnancy equations, as the report recommends.".into());
                }
                return Energy {
                    kcal: Some(kcal),
                    low: Some(kcal - 302.0),
                    high: Some(kcal + 302.0),
                    basis: format!(
                        "{SOURCE}, Table 5-17 (pregnancy, week {gest:.0}), with {dep:+.0} kcal/day deposition for a {class} pre-pregnancy BMI"
                    ),
                    notes,
                    missing,
                };
            }
            notes.push(format!("Pregnancy week {gest:.0}: the report uses the non-pregnant equation in the 1st trimester."));
        } else if sex == Sex::Female {
            notes.push("The due date is outside the pregnancy window, so it was not used.".into());
        }
    }

    // ---- Children and adolescents 3–18 (Table 5-15), adults 19+ (Table 5-16).
    let (eq, growth, se, table) = match (sex, years) {
        (Sex::Male, 3..=18) => (&BOYS, match years { 3 => 20.0, 4..=8 => 15.0, 9..=13 => 25.0, _ => 20.0 }, 258.0, "Table 5-15 (boys 3–18)"),
        (Sex::Female, 3..=18) => (&GIRLS, match years { 3 => 15.0, 4..=8 => 15.0, 9..=13 => 30.0, _ => 20.0 }, 221.0, "Table 5-15 (girls 3–18)"),
        (Sex::Male, _) => (&MEN, 0.0, 342.0, "Table 5-16 (men 19+)"),
        (Sex::Female, _) => (&WOMEN, 0.0, 241.0, "Table 5-16 (women 19+)"),
    };
    let mut kcal = apply(eq, act, years as f64, h, w) + growth;
    let mut basis = format!("{SOURCE}, {table}");
    if growth > 0.0 {
        basis.push_str(&format!(", including {growth:.0} kcal/day for growth"));
    }

    // ---- Breastfeeding (Tables 5-18 and 5-19).
    if let (Some(kind), Some(since), Sex::Female) = (p.breastfeeding, p.breastfeeding_since, sex) {
        let months = days(since, today) / 30.4375;
        if (0.0..6.0).contains(&months) {
            kcal += 540.0 - 140.0;
            basis.push_str(", plus breastfeeding 0–6 months (Table 5-18: +540 milk production, −140 mobilization)");
            if kind == Breastfeeding::Partial {
                notes.push("The report gives figures for exclusive breastfeeding at 0–6 months; with partial breastfeeding, watch weight and adjust.".into());
            }
        } else if (6.0..12.0).contains(&months) {
            kcal += 380.0;
            basis.push_str(", plus breastfeeding 7–12 months (Table 5-19: +380 milk production)");
        } else if months >= 12.0 {
            notes.push("The report gives no breastfeeding allowance after 12 months postpartum.".into());
        }
    }

    Energy { kcal: Some(kcal), low: Some(kcal - se), high: Some(kcal + se), basis, notes, missing }
}

// -------------------------------------------------------------- macronutrients

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Macros {
    /// Protein RDA in grams per day (adequate intake for infants under 6 months).
    pub protein_g: f64,
    /// Acceptable ranges as percent of energy (None for infants under 1).
    pub carbs_pct: Option<(f64, f64)>,
    pub fat_pct: Option<(f64, f64)>,
    pub protein_pct: Option<(f64, f64)>,
    pub carbs_g: Option<(f64, f64)>,
    pub fat_g: Option<(f64, f64)>,
    pub basis: String,
}

/// Protein from body weight; carbohydrate and fat as percentage ranges by age.
pub fn macros(p: &Inputs, today: Date, kcal: Option<f64>) -> Option<Macros> {
    let (birth, w) = (p.birth_date?, p.weight_kg?);
    let months = days(birth, today) / 30.4375;
    let years = age_years(birth, today);
    let pregnant_late = p.due_date.is_some_and(|d| {
        let g = 40.0 - days(today, d) / 7.0;
        (14.0..=43.0).contains(&g)
    });
    let breastfeeding = p.breastfeeding.is_some() && p.breastfeeding_since.is_some_and(|s| days(s, today) / 30.4375 < 12.0);
    let g_per_kg = if months < 6.0 {
        1.52
    } else if years < 1 {
        1.2
    } else if pregnant_late {
        1.1
    } else if breastfeeding {
        1.3
    } else {
        match years {
            1..=3 => 1.05,
            4..=13 => 0.95,
            14..=18 => 0.85,
            _ => 0.80,
        }
    };
    let (carbs, fat, protein) = match years {
        0 => (None, None, None),
        1..=3 => (Some((45.0, 65.0)), Some((30.0, 40.0)), Some((5.0, 20.0))),
        4..=18 => (Some((45.0, 65.0)), Some((25.0, 35.0)), Some((10.0, 30.0))),
        _ => (Some((45.0, 65.0)), Some((20.0, 35.0)), Some((10.0, 35.0))),
    };
    let grams = |r: Option<(f64, f64)>, per_g: f64| match (r, kcal) {
        (Some((lo, hi)), Some(k)) => Some((k * lo / 100.0 / per_g, k * hi / 100.0 / per_g)),
        _ => None,
    };
    Some(Macros {
        protein_g: g_per_kg * w,
        carbs_pct: carbs,
        fat_pct: fat,
        protein_pct: protein,
        carbs_g: grams(carbs, 4.0),
        fat_g: grams(fat, 9.0),
        basis: format!("IOM 2002/2005 macronutrient DRIs: protein {g_per_kg} g per kg body weight; AMDR by age"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn adult_woman() -> Inputs {
        Inputs {
            sex: Some(Sex::Female),
            birth_date: Some(date!(2004 - 06 - 01)),
            height_cm: Some(165.0),
            weight_kg: Some(63.0),
            activity: Some(Activity::LowActive),
            ..Default::default()
        }
    }

    #[test]
    fn matches_the_reports_worked_example() {
        // Summary, p. 11: 22-year-old woman, 165 cm, 63 kg, low active = 2,275 kcal/day.
        let e = energy(&adult_woman(), date!(2026 - 11 - 17));
        assert_eq!(e.kcal.unwrap().round(), 2275.0);
        assert_eq!((e.low.unwrap().round(), e.high.unwrap().round()), (2034.0, 2516.0));
        assert!(e.basis.contains("Table 5-16"));
    }

    #[test]
    fn children_get_the_growth_allowance_by_age() {
        // Boy, 6 years, 116 cm, 21 kg, active:
        // -388.19 + 3.68×6 + 12.66×116 + 20.46×21 + 15 = 1547.11
        let boy = Inputs {
            sex: Some(Sex::Male),
            birth_date: Some(date!(2020 - 05 - 01)),
            height_cm: Some(116.0),
            weight_kg: Some(21.0),
            activity: Some(Activity::Active),
            ..Default::default()
        };
        let e = energy(&boy, date!(2026 - 11 - 17));
        assert!((e.kcal.unwrap() - 1547.11).abs() < 0.01, "{:?}", e.kcal);
        // Girl, 11 years, 145 cm, 38 kg, inactive:
        // 55.59 - 22.25×11 + 8.43×145 + 17.07×38 + 30 = 1711.85
        let girl = Inputs { sex: Some(Sex::Female), birth_date: Some(date!(2015 - 01 - 10)), height_cm: Some(145.0), weight_kg: Some(38.0), activity: Some(Activity::Inactive), ..Default::default() };
        assert!((energy(&girl, date!(2026 - 11 - 17)).kcal.unwrap() - 1711.85).abs() < 0.01);
    }

    #[test]
    fn toddlers_need_no_activity_level() {
        // Boy aged 2 years 6 months (age 2.5 y), 92 cm, 13.5 kg:
        // -716.45 - 1.00×age + 17.82×92 + 15.06×13.5 + 20
        let t = Inputs { sex: Some(Sex::Male), birth_date: Some(date!(2024 - 05 - 17)), height_cm: Some(92.0), weight_kg: Some(13.5), ..Default::default() };
        let today = date!(2026 - 11 - 17);
        let age = (today - date!(2024 - 05 - 17)).whole_days() as f64 / 365.25;
        let want = -716.45 - age + 17.82 * 92.0 + 15.06 * 13.5 + 20.0;
        let e = energy(&t, today);
        assert!((e.kcal.unwrap() - want).abs() < 1e-9);
        assert!(e.missing.is_empty());
    }

    #[test]
    fn pregnancy_uses_gestation_week_and_prepregnancy_bmi() {
        let today = date!(2026 - 11 - 17);
        let mut p = adult_woman();
        p.due_date = Some(today + time::Duration::weeks(10)); // week 30
        p.weight_kg = Some(70.0);
        p.prepregnancy_weight_kg = Some(63.0); // BMI 23.1: normal, +200
        // 693.35 - 2.04×22 + 5.73×165 + 10.20×70 + 9.16×30 + 200
        let want = 693.35 - 2.04 * 22.0 + 5.73 * 165.0 + 10.20 * 70.0 + 9.16 * 30.0 + 200.0;
        let e = energy(&p, today);
        assert!((e.kcal.unwrap() - want).abs() < 1e-9, "{:?} vs {want}", e.kcal);
        assert!(e.basis.contains("week 30"));

        // 1st trimester: the non-pregnant equation.
        p.due_date = Some(today + time::Duration::weeks(30)); // week 10
        p.weight_kg = Some(63.0);
        assert_eq!(energy(&p, today).kcal.unwrap().round(), 2275.0);
    }

    #[test]
    fn breastfeeding_adds_by_months_postpartum() {
        let today = date!(2026 - 11 - 17);
        let mut p = adult_woman();
        p.breastfeeding = Some(Breastfeeding::Exclusive);
        p.breastfeeding_since = Some(date!(2026 - 09 - 01));
        assert_eq!(energy(&p, today).kcal.unwrap().round(), 2675.0); // +400
        p.breastfeeding_since = Some(date!(2026 - 02 - 01));
        assert_eq!(energy(&p, today).kcal.unwrap().round(), 2655.0); // +380
    }

    #[test]
    fn missing_inputs_are_named() {
        let mut p = adult_woman();
        p.activity = None;
        p.height_cm = None;
        let e = energy(&p, date!(2026 - 11 - 17));
        assert_eq!(e.kcal, None);
        assert_eq!(e.missing, ["Height"]);
        p.height_cm = Some(165.0);
        assert_eq!(energy(&p, date!(2026 - 11 - 17)).missing, ["Activity level"]);
    }

    #[test]
    fn macros_follow_weight_and_age() {
        let p = adult_woman();
        let m = macros(&p, date!(2026 - 11 - 17), Some(2000.0)).unwrap();
        assert!((m.protein_g - 50.4).abs() < 1e-9); // 0.8 × 63
        assert_eq!(m.carbs_g, Some((225.0, 325.0)));
        assert_eq!(m.fat_pct, Some((20.0, 35.0)));
        let baby = Inputs { birth_date: Some(date!(2026 - 08 - 17)), weight_kg: Some(6.0), ..Default::default() };
        let m = macros(&baby, date!(2026 - 11 - 17), None).unwrap();
        assert!((m.protein_g - 9.12).abs() < 1e-9); // 1.52 × 6
        assert_eq!(m.carbs_pct, None);
    }
}
