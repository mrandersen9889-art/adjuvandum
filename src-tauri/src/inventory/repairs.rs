//! Needs repair (user decision 2026-11-20): equipment and other goods that are not eaten can
//! be set aside as needing repair. They stay owned and on hand, but don't count as ready
//! (days covered, Test Run, the kit check) until marked fixed. Fixing can log what the
//! repair used (parts, glue, fuel), taken from stock in the same step.

use super::{bad, parse_date, reduce, InvError};
use crate::db::{self, new_id, now_iso};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Categories that can't be "repaired": 1 Food and Water, 2 Medicine.
const NOT_REPAIRABLE: &[i64] = &[1, 2];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Repair {
    pub id: String,
    pub product_id: String,
    pub quantity: f64,
    pub what_wrong: Option<String>,
    pub since_on: String,
    pub fixed_on: Option<String>,
    pub fix_notes: Option<String>,
    /// What the repair cost (parts bought, a bill), optional; and its currency when not the household's.
    pub cost_cents: Option<i64>,
    pub currency: Option<String>,
}

/// How many of a product are set aside for repair now.
pub fn open_quantity(conn: &Connection, product_id: &str) -> Result<f64, InvError> {
    Ok(conn.query_row(
        "SELECT COALESCE(sum(quantity), 0) FROM repair WHERE product_id = ?1 AND fixed_on IS NULL AND deleted = 0",
        [product_id],
        |r| r.get(0),
    )?)
}

