//! Packing a kit from a checklist (process map, flow E; user decisions 2026-11-20): every
//! item in inventory with a box and a quantity; one save sets what the kit holds. Packing
//! takes the freshest stock first (latest expiry), so a kit lasts longest and older stock
//! stays in the pantry to be used first. Taking something out returns it to where most of
//! that item is kept.

use super::{bad, label_weight_g, unit_weight_g};
use crate::db;
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// One line of a kit's packing checklist.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackOption {
    pub product_id: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    /// Already in this kit.
    pub in_kit: f64,
    /// On hand outside every kit: what can still be packed.
    pub available: f64,
    pub unit_weight_g: Option<f64>,
}

fn kit_location(conn: &Connection, kit_id: &str) -> Result<(String, String), InvError> {
    conn.query_row(
        "SELECT k.location_id, l.name FROM kit k JOIN location l ON l.id = k.location_id WHERE k.id = ?1 AND k.deleted = 0",
        [kit_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| bad("That kit is no longer saved."))
}

/// Every item that is in this kit or could be packed into it.
pub fn pack_options(conn: &Connection, kit_id: &str) -> Result<Vec<PackOption>, InvError> {
    let (loc, _) = kit_location(conn, kit_id)?;
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, c.name, p.unit, p.weight_g, p.volume_ml, p.liquid, p.density_g_ml, p.attributes,
                COALESCE((SELECT sum(h.on_hand) FROM lot_on_hand h WHERE h.product_id = p.id AND h.location_id = ?1), 0),
                COALESCE((SELECT sum(h.on_hand) FROM lot_on_hand h WHERE h.product_id = p.id
                            AND (h.location_id IS NULL OR h.location_id NOT IN (SELECT location_id FROM kit WHERE deleted = 0))), 0)
         FROM product p JOIN category c ON c.id = p.category_id WHERE p.deleted = 0 AND p.active = 1 ORDER BY c.code, 2",
    )?;
    let rows = stmt.query_map([&loc], |r| {
        let (w, v, liq, d): (Option<f64>, Option<f64>, Option<String>, Option<f64>) = (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?);
        let attrs: String = r.get(8)?;
        Ok(PackOption {
            product_id: r.get(0)?,
            name: r.get(1)?,
            category: r.get(2)?,
            unit: r.get(3)?,
            unit_weight_g: unit_weight_g(w, v, liq.as_deref(), d).or_else(|| label_weight_g(&attrs)),
            in_kit: r.get(9)?,
            available: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|o| o.in_kit > 1e-9 || o.available > 1e-9).collect())
}

#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PackLine {
    pub product_id: String,
    /// How many should be in the kit after saving (0 takes it out).
    pub quantity: f64,
}

fn trim(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}") }
}

