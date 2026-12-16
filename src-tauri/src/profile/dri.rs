//! Vitamins and minerals: daily recommended amounts (RDA or AI) by life stage.
//!
//! The values live in data/reference/dri-rda-ai.tsv, transcribed from the
//! DRI tables (Health Canada's publication of the joint U.S.-Canadian
//! standard); that file names its source. It is compiled into the app.

use super::{age_years, Inputs, Sex};
use serde::Serialize;
use time::Date;

const TSV: &str = include_str!("../../../data/reference/dri-rda-ai.tsv");
const UL_TSV: &str = include_str!("../../../data/reference/dri-ul.tsv");

/// Tolerable Upper Intake Levels for a life-stage group, by nutrient key (ND entries left out).
pub fn upper_limits(stage: &str) -> std::collections::HashMap<String, f64> {
    let mut lines = UL_TSV.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let cols: Vec<&str> = lines.next().expect("header").split('\t').skip(1).collect();
    let Some(row) = lines.find(|l| l.split('\t').next() == Some(stage)) else {
        return Default::default();
    };
    cols.iter().zip(row.split('\t').skip(1)).filter_map(|(k, v)| v.parse::<f64>().ok().map(|x| (k.to_string(), x))).collect()
}

/// Why a UL can't be compared with food figures: it applies to one form only (the tables' footnotes).
pub fn ul_form(key: &str) -> Option<&'static str> {
    Some(match key {
        "vitamin_a_ug" => "The limit is for preformed vitamin A only (liver, fortified foods, supplements); labels give all vitamin A together.",
        "vitamin_e_mg" => "The limit is for synthetic vitamin E from supplements or fortified foods only.",
        "niacin_mg" => "The limit is for synthetic niacin from supplements or fortified foods only.",
        "folate_ug" => "The limit is for folic acid from supplements or fortified foods only; see Folic acid (added) under Limits.",
        "magnesium_mg" => "The limit is for magnesium from a medicine or supplement only, not food and water.",
        _ => return None,
    })
}

/// (column key, display name, unit as U.S. labels write it)
pub const NUTRIENTS: &[(&str, &str, &str)] = &[
    ("vitamin_a_ug", "Vitamin A", "mcg RAE"),
    ("vitamin_d_ug", "Vitamin D", "mcg"),
    ("vitamin_e_mg", "Vitamin E", "mg"),
    ("vitamin_k_ug", "Vitamin K", "mcg"),
    ("vitamin_c_mg", "Vitamin C", "mg"),
    ("thiamin_mg", "Thiamin (B1)", "mg"),
    ("riboflavin_mg", "Riboflavin (B2)", "mg"),
    ("niacin_mg", "Niacin (B3)", "mg NE"),
    ("vitamin_b6_mg", "Vitamin B6", "mg"),
    ("folate_ug", "Folate", "mcg DFE"),
    ("vitamin_b12_ug", "Vitamin B12", "mcg"),
    ("pantothenic_acid_mg", "Pantothenic acid (B5)", "mg"),
    ("biotin_ug", "Biotin", "mcg"),
    ("choline_mg", "Choline", "mg"),
    ("calcium_mg", "Calcium", "mg"),
    ("chromium_ug", "Chromium", "mcg"),
    ("copper_ug", "Copper", "mcg"),
    ("fluoride_mg", "Fluoride", "mg"),
    ("iodine_ug", "Iodine", "mcg"),
    ("iron_mg", "Iron", "mg"),
    ("magnesium_mg", "Magnesium", "mg"),
    ("manganese_mg", "Manganese", "mg"),
    ("molybdenum_ug", "Molybdenum", "mcg"),
    ("phosphorus_mg", "Phosphorus", "mg"),
    ("selenium_ug", "Selenium", "mcg"),
    ("zinc_mg", "Zinc", "mg"),
    ("potassium_mg", "Potassium", "mg"),
    ("sodium_mg", "Sodium", "mg"),
    ("chloride_mg", "Chloride", "mg"),
];

/// Life-stage groups, in table order, with the tables' own wording.
pub const GROUPS: &[(&str, &str)] = &[
    ("infant_0_6m", "Infants 0–6 months"),
    ("infant_7_12m", "Infants 7–12 months"),
    ("child_1_3", "Children 1–3 years"),
    ("child_4_8", "Children 4–8 years"),
    ("male_9_13", "Males 9–13 years"),
    ("male_14_18", "Males 14–18 years"),
    ("male_19_30", "Males 19–30 years"),
    ("male_31_50", "Males 31–50 years"),
    ("male_51_70", "Males 51–70 years"),
    ("male_71_up", "Males over 70"),
    ("female_9_13", "Females 9–13 years"),
    ("female_14_18", "Females 14–18 years"),
    ("female_19_30", "Females 19–30 years"),
    ("female_31_50", "Females 31–50 years"),
    ("female_51_70", "Females 51–70 years"),
    ("female_71_up", "Females over 70"),
    ("pregnancy_14_18", "Pregnancy, 18 and under"),
    ("pregnancy_19_30", "Pregnancy, 19–30 years"),
    ("pregnancy_31_50", "Pregnancy, 31–50 years"),
    ("lactation_14_18", "Breastfeeding, 18 and under"),
    ("lactation_19_30", "Breastfeeding, 19–30 years"),
    ("lactation_31_50", "Breastfeeding, 31–50 years"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub amount: f64,
    /// true = Adequate Intake (AI); false = Recommended Dietary Allowance (RDA).
    pub is_ai: bool,
}

pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<(String, Vec<Cell>)>,
}