pub fn list(conn: &Connection, product_id: &str) -> Result<Vec<Repair>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT id, product_id, quantity, what_wrong, since_on, fixed_on, fix_notes, cost_cents, currency FROM repair
         WHERE product_id = ?1 AND deleted = 0 ORDER BY fixed_on IS NOT NULL, since_on DESC",
    )?;
    let rows = stmt.query_map([product_id], |r| {
        Ok(Repair { id: r.get(0)?, product_id: r.get(1)?, quantity: r.get(2)?, what_wrong: r.get(3)?, since_on: r.get(4)?, fixed_on: r.get(5)?, fix_notes: r.get(6)?, cost_cents: r.get(7)?, currency: r.get(8)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Set some of a product aside as needing repair.
pub fn set_aside(conn: &Connection, product_id: &str, quantity: f64, what_wrong: Option<&str>, on: &str) -> Result<String, InvError> {
    parse_date(on)?;
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT p.name, c.code FROM product p JOIN category c ON c.id = p.category_id WHERE p.id = ?1 AND p.deleted = 0",
            [product_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (name, code) = row.ok_or_else(|| bad("That item is no longer saved."))?;
    if NOT_REPAIRABLE.contains(&code) {
        return Err(bad("Food, water and medicine can't be repaired. Take it out as spoiled or expired instead."));
    }
    if !(quantity > 0.0) {
        return Err(bad("Quantity must be more than zero."));
    }
    let on_hand: f64 = conn.query_row("SELECT COALESCE(sum(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1", [product_id], |r| r.get(0))?;
    let free = on_hand - open_quantity(conn, product_id)?;
    if quantity > free + 1e-9 {
        return Err(bad(&format!("Only {} on hand that isn't already set aside for repair.", fmt(free))));
    }
    let id = new_id();
    let now = now_iso();
    let what = what_wrong.map(str::trim).filter(|s| !s.is_empty());
    conn.execute(
        "INSERT INTO repair (id, product_id, quantity, what_wrong, since_on, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, product_id, quantity, what, on, now],
    )?;
    db::log_change(conn, "repair", Some(&id), "created", &format!("Needs repair: {} {name}", fmt(quantity)))?;
    Ok(id)
}

#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UsedInRepair {
    pub product_id: String,
    pub quantity: f64,
}

/// Mark a repair fixed. What it used is taken from stock (reason "used"), optionally; what it cost in
/// money (parts bought, a repairman's bill) is kept too, optionally (author, 2026-11-30).
pub fn fix(conn: &Connection, repair_id: &str, on: &str, notes: Option<&str>, used: &[UsedInRepair]) -> Result<(), InvError> {
    fix_with_cost(conn, repair_id, on, notes, used, None, None)
}

pub fn fix_with_cost(conn: &Connection, repair_id: &str, on: &str, notes: Option<&str>, used: &[UsedInRepair], cost_cents: Option<i64>, currency: Option<&str>) -> Result<(), InvError> {
    parse_date(on)?;
    if cost_cents.is_some_and(|c| c < 0) {
        return Err(bad("A cost cannot be below zero."));
    }
    let currency = if cost_cents.is_some() { crate::money::check(currency)? } else { None };
    let row: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT p.name, r.fixed_on FROM repair r JOIN product p ON p.id = r.product_id WHERE r.id = ?1 AND r.deleted = 0",
            [repair_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (name, fixed) = row.ok_or_else(|| bad("That repair is no longer saved."))?;
    if fixed.is_some() {
        return Err(bad("That repair is already marked fixed."));
    }
    let tx = db::Atomic::begin(conn)?;
    let note = format!("Used to repair {name}");
    for u in used.iter().filter(|u| u.quantity > 0.0) {
        reduce(&tx, &u.product_id, u.quantity, "used", on, None, Some(&note))?;
    }
    tx.execute(
        "UPDATE repair SET fixed_on = ?2, fix_notes = ?3, modified_at = ?4, cost_cents = ?5, currency = ?6 WHERE id = ?1",
        params![repair_id, on, notes.map(str::trim).filter(|s| !s.is_empty()), now_iso(), cost_cents, currency],
    )?;
    db::log_change(&tx, "repair", Some(repair_id), "fixed", &format!("Repaired: {name}"))?;
    tx.commit()?;
    Ok(())
}

fn fmt(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::inventory::{create_entry, LotInput, ProductInput};

    const TODAY: &str = "2026-11-20";

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        (dir, c)
    }

    fn item(c: &Connection, name: &str, code: i64, qty: f64) -> String {
        let p = ProductInput { name: name.into(), category_id: format!("ca000000-0000-4000-8000-00000000000{code}"), ..Default::default() };
        let lot = LotInput { quantity: qty, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
        create_entry(c, &p, Some(&lot), &[]).unwrap()
    }

    #[test]
    fn losses_can_be_broken_lost_or_stolen_and_old_reductions_survive_the_rebuild() {
        let (_d, c) = db();
        let lamp = item(&c, "Lantern", 3, 4.0);
        reduce(&c, &lamp, 1.0, "used", TODAY, None, None).unwrap();
        for r in ["broken", "lost", "stolen"] {
            reduce(&c, &lamp, 1.0, r, TODAY, None, None).unwrap();
        }
        let on_hand: f64 = c.query_row("SELECT sum(on_hand) FROM lot_on_hand WHERE product_id = ?1", [&lamp], |r| r.get(0)).unwrap();
        assert_eq!(on_hand, 0.0);
        assert!(reduce(&c, &lamp, 1.0, "misplaced", TODAY, None, None).is_err());
    }

    #[test]
    fn repairs_set_aside_equipment_not_food_and_fixing_logs_what_it_used() {
        let (_d, c) = db();
        let gen = item(&c, "Generator", 3, 2.0);
        let glue = item(&c, "Epoxy", 8, 3.0);
        let rice = item(&c, "Rice", 1, 2.0);
        assert!(set_aside(&c, &rice, 1.0, None, TODAY).is_err(), "food can't be repaired");
        assert!(set_aside(&c, &gen, 3.0, None, TODAY).is_err(), "only 2 on hand");
        let id = set_aside(&c, &gen, 1.0, Some("Won't start"), TODAY).unwrap();
        assert_eq!(open_quantity(&c, &gen).unwrap(), 1.0);
        assert!(set_aside(&c, &gen, 2.0, None, TODAY).is_err(), "only 1 left that isn't set aside");
        // Still owned (on hand 2), but readiness counts only 1 as ready.
        let ready = crate::readiness::stocked(&c, crate::inventory::parse_date(TODAY).unwrap()).unwrap();
        assert_eq!(ready.iter().find(|s| s.id == gen).unwrap().countable, 1.0);
        // Fixed, using 1 tube of epoxy.
        fix(&c, &id, TODAY, Some("New spark plug"), &[UsedInRepair { product_id: glue.clone(), quantity: 1.0 }]).unwrap();
        assert_eq!(open_quantity(&c, &gen).unwrap(), 0.0);
        let epoxy: f64 = c.query_row("SELECT sum(on_hand) FROM lot_on_hand WHERE product_id = ?1", [&glue], |r| r.get(0)).unwrap();
        assert_eq!(epoxy, 2.0);
        assert!(fix(&c, &id, TODAY, None, &[]).is_err(), "already fixed");
        assert_eq!(list(&c, &gen).unwrap()[0].fixed_on.as_deref(), Some(TODAY));
    }
}
