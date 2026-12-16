//! Household members: saving profiles, and turning a profile into needs.
//!
//! The household enters U.S. units (feet and inches, pounds); they are
//! converted here, once, with the tested factors in `units`, and stored in
//! metric for the formulas. Reading a profile back converts again for display.

pub mod relations;
pub mod stages;

use crate::db::{self, DbError};
use crate::profile::{self, dri, Activity, Breastfeeding, Energy, Inputs, Macros, Sex};
use crate::units;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonInput {
    pub name: String,
    pub birth_date: Option<String>,
    pub sex: Option<String>,
    pub height_feet: Option<f64>,
    pub height_inches: Option<f64>,
    pub weight_lb: Option<f64>,
    pub activity_level: Option<String>,
    pub body_fat_pct: Option<f64>,
    pub blood_type: Option<String>,
    pub due_date: Option<String>,
    pub prepregnancy_weight_lb: Option<f64>,
    pub breastfeeding: Option<String>,
    pub breastfeeding_since: Option<String>,
    pub allergies: Option<String>,
    pub diet_restrictions: Option<String>,
    pub medical_history: Option<String>,
    pub skills_hobbies: Option<String>,
    pub notes: Option<String>,
    /// Heads of household approve gifts from surplus (spec: Compassion budget).
    pub head_of_household: bool,
    /// Needs ongoing care (infirm, disabled, recovering).
    pub needs_care: bool,
    /// "Emancipated or trusted as an adult": kept only from 14 to 17.
    pub emancipated: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub name: String,
    pub birth_date: Option<String>,
    pub age_years: Option<i32>,
    pub sex: Option<String>,
    pub height_feet: Option<u32>,
    pub height_inches: Option<f64>,
    pub weight_lb: Option<f64>,
    pub weight_updated_on: Option<String>,
    pub activity_level: Option<String>,
    pub body_fat_pct: Option<f64>,
    pub blood_type: Option<String>,
    pub due_date: Option<String>,
    pub prepregnancy_weight_lb: Option<f64>,
    pub breastfeeding: Option<String>,
    pub breastfeeding_since: Option<String>,
    pub allergies: Option<String>,
    pub diet_restrictions: Option<String>,
    pub medical_history: Option<String>,
    pub skills_hobbies: Option<String>,
    pub notes: Option<String>,
    pub head_of_household: bool,
    pub needs_care: bool,
    pub emancipated: bool,
    /// The life stage, from the date of birth: child, transitional, adult, maturity, unique.
    pub life_stage: String,
    pub life_stage_label: String,
    /// The supreme head of household (more responsibility, not more power).
    pub supreme_head: bool,
    /// Family (blood, marriage, adoption) or Parish, town and civic (renters, boarders, caregivers, visitors).
    pub tier: String,
    /// When they came to live with us, if recorded.
    pub living_since: Option<String>,
    /// Missing since (Phase 9): their say passes to the next in line until found.
    pub missing_since: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum HouseholdError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
}
impl From<rusqlite::Error> for HouseholdError {
    fn from(e: rusqlite::Error) -> Self {
        HouseholdError::Db(e.into())
    }
}
pub(crate) fn bad(m: &str) -> HouseholdError {
    HouseholdError::Invalid(m.into())
}

fn date_or_none(s: &Option<String>, what: &str) -> Result<Option<String>, HouseholdError> {
    match s.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        None => Ok(None),
        Some(d) => {
            crate::inventory::parse_date(d).map_err(|_| bad(&format!("{what}: use a date like 2020-05-31.")))?;
            Ok(Some(d.to_string()))
        }
    }
}

fn text(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}