/// Parse the embedded table. Panics only if the data file itself is malformed,
/// which the tests catch before any build ships.
pub fn table() -> Table {
    let mut lines = TSV.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let columns: Vec<String> = lines.next().expect("header").split('\t').skip(1).map(String::from).collect();
    let rows = lines
        .map(|l| {
            let mut f = l.split('\t');
            let group = f.next().unwrap().to_string();
            let cells = f
                .map(|v| {
                    let is_ai = v.ends_with('*');
                    let amount = v.trim_end_matches('*').parse::<f64>().unwrap_or_else(|_| panic!("bad value {v:?} in {group}"));
                    Cell { amount, is_ai }
                })
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), columns.len(), "row {group} has {} values, header has {}", cells.len(), columns.len());
            (group, cells)
        })
        .collect();
    Table { columns, rows }
}

/// Which life-stage row applies to a person today.
pub fn life_stage(p: &Inputs, today: Date) -> Option<&'static str> {
    let birth = p.birth_date?;
    let months = (today - birth).whole_days() as f64 / 30.4375;
    let years = age_years(birth, today);
    if months < 6.0 {
        return Some("infant_0_6m");
    }
    if years < 1 {
        return Some("infant_7_12m");
    }
    if years <= 3 {
        return Some("child_1_3");
    }
    if years <= 8 {
        return Some("child_4_8");
    }
    let sex = p.sex?;
    if sex == Sex::Female && years >= 14 {
        let band = if years <= 18 { "14_18" } else if years <= 30 { "19_30" } else { "31_50" };
        let pregnant = p.due_date.is_some_and(|d| (0.0..=43.0).contains(&(40.0 - (d - today).whole_days() as f64 / 7.0)));
        if pregnant {
            return GROUPS.iter().map(|g| g.0).find(|g| *g == format!("pregnancy_{band}"));
        }
        if p.breastfeeding.is_some() && p.breastfeeding_since.is_some_and(|s| s <= today) {
            return GROUPS.iter().map(|g| g.0).find(|g| *g == format!("lactation_{band}"));
        }
    }
    let band = match years {
        9..=13 => "9_13",
        14..=18 => "14_18",
        19..=30 => "19_30",
        31..=50 => "31_50",
        51..=70 => "51_70",
        _ => "71_up",
    };
    let prefix = if sex == Sex::Female { "female" } else { "male" };
    GROUPS.iter().map(|g| g.0).find(|g| *g == format!("{prefix}_{band}"))
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Need {
    pub key: String,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    /// "RDA" or "AI".
    pub kind: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Micros {
    pub life_stage: String,
    pub needs: Vec<Need>,
    pub basis: String,
}

/// Short notes from the tables' footnotes that change what a person needs.
fn note_for(key: &str, stage: &str, years: i32, sex: Option<Sex>, vegetarian: bool) -> Option<String> {
    Some(match key {
        "vitamin_c_mg" if years >= 14 => "Smokers need 35 mg more per day.".into(),
        "folate_ug" if stage.starts_with("pregnancy") => {
            "Assumes 400 mcg of folic acid daily continued from before pregnancy; the neural tube forms in the first weeks.".into()
        }
        "folate_ug" if sex == Some(Sex::Female) && (14..=50).contains(&years) => {
            "Any woman who could become pregnant should take 400 mcg of folic acid daily, in addition to food folate.".into()
        }
        "vitamin_b12_ug" if years > 50 => "Over 50, much B12 from food may not be absorbed; get most of it from fortified foods or a supplement.".into(),
        "iron_mg" if vegetarian => "Vegetarians need 1.8 times this amount; iron from plants is absorbed less well.".into(),
        "zinc_mg" if vegetarian => "Vegetarians may need up to 50% more; zinc from grains and legumes is absorbed less well.".into(),
        "vitamin_d_ug" => "Assumes little sun exposure. 1 mcg = 40 IU.".into(),
        "vitamin_a_ug" => "As retinol activity equivalents. 1 mcg = 3.33 IU of retinol.".into(),
        "niacin_mg" if stage == "infant_0_6m" => "Preformed niacin for this age.".into(),
        _ => return None,
    })
}

pub fn needs(p: &Inputs, today: Date, diet: Option<&str>) -> Option<Micros> {
    let stage = life_stage(p, today)?;
    let years = age_years(p.birth_date?, today);
    let vegetarian = diet.is_some_and(|d| {
        let d = d.to_lowercase();
        d.contains("vegetarian") || d.contains("vegan")
    });
    let t = table();
    let (_, cells) = t.rows.iter().find(|(g, _)| g == stage)?;
    let needs = NUTRIENTS
        .iter()
        .map(|(key, name, unit)| {
            let i = t.columns.iter().position(|c| c == key).expect("nutrient column");
            let c = cells[i];
            Need {
                key: key.to_string(),
                name: name.to_string(),
                amount: c.amount,
                unit: unit.to_string(),
                kind: if c.is_ai { "AI" } else { "RDA" }.into(),
                note: note_for(key, stage, years, p.sex, vegetarian),
            }
        })
        .collect();
    let label = GROUPS.iter().find(|g| g.0 == stage).map(|g| g.1).unwrap_or(stage);
    Some(Micros {
        life_stage: label.into(),
        needs,
        basis: "Dietary Reference Intakes (joint U.S.-Canadian standard), RDA or AI per day; source in data/reference/dri-rda-ai.tsv".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Breastfeeding;
    use crate::units;
    use time::macros::date;

    const TODAY: Date = date!(2026 - 11 - 17);

    fn person(sex: Sex, birth: Date) -> Inputs {
        Inputs { sex: Some(sex), birth_date: Some(birth), ..Default::default() }
    }

    fn get(m: &Micros, key: &str) -> (f64, String) {
        let n = m.needs.iter().find(|n| n.key == key).unwrap();
        (n.amount, n.kind.clone())
    }

    #[test]
    fn the_table_has_every_group_and_value() {
        let t = table();
        assert_eq!(t.rows.len(), GROUPS.len());
        for (g, _) in GROUPS {
            assert!(t.rows.iter().any(|(r, _)| r == g), "missing row {g}");
        }
        for (k, _, _) in NUTRIENTS {
            assert!(t.columns.iter().any(|c| c == k), "missing column {k}");
        }
    }

    /// The source prints IU beside µg for vitamins A and D. Checking one
    /// against the other confirms both the transcription and the factors.
    #[test]
    fn printed_iu_columns_agree_with_the_conversion_factors() {
        let t = table();
        let col = |k: &str| t.columns.iter().position(|c| c == k).unwrap();
        for (g, cells) in &t.rows {
            let d = units::vitamin_d_ug_to_iu(cells[col("vitamin_d_ug")].amount);
            assert_eq!(d, cells[col("vitamin_d_iu")].amount, "vitamin D in {g}");
            let a = units::vitamin_a_ug_to_retinol_iu(cells[col("vitamin_a_ug")].amount);
            assert!((a - cells[col("vitamin_a_iu")].amount).abs() <= 0.5, "vitamin A in {g}: {a}");
        }
    }

    #[test]
    fn spot_checks_against_the_source() {
        let man = needs(&person(Sex::Male, date!(1990 - 01 - 01)), TODAY, None).unwrap();
        assert_eq!(man.life_stage, "Males 31–50 years");
        assert_eq!(get(&man, "magnesium_mg"), (420.0, "RDA".into()));
        assert_eq!(get(&man, "potassium_mg"), (3400.0, "AI".into()));

        let woman = needs(&person(Sex::Female, date!(2000 - 03 - 01)), TODAY, None).unwrap();
        assert_eq!(get(&woman, "iron_mg"), (18.0, "RDA".into()));
        assert!(woman.needs.iter().find(|n| n.key == "folate_ug").unwrap().note.as_ref().unwrap().contains("400 mcg"));

        let baby = needs(&person(Sex::Female, date!(2026 - 03 - 01)), TODAY, None).unwrap();
        assert_eq!(baby.life_stage, "Infants 7–12 months");
        assert_eq!(get(&baby, "iron_mg"), (11.0, "RDA".into()));
        assert_eq!(get(&baby, "zinc_mg"), (3.0, "RDA".into()));
        assert_eq!(get(&baby, "selenium_ug"), (20.0, "AI".into()));

        let older = needs(&person(Sex::Female, date!(1950 - 06 - 01)), TODAY, None).unwrap();
        assert_eq!(older.life_stage, "Females over 70");
        assert_eq!(get(&older, "vitamin_d_ug").0, 20.0);
    }

    #[test]
    fn pregnancy_and_breastfeeding_rows() {
        let mut p = person(Sex::Female, date!(1996 - 05 - 01)); // 30
        p.due_date = Some(date!(2027 - 03 - 01));
        let m = needs(&p, TODAY, None).unwrap();
        assert_eq!(m.life_stage, "Pregnancy, 19–30 years");
        assert_eq!(get(&m, "iron_mg").0, 27.0);
        assert_eq!(get(&m, "folate_ug").0, 600.0);

        p.due_date = None;
        p.breastfeeding = Some(Breastfeeding::Partial);
        p.breastfeeding_since = Some(date!(2026 - 08 - 01));
        let m = needs(&p, TODAY, None).unwrap();
        assert_eq!(m.life_stage, "Breastfeeding, 19–30 years");
        assert_eq!(get(&m, "vitamin_a_ug").0, 1300.0);
    }

    #[test]
    fn vegetarian_notes_appear() {
        let m = needs(&person(Sex::Male, date!(1990 - 01 - 01)), TODAY, Some("Vegetarian; no shellfish")).unwrap();
        assert!(m.needs.iter().find(|n| n.key == "iron_mg").unwrap().note.as_ref().unwrap().contains("1.8"));
    }
}