/// Set what a kit holds, all at once. Returns a sentence saying what changed.
pub fn pack_kit(conn: &Connection, kit_id: &str, lines: &[PackLine]) -> Result<String, InvError> {
    let (loc, kit_name) = kit_location(conn, kit_id)?;
    let tx = db::Atomic::begin(conn)?;
    let (mut packed, mut returned) = (0usize, 0usize);
    for line in lines {
        if line.quantity < 0.0 {
            return Err(bad("A quantity can't be negative."));
        }
        let name: String = tx
            .query_row("SELECT COALESCE(brand || ' ', '') || name FROM product WHERE id = ?1 AND deleted = 0", [&line.product_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| bad("An item on the list is no longer saved."))?;
        let current: f64 = tx.query_row(
            "SELECT COALESCE(sum(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2",
            params![line.product_id, loc],
            |r| r.get(0),
        )?;
        let diff = line.quantity - current;
        if diff > 1e-9 {
            // Pack: the freshest lots outside all kits first.
            let lots: Vec<(String, f64)> = tx
                .prepare(
                    "SELECT id, on_hand FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 1e-9
                       AND (location_id IS NULL OR location_id NOT IN (SELECT location_id FROM kit WHERE deleted = 0))
                     ORDER BY expires_on IS NULL DESC, expires_on DESC, acquired_on DESC",
                )?
                .query_map([&line.product_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            let have: f64 = lots.iter().map(|l| l.1).sum();
            if have + 1e-9 < diff {
                return Err(bad(&format!("Only {} {name} left outside the kits; can't pack {} more.", trim(have), trim(diff))));
            }
            let mut left = diff;
            for (lot, avail) in lots {
                if left <= 1e-9 {
                    break;
                }
                let q = left.min(avail);
                crate::inventory::move_lot(&tx, &lot, Some(&loc), Some(q))?;
                left -= q;
            }
            packed += 1;
        } else if diff < -1e-9 {
            // Take out: back to where most of this item is kept (outside kits), else no location.
            let home: Option<String> = tx
                .query_row(
                    "SELECT location_id FROM lot_on_hand WHERE product_id = ?1 AND location_id IS NOT NULL
                       AND location_id NOT IN (SELECT location_id FROM kit WHERE deleted = 0)
                     GROUP BY location_id ORDER BY sum(on_hand) DESC LIMIT 1",
                    [&line.product_id],
                    |r| r.get(0),
                )
                .optional()?;
            let lots: Vec<(String, f64)> = tx
                .prepare("SELECT id, on_hand FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2 AND on_hand > 1e-9 ORDER BY expires_on IS NULL, expires_on")?
                .query_map(params![line.product_id, loc], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            let mut left = -diff;
            for (lot, avail) in lots {
                if left <= 1e-9 {
                    break;
                }
                let q = left.min(avail);
                crate::inventory::move_lot(&tx, &lot, home.as_deref(), Some(q))?;
                left -= q;
            }
            returned += 1;
        }
    }
    db::log_change(&tx, "kit", Some(kit_id), "packed", &format!("Packed {kit_name}"))?;
    tx.commit()?;
    Ok(format!("{kit_name}: {packed} item{} packed, {returned} taken out.", if packed == 1 { "" } else { "s" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bugout::{kits, save_kit, KitInput};
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};
    use crate::inventory::{add_lots, create_entry, create_location, LotInput, ProductInput, Split};

    #[test]
    fn a_kit_is_packed_from_a_checklist_in_one_save_freshest_first() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let jacob = household::save(&c, None, &PersonInput { name: "Jacob".into(), weight_lb: Some(170.0), ..Default::default() }, "2026-11-20").unwrap();
        let pantry = create_location(&c, None, "Pantry", "storage").unwrap();
        let cat = "ca000000-0000-4000-8000-000000000001".to_string();
        let here = |q: f64| vec![Split { location_id: Some(pantry.clone()), quantity: q }];
        let lot = |q: f64, acq: &str, exp: &str| LotInput {
            quantity: q,
            acquired_on: acq.into(),
            expires_on: Some(exp.into()),
            date_type: Some("best_by".into()),
            ..Default::default()
        };
        let bar = create_entry(&c, &ProductInput { name: "Ration bar".into(), category_id: cat.clone(), ..Default::default() }, Some(&lot(6.0, "2026-01-01", "2027-01-01")), &here(6.0)).unwrap();
        add_lots(&c, &bar, &lot(6.0, "2026-11-01", "2031-01-01"), &here(6.0)).unwrap();
        let water = create_entry(&c, &ProductInput { name: "Water bottle".into(), category_id: cat, ..Default::default() }, Some(&lot(24.0, "2026-11-01", "2028-01-01")), &here(24.0)).unwrap();
        let kit = save_kit(&c, None, &KitInput { kind: "go_bag".into(), owner_id: Some(jacob.clone()), carrier_id: Some(jacob), ..Default::default() }).unwrap();

        // The checklist lists every item with what can be packed.
        let opts = pack_options(&c, &kit).unwrap();
        assert_eq!(opts.iter().find(|o| o.product_id == bar).unwrap().available, 12.0);
        // One save: 4 bars and 6 bottles.
        pack_kit(&c, &kit, &[PackLine { product_id: bar.clone(), quantity: 4.0 }, PackLine { product_id: water.clone(), quantity: 6.0 }]).unwrap();
        let k = &kits(&c).unwrap()[0];
        assert_eq!(k.items.len(), 2);
        // Freshest first: the 4 bars come from the lot that expires in 2031.
        let exp: String = c
            .query_row("SELECT expires_on FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2", params![bar, k.location_id], |r| r.get(0))
            .unwrap();
        assert_eq!(exp, "2031-01-01");
        let b = pack_options(&c, &kit).unwrap().into_iter().find(|o| o.product_id == bar).unwrap();
        assert_eq!((b.in_kit, b.available), (4.0, 8.0));
        // Change your mind: 1 bar and no water; the rest goes back to the pantry.
        pack_kit(&c, &kit, &[PackLine { product_id: bar.clone(), quantity: 1.0 }, PackLine { product_id: water, quantity: 0.0 }]).unwrap();
        let k = &kits(&c).unwrap()[0];
        assert_eq!((k.items.len(), k.items[0].quantity), (1, 1.0));
        let back: f64 = c.query_row("SELECT sum(on_hand) FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2", params![bar, pantry], |r| r.get(0)).unwrap();
        assert_eq!(back, 11.0);
        // Can't pack more than there is.
        assert!(pack_kit(&c, &kit, &[PackLine { product_id: bar, quantity: 50.0 }]).is_err());
    }
}