/// Create (id None) or update a household member. Returns the id.
pub fn save(conn: &Connection, id: Option<&str>, p: &PersonInput, today: &str) -> Result<String, HouseholdError> {
    if p.name.trim().is_empty() {
        return Err(bad("Each person needs a name."));
    }
    let sex = text(&p.sex);
    if sex.as_deref().is_some_and(|s| s != "female" && s != "male") {
        return Err(bad("Choose female or male."));
    }
    let activity = text(&p.activity_level);
    if activity.as_deref().is_some_and(|a| Activity::parse(a).is_none()) {
        return Err(bad("Choose an activity level."));
    }
    let bf = text(&p.breastfeeding);
    if bf.as_deref().is_some_and(|b| b != "exclusive" && b != "partial") {
        return Err(bad("Choose exclusive or partial breastfeeding."));
    }
    let height_cm = match (p.height_feet, p.height_inches) {
        (None, None) => None,
        (f, i) => {
            let cm = units::feet_inches_to_cm(f.unwrap_or(0.0), i.unwrap_or(0.0));
            if !(cm > 20.0 && cm < 275.0) {
                return Err(bad("Height looks wrong; enter feet and inches."));
            }
            Some(cm)
        }
    };
    let weight_kg = match p.weight_lb {
        None => None,
        Some(lb) if lb > 1.0 && lb < 1000.0 => Some(units::pounds_to_kg(lb)),
        Some(_) => return Err(bad("Weight looks wrong; enter pounds.")),
    };
    let prepreg_kg = p.prepregnancy_weight_lb.filter(|lb| *lb > 1.0).map(units::pounds_to_kg);
    let birth = date_or_none(&p.birth_date, "Birth date")?;
    let due = date_or_none(&p.due_date, "Due date")?;
    let bf_since = date_or_none(&p.breastfeeding_since, "Baby's birth date")?;
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let conn: &Connection = &tx;

    let id = match id {
        Some(id) => {
            // The weight date moves only when the weight actually changes.
            let old_w: Option<f64> = conn.query_row("SELECT weight_kg FROM person WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
            let weight_changed = match (old_w, weight_kg) {
                (Some(a), Some(b)) => (a - b).abs() > 1e-6,
                (a, b) => a.is_some() != b.is_some(),
            };
            let n = conn.execute(
                "UPDATE person SET name=?2, birth_date=?3, sex=?4, height_cm=?5, weight_kg=?6,
                   weight_updated_on = CASE WHEN ?7 THEN ?8 ELSE weight_updated_on END,
                   activity_level=?9, body_fat_pct=?10, blood_type=?11, due_date=?12, prepregnancy_weight_kg=?13,
                   breastfeeding=?14, breastfeeding_since=?15, allergies=?16, diet_restrictions=?17, medical_history=?18,
                   skills_hobbies=?19, notes=?20, modified_at=?21, head_of_household=?22, needs_care=?23
                 WHERE id = ?1 AND deleted = 0",
                params![
                    id, p.name.trim(), birth, sex, height_cm, weight_kg, weight_changed, today, activity, p.body_fat_pct,
                    text(&p.blood_type), due, prepreg_kg, bf, bf_since, text(&p.allergies), text(&p.diet_restrictions),
                    text(&p.medical_history), text(&p.skills_hobbies), text(&p.notes), now, p.head_of_household, p.needs_care
                ],
            )?;
            if n == 0 {
                return Err(bad("That person's profile no longer exists."));
            }
            db::log_change(conn, "person", Some(id), "updated", &format!("Profile updated: {}", p.name.trim()))?;
            id.to_string()
        }
        None => {
            let id = db::new_id();
            conn.execute(
                "INSERT INTO person (id, name, birth_date, sex, height_cm, weight_kg, weight_updated_on, activity_level, body_fat_pct,
                   blood_type, due_date, prepregnancy_weight_kg, breastfeeding, breastfeeding_since, allergies, diet_restrictions,
                   medical_history, skills_hobbies, notes, created_at, modified_at, head_of_household, needs_care)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?20,?21,?22)",
                params![
                    id, p.name.trim(), birth, sex, height_cm, weight_kg, weight_kg.map(|_| today), activity, p.body_fat_pct,
                    text(&p.blood_type), due, prepreg_kg, bf, bf_since, text(&p.allergies), text(&p.diet_restrictions),
                    text(&p.medical_history), text(&p.skills_hobbies), text(&p.notes), now, p.head_of_household, p.needs_care
                ],
            )?;
            db::log_change(conn, "person", Some(&id), "created", &format!("Household member added: {}", p.name.trim()))?;
            id
        }
    };
    // Hobbies only (audit P2, author 2026-12-11): skills are entered on the Skills screen, with their level;
    // the profile links there. Nothing typed here touches the Skills list any more.
    // "Emancipated or trusted as an adult" only counts from 14 to 17.
    let t = crate::inventory::parse_date(today).map_err(|e| bad(&e.to_string()))?;
    let age = text(&p.birth_date).and_then(|b| crate::inventory::parse_date(&b).ok()).map(|b| profile::age_years(b, t));
    let eman = p.emancipated && matches!(age, Some(a) if (14..18).contains(&a));
    conn.execute("UPDATE person SET emancipated = ?2 WHERE id = ?1", params![id, eman])?;
    tx.commit()?;
    Ok(id)
}

