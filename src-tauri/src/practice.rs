//! The practice household (author, 2026-12-07, on the Tutorial: "Practice Household could be invited
//! but not required"). A made-up household that lives only in memory, beside the real one:
//!
//! ```text
//!   unlocked ─► Start practice ─► an in-memory database (never on disk, never encrypted because it
//!               never leaves memory), migrated and filled with a sample household, food, water and fuel
//!            ─► every screen works on it; a banner says so on every screen
//!            ─► Leave practice, Lock, or closing the app ─► it is dropped, and the real household is back
//! ```
//!
//! While it is open, anything that reaches outside the app or the real household's files is refused
//! (backups, restore, pairing, swaps, the Table, Meet nearby, PIN and recovery key changes): it is
//! for learning screens, not for sharing made-up records.

use crate::inventory::{self, LotInput, ProductInput, Split};
use rusqlite::Connection;

fn e(x: impl std::fmt::Display) -> String {
    x.to_string()
}

/// A fresh practice household, today.
pub fn open(today: &str) -> Result<Connection, String> {
    let conn = Connection::open_in_memory().map_err(e)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;").map_err(e)?;
    crate::db::migrate(&conn).map_err(e)?;
    crate::catalog::sync(&conn).map_err(e)?;
    crate::templates::sync(&conn).map_err(e)?;
    crate::knowledge::sync(&conn).map_err(e)?;
    // The household already agreed to the terms to unlock; practice doesn't ask again.
    let keys: Vec<String> = crate::welcome::UNDERSTANDINGS.iter().map(|(k, _, _)| k.to_string()).collect();
    crate::welcome::acknowledge(&conn, env!("CARGO_PKG_VERSION"), &keys).map_err(e)?;
    seed(&conn, today)?;
    Ok(conn)
}

fn seed(conn: &Connection, today: &str) -> Result<(), String> {
    use crate::household::{save, PersonInput};
    let year: i32 = today.get(0..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
    let person = |name: &str, born: i32, sex: &str, ft: f64, inch: f64, lb: f64| PersonInput {
        name: name.into(),
        birth_date: Some(format!("{born}-04-15")),
        sex: Some(sex.into()),
        height_feet: Some(ft),
        height_inches: Some(inch),
        weight_lb: Some(lb),
        activity_level: Some("low_active".into()),
        notes: Some("Practice household: made up.".into()),
        ..Default::default()
    };
    let mut a = person("Alex (practice)", year - 38, "female", 5.0, 6.0, 150.0);
    a.head_of_household = true;
    save(conn, None, &a, today).map_err(e)?;
    save(conn, None, &person("Sam (practice)", year - 40, "male", 5.0, 11.0, 185.0), today).map_err(e)?;
    save(conn, None, &person("Riley (practice)", year - 9, "female", 4.0, 4.0, 62.0), today).map_err(e)?;

    let cat = |code: i64| -> Result<String, String> { conn.query_row("SELECT id FROM category WHERE code = ?1", [code], |r| r.get(0)).map_err(e) };
    let sub = |cat_id: &str, name: &str| -> Result<Option<String>, String> {
        Ok(conn.query_row("SELECT id FROM subcategory WHERE category_id = ?1 AND name = ?2", [cat_id, name], |r| r.get(0)).ok())
    };
    let food = cat(1)?;
    let utilities = cat(3)?;
    let add = |name: &str, cat_id: &str, sub_name: &str, attrs: serde_json::Value, qty: f64| -> Result<(), String> {
        let id = inventory::create_product(
            conn,
            &ProductInput { name: name.into(), category_id: cat_id.into(), subcategory_id: sub(cat_id, sub_name)?, unit: Some("each".into()), attributes: Some(attrs), ..Default::default() },
        )
        .map_err(e)?;
        inventory::add_lots(conn, &id, &LotInput { quantity: qty, acquired_on: today.into(), ..Default::default() }, &[Split { location_id: None, quantity: qty }]).map_err(e)?;
        Ok(())
    };
    use serde_json::json;
    add(
        "Black beans, canned",
        &food,
        "Canned",
        json!({ "servings_per_container": 3.5, "serving_size_measure": "1/2 cup", "serving_size_g": 130, "calories": 110, "protein_g": 7, "total_fat_g": 0.5, "carbs_g": 20, "fiber_g": 7, "sodium_mg": 460, "iron_mg": 1.8, "potassium_mg": 370, "calcium_mg": 40, "storage_type": "Shelf-stable", "needs_heat": false }),
        12.0,
    )?;
    add(
        "White rice",
        &food,
        "Dry goods",
        json!({ "servings_per_container": 45, "serving_size_measure": "1/4 cup dry", "serving_size_g": 45, "calories": 160, "protein_g": 3, "total_fat_g": 0, "carbs_g": 36, "iron_mg": 1.9, "storage_type": "Shelf-stable", "needs_heat": true, "water_per_serving_floz": 4 }),
        2.0,
    )?;
    add(
        "Peanut butter",
        &food,
        "Dry goods",
        json!({ "servings_per_container": 14, "serving_size_measure": "2 tbsp", "serving_size_g": 32, "calories": 190, "protein_g": 7, "total_fat_g": 16, "saturated_fat_g": 3, "carbs_g": 7, "sodium_mg": 140, "storage_type": "Shelf-stable", "needs_heat": false }),
        3.0,
    )?;
    add(
        "Propane cylinder, 1 lb",
        &utilities,
        "Cooking",
        json!({ "fuel_type": "Propane", "fuel_amount": 16.4, "fuel_amount_unit": "oz", "burns_fuel": true, "cooking_kind": "fuel", "stove_row": "propane" }),
        6.0,
    )?;
    add(
        "Camp stove, two burners",
        &utilities,
        "Cooking",
        json!({ "cooking_kind": "stove", "stove_row": "propane", "fuel_type": "Propane", "burns_fuel": true, "fuel_per_meal": 1.64, "fuel_per_meal_unit": "oz" }),
        1.0,
    )?;
    inventory::water::add(
        conn,
        &inventory::water::AddWater { container: "Other".into(), size_gal: Some(5.0), count: 4.0, location_id: None, filled_each: None, sealed: true, on: today.into(), printed_date: None },
    )
    .map_err(e)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// The practice household opens with people, food, water and fuel, and every figure works on it.
    #[test]
    fn opens_with_a_sample_household() {
        let c = super::open("2026-12-07").unwrap();
        let n: i64 = c.query_row("SELECT count(*) FROM person", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);
        let r = crate::readiness::compute(&c, "2026-12-07").unwrap();
        assert_eq!(r.members, 3);
        assert!(r.cooking.days.unwrap() > 0.0);
        assert!(r.water.days.unwrap() > 0.0);
        assert!(!crate::welcome::state(&c, env!("CARGO_PKG_VERSION")).unwrap().needed);
        assert!(!crate::readiness::balance::compute(&c, "2026-12-07").unwrap().nutrients.is_empty());
    }
}