pub fn remove(conn: &Connection, id: &str) -> Result<(), HouseholdError> {
    let name: String = conn.query_row("SELECT name FROM person WHERE id = ?1", [id], |r| r.get(0)).optional()?.ok_or_else(|| bad("Not found."))?;
    conn.execute("UPDATE person SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, db::now_iso()])?;
    db::log_change(conn, "person", Some(id), "deleted", &format!("Household member removed: {name}"))?;
    Ok(())
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Household members (circle: Household), oldest first.
pub fn list(conn: &Connection, today: &str) -> Result<Vec<Person>, HouseholdError> {
    let today = crate::inventory::parse_date(today).map_err(|e| bad(&e.to_string()))?;
    let mut stmt = conn.prepare(
        "SELECT id, name, birth_date, sex, height_cm, weight_kg, weight_updated_on, activity_level, body_fat_pct, blood_type,
                due_date, prepregnancy_weight_kg, breastfeeding, breastfeeding_since, allergies, diet_restrictions,
                medical_history, skills_hobbies, notes, head_of_household, needs_care, emancipated, missing_since
         FROM person WHERE deleted = 0 AND circle_id = 'c0000000-0000-4000-8000-000000000001'
         ORDER BY birth_date IS NULL, birth_date, name",
    )?;
    let rows = stmt.query_map([], |r| {
        let birth: Option<String> = r.get(2)?;
        let h: Option<f64> = r.get(4)?;
        let (ft, inch) = match h.map(units::cm_to_feet_inches) {
            Some((f, i)) => (Some(f), Some(round1(i))),
            None => (None, None),
        };
        Ok(Person {
            id: r.get(0)?,
            name: r.get(1)?,
            age_years: birth.as_deref().and_then(|b| crate::inventory::parse_date(b).ok()).map(|b| profile::age_years(b, today)),
            birth_date: birth,
            sex: r.get(3)?,
            height_feet: ft,
            height_inches: inch,
            weight_lb: r.get::<_, Option<f64>>(5)?.map(|kg| round1(units::kg_to_pounds(kg))),
            weight_updated_on: r.get(6)?,
            activity_level: r.get(7)?,
            body_fat_pct: r.get(8)?,
            blood_type: r.get(9)?,
            due_date: r.get(10)?,
            prepregnancy_weight_lb: r.get::<_, Option<f64>>(11)?.map(|kg| round1(units::kg_to_pounds(kg))),
            breastfeeding: r.get(12)?,
            breastfeeding_since: r.get(13)?,
            allergies: r.get(14)?,
            diet_restrictions: r.get(15)?,
            medical_history: r.get(16)?,
            skills_hobbies: r.get(17)?,
            notes: r.get(18)?,
            head_of_household: r.get::<_, i64>(19)? == 1,
            needs_care: r.get::<_, i64>(20)? == 1,
            emancipated: r.get::<_, i64>(21)? == 1,
            life_stage: String::new(),
            life_stage_label: String::new(),
            supreme_head: false,
            tier: String::new(),
            living_since: None,
            missing_since: r.get(22)?,
        })
    })?;
    let mut people: Vec<Person> = rows.collect::<Result<_, _>>()?;
    let sup = stages::supreme_head(conn, &today.to_string()).map_err(|e| bad(&e.to_string()))?.map(|h| h.id);
    for p in &mut people {
        let (k, l) = stages::life_stage(p.age_years, p.emancipated);
        p.life_stage = k.into();
        p.life_stage_label = l.into();
        p.supreme_head = sup.as_deref() == Some(p.id.as_str());
    }
    for p in &mut people {
        p.tier = crate::people::stay::tier(conn, &p.id).map_err(|e| bad(&e.to_string()))?.to_string();
        p.living_since = crate::people::stay::living_since(conn, &p.id).map_err(|e| bad(&e.to_string()))?;
    }
    Ok(people)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Needs {
    pub energy: Energy,
    pub macros: Option<Macros>,
    pub micros: Option<dri::Micros>,
}

/// One person's daily energy, macronutrient and micronutrient needs today.
pub fn needs(conn: &Connection, id: &str, today: &str) -> Result<Needs, HouseholdError> {
    let today = crate::inventory::parse_date(today).map_err(|e| bad(&e.to_string()))?;
    let (inp, diet) = conn.query_row(
        "SELECT sex, birth_date, height_cm, weight_kg, activity_level, due_date, prepregnancy_weight_kg, breastfeeding,
                breastfeeding_since, diet_restrictions FROM person WHERE id = ?1 AND deleted = 0",
        [id],
        |r| {
            let date = |i: usize| -> rusqlite::Result<Option<time::Date>> {
                Ok(r.get::<_, Option<String>>(i)?.and_then(|s| crate::inventory::parse_date(&s).ok()))
            };
            Ok((
                Inputs {
                    sex: r.get::<_, Option<String>>(0)?.map(|s| if s == "female" { Sex::Female } else { Sex::Male }),
                    birth_date: date(1)?,
                    height_cm: r.get(2)?,
                    weight_kg: r.get(3)?,
                    activity: r.get::<_, Option<String>>(4)?.and_then(|a| Activity::parse(&a)),
                    due_date: date(5)?,
                    prepregnancy_weight_kg: r.get(6)?,
                    breastfeeding: r.get::<_, Option<String>>(7)?.map(|b| if b == "exclusive" { Breastfeeding::Exclusive } else { Breastfeeding::Partial }),
                    breastfeeding_since: date(8)?,
                },
                r.get::<_, Option<String>>(9)?,
            ))
        },
    )?;
    let energy = profile::energy(&inp, today);
    let macros = profile::macros(&inp, today, energy.kcal);
    let micros = dri::needs(&inp, today, diet.as_deref());
    Ok(Needs { energy, macros, micros })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    #[test]
    fn us_units_in_metric_stored_us_units_out() {
        let dir = tempfile::tempdir().unwrap();
        let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let p = PersonInput {
            name: "Test adult".into(),
            birth_date: Some("2004-06-01".into()),
            sex: Some("female".into()),
            height_feet: Some(5.0),
            height_inches: Some(5.0),
            weight_lb: Some(139.0),
            activity_level: Some("low_active".into()),
            ..Default::default()
        };
        let id = save(&c, None, &p, "2026-11-17").unwrap();
        let cm: f64 = c.query_row("SELECT height_cm FROM person WHERE id = ?1", [&id], |r| r.get(0)).unwrap();
        assert!((cm - 165.1).abs() < 1e-9);
        let people = list(&c, "2026-11-17").unwrap();
        assert_eq!((people[0].height_feet, people[0].height_inches, people[0].weight_lb), (Some(5), Some(5.0), Some(139.0)));
        assert_eq!(people[0].age_years, Some(22));

        let n = needs(&c, &id, "2026-11-17").unwrap();
        // 165.1 cm, 63.05 kg, 22 y, low active ≈ 2,270 kcal/day.
        let k = n.energy.kcal.unwrap();
        assert!((k - (575.77 - 7.01 * 22.0 + 6.60 * 165.1 + 12.14 * units::pounds_to_kg(139.0))).abs() < 1e-6);
        assert_eq!(n.micros.unwrap().life_stage, "Females 19–30 years");

        assert!(save(&c, None, &PersonInput { name: "X".into(), weight_lb: Some(5000.0), ..Default::default() }, "2026-11-17").is_err());
    }
}
