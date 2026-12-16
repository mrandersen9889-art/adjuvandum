//! Vehicles for bug-out (docs/bugout-design.md, round 3; user decisions 2026-11-20): each
//! vehicle's mpg and tank size; range = mpg × (the tank's usual fill + gas cans of the same
//! fuel kept with the vehicle or its kit; user, 2026-11-21). Cans kept elsewhere show as
//! "could add X miles". Half a tank by default (Ready.gov: "Keep a half tank of gas in it at
//! all times"). The vehicle with the best mpg is the evacuation default.

use super::bad;
use crate::db::{self, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const ML_PER_GAL: f64 = 3_785.411_784;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Vehicle {
    pub location_id: String,
    pub name: String,
    pub mpg: Option<f64>,
    pub tank_gal: Option<f64>,
    pub fuel_type: String,
    /// The tank's usual fill, 0 to 1.
    pub fill: f64,
    pub notes: Option<String>,
    pub tank_fuel_gal: Option<f64>,
    /// Gas cans of the same fuel kept with it (in the vehicle, a kit inside it, or a vehicle
    /// kit kept nowhere else), in gallons (only those whose size is known).
    pub cans_gal: f64,
    /// The same fuel stored elsewhere (not in any vehicle): it would add range if loaded.
    pub elsewhere_gal: f64,
    pub could_add_miles: Option<f64>,
    /// Fuel items of this type whose size isn't known: not counted.
    pub uncounted: Vec<String>,
    pub range_miles: Option<f64>,
    /// Fuel kept back for leaving: "none", "fill" (fill the tank from its usual fill) or "miles".
    pub reserve: String,
    pub reserve_miles: Option<f64>,
    /// Gallons held back from the stored fuel for it (0 with none, or when mpg or tank is missing).
    pub reserve_gal: f64,
    /// The best mpg of the household's vehicles: the evacuation default.
    pub best: bool,
}

/// One lot of fuel in inventory: where it is and how many gallons (None when the size isn't known).
struct FuelLot {
    name: String,
    fuel_type: String,
    location_id: Option<String>,
    gal: Option<f64>,
}

fn fuel_lots(conn: &Connection) -> Result<Vec<FuelLot>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(p.brand || ' ', '') || p.name, p.unit, p.volume_ml, p.attributes, h.location_id, h.on_hand
         FROM lot_on_hand h JOIN product p ON p.id = h.product_id JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND c.code = 3 AND s.name = 'Fuel' AND h.on_hand > 1e-9",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, f64>(5)?))
    })?;
    let mut out = vec![];
    for row in rows {
        let (name, unit, vol, attrs, location_id, qty) = row?;
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let Some(fuel_type) = a.get("fuel_type").and_then(|v| v.as_str()).map(String::from) else { continue };
        let gal = match vol {
            Some(v) => Some(qty * v / ML_PER_GAL),
            None if unit.to_lowercase().starts_with("gal") => Some(qty),
            None => None,
        };
        out.push(FuelLot { name, fuel_type, location_id, gal });
    }
    Ok(out)
}

/// Each location's parent, and which are vehicles or vehicle kits.
struct Places {
    parent: std::collections::HashMap<String, Option<String>>,
    vehicle: std::collections::HashSet<String>,
    vehicle_kit: std::collections::HashSet<String>,
}

impl Places {
    fn load(conn: &Connection) -> Result<Places, InvError> {
        let mut parent = std::collections::HashMap::new();
        let mut vehicle = std::collections::HashSet::new();
        let mut stmt = conn.prepare("SELECT id, parent_id, kind FROM location WHERE deleted = 0")?;
        for r in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?)))? {
            let (id, p, kind) = r?;
            if kind == "vehicle" {
                vehicle.insert(id.clone());
            }
            parent.insert(id, p);
        }
        let vehicle_kit = conn
            .prepare("SELECT location_id FROM kit WHERE deleted = 0 AND kind = 'vehicle'")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(Places { parent, vehicle, vehicle_kit })
    }
    /// The vehicle a place is in (itself, or any place above it).
    fn vehicle_of(&self, id: &str) -> Option<String> {
        let mut cur = Some(id.to_string());
        let mut hops = 0;
        while let Some(c) = cur {
            if self.vehicle.contains(&c) {
                return Some(c);
            }
            hops += 1;
            if hops > 64 {
                break;
            }
            cur = self.parent.get(&c).cloned().flatten();
        }
        None
    }
    /// A vehicle kit not kept in any vehicle: it rides in whichever vehicle leaves.
    fn in_loose_vehicle_kit(&self, id: &str) -> bool {
        let mut cur = Some(id.to_string());
        let mut hops = 0;
        while let Some(c) = cur {
            if self.vehicle_kit.contains(&c) {
                return self.vehicle_of(&c).is_none();
            }
            hops += 1;
            if hops > 64 {
                break;
            }
            cur = self.parent.get(&c).cloned().flatten();
        }
        false
    }
}

pub fn vehicles(conn: &Connection) -> Result<Vec<Vehicle>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT l.id, l.name, v.mpg, v.tank_gal, COALESCE(v.fuel_type, 'Gasoline'), COALESCE(v.fill, 0.5), v.notes, COALESCE(v.reserve, 'none'), v.reserve_miles
         FROM location l LEFT JOIN vehicle v ON v.location_id = l.id
         WHERE l.deleted = 0 AND l.kind = 'vehicle' ORDER BY l.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<f64>>(2)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<f64>>(8)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let lots = fuel_lots(conn)?;
    let places = Places::load(conn)?;
    let mut out = vec![];
    for (location_id, name, mpg, tank_gal, fuel_type, fill, notes, reserve, reserve_miles) in rows {
        let (mut cans_gal, mut elsewhere_gal, mut uncounted) = (0.0, 0.0, vec![]);
        for l in lots.iter().filter(|l| l.fuel_type == fuel_type) {
            let with_it = l.location_id.as_deref().is_some_and(|p| places.vehicle_of(p).as_deref() == Some(location_id.as_str()) || places.in_loose_vehicle_kit(p));
            match l.gal {
                Some(g) if with_it => cans_gal += g,
                Some(g) => {
                    // Fuel in another vehicle's tank area stays with that vehicle.
                    if l.location_id.as_deref().and_then(|p| places.vehicle_of(p)).is_none() {
                        elsewhere_gal += g;
                    }
                }
                None => {
                    if !uncounted.contains(&l.name) {
                        uncounted.push(l.name.clone());
                    }
                }
            }
        }
        let tank_fuel_gal = tank_gal.map(|t| t * fill);
        let range_miles = mpg.map(|m| m * (tank_fuel_gal.unwrap_or(0.0) + cans_gal));
        let could_add_miles = mpg.filter(|_| elsewhere_gal > 1e-9).map(|m| m * elsewhere_gal);
        let reserve_gal = reserve_gal(&reserve, reserve_miles, mpg, tank_gal, fill);
        out.push(Vehicle { location_id, name, mpg, tank_gal, fuel_type, fill, notes, tank_fuel_gal, cans_gal, elsewhere_gal, could_add_miles, uncounted, range_miles, best: false, reserve, reserve_miles, reserve_gal });
    }
    let best = out.iter().filter_map(|v| v.mpg.map(|m| (m, v.location_id.clone()))).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    if let Some((_, id)) = best {
        for v in out.iter_mut() {
            v.best = v.location_id == id;
        }
    }
    Ok(out)
}

#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VehicleInput {
    pub mpg: Option<f64>,
    pub tank_gal: Option<f64>,
    pub fuel_type: Option<String>,
    pub fill: Option<f64>,
    pub notes: Option<String>,
    /// "none", "fill" or "miles"; left out: unchanged (none for a new vehicle).
    #[serde(default)]
    pub reserve: Option<String>,
    #[serde(default)]
    pub reserve_miles: Option<f64>,
}

pub fn save_vehicle(conn: &Connection, location_id: &str, v: &VehicleInput) -> Result<(), InvError> {
    let kind: Option<String> = conn.query_row("SELECT kind FROM location WHERE id = ?1 AND deleted = 0", [location_id], |r| r.get(0)).ok();
    if kind.as_deref() != Some("vehicle") {
        return Err(bad("Add the vehicle on Locations (kind: vehicle) first."));
    }
    if v.mpg.is_some_and(|m| m <= 0.0) || v.tank_gal.is_some_and(|t| t <= 0.0) {
        return Err(bad("Miles per gallon and tank size must be more than zero."));
    }
    let fill = v.fill.unwrap_or(0.5);
    if !(0.0..=1.0).contains(&fill) {
        return Err(bad("The usual fill is between empty and full."));
    }
    let reserve = v.reserve.as_deref().map(str::trim).filter(|r| !r.is_empty());
    if reserve.is_some_and(|r| !matches!(r, "none" | "fill" | "miles")) {
        return Err(bad("Fuel to keep for leaving is none, a full tank, or enough for some miles."));
    }
    if reserve == Some("miles") && !v.reserve_miles.is_some_and(|m| m > 0.0) {
        return Err(bad("Enter the miles to keep fuel for."));
    }
    let miles = v.reserve_miles.filter(|_| reserve == Some("miles"));
    let now = now_iso();
    conn.execute(
        "INSERT INTO vehicle (location_id, mpg, tank_gal, fuel_type, fill, notes, created_at, modified_at, reserve, reserve_miles)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, COALESCE(?8, 'none'), ?9)
         ON CONFLICT(location_id) DO UPDATE SET mpg = excluded.mpg, tank_gal = excluded.tank_gal, fuel_type = excluded.fuel_type,
           fill = excluded.fill, notes = excluded.notes, modified_at = excluded.modified_at,
           reserve = COALESCE(?8, reserve), reserve_miles = CASE WHEN ?8 IS NULL THEN reserve_miles ELSE ?9 END",
        params![location_id, v.mpg, v.tank_gal, v.fuel_type.clone().unwrap_or_else(|| "Gasoline".into()), fill, v.notes, now, reserve, miles],
    )?;
    db::log_change(conn, "vehicle", Some(location_id), "saved", "Vehicle: mpg and tank")?;
    Ok(())
}

/// Gallons to hold back for leaving in one vehicle: the fuel to fill its tank from its usual fill, or to drive
/// the miles chosen less what is already in the tank. 0 when mpg or tank size is missing.
pub fn reserve_gal(reserve: &str, miles: Option<f64>, mpg: Option<f64>, tank_gal: Option<f64>, fill: f64) -> f64 {
    match (reserve, tank_gal, mpg) {
        ("fill", Some(t), _) => t * (1.0 - fill),
        ("miles", t, Some(m)) if m > 0.0 => (miles.unwrap_or(0.0) / m - t.unwrap_or(0.0) * fill).max(0.0),
        _ => 0.0,
    }
}

/// Fuel held back for leaving, one entry per vehicle that keeps some: its fuel, gallons, and a line saying why.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reserve {
    pub fuel_type: String,
    pub vehicle: String,
    pub gal: f64,
    pub what: String,
}

pub fn reserves(conn: &Connection) -> Result<Vec<Reserve>, InvError> {
    use crate::inventory::fuel::say;
    Ok(vehicles(conn)?
        .into_iter()
        .filter(|v| v.reserve_gal > 1e-9)
        .map(|v| {
            let miles = v.mpg.map(|m| m * (v.reserve_gal + v.tank_fuel_gal.unwrap_or(0.0)));
            let what = match v.reserve.as_str() {
                "fill" => format!("kept to fill the {} to leave", v.name),
                _ => format!("kept so the {} can drive {} miles to leave", v.name, say(v.reserve_miles.unwrap_or(0.0))),
            } + &miles.map(|m| format!(" (about {} miles with what is in the tank)", say(m))).unwrap_or_default();
            Reserve { fuel_type: v.fuel_type, vehicle: v.name, gal: v.reserve_gal, what }
        })
        .collect())
}

/// Add a vehicle from Kits in one step: the location (kind vehicle, also listed under
/// Inventory › Locations) and its mpg and tank, together.
pub fn add_vehicle(conn: &Connection, name: &str, v: &VehicleInput) -> Result<String, InvError> {
    let tx = db::Atomic::begin(conn)?;
    let id = crate::inventory::create_location(conn, None, name, "vehicle")?;
    save_vehicle(conn, &id, v)?;
    tx.commit()?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::inventory::{create_entry, create_location, LotInput, ProductInput, Split};

    #[test]
    fn range_is_mpg_times_half_a_tank_plus_gas_cans_and_the_best_mpg_leads() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let truck = create_location(&c, None, "Truck", "vehicle").unwrap();
        save_vehicle(&c, &truck, &VehicleInput { mpg: Some(18.0), tank_gal: Some(26.0), ..Default::default() }).unwrap();
        // Added from Kits in one step; it is also a location.
        let car = add_vehicle(&c, "Car", &VehicleInput { mpg: Some(32.0), tank_gal: Some(14.0), ..Default::default() }).unwrap();
        let kind: String = c.query_row("SELECT kind FROM location WHERE id = ?1", [&car], |r| r.get(0)).unwrap();
        assert_eq!(kind, "vehicle");
        // Two 5-gallon cans of gasoline in inventory.
        let p = ProductInput {
            name: "Gas can".into(),
            category_id: "ca000000-0000-4000-8000-000000000003".into(),
            subcategory_id: Some(crate::templates::subcategory_id(3, "Fuel")),
            attributes: Some(serde_json::json!({ "fuel_type": "Gasoline" })),
            ..Default::default()
        };
        let can = create_entry(&c, &p, Some(&LotInput { quantity: 2.0, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() }), &[]).unwrap();
        // Size unknown: not counted, and named.
        let v = vehicles(&c).unwrap();
        assert_eq!(v.iter().find(|x| x.name == "Car").unwrap().uncounted, ["Gas can"]);
        crate::bugout::set_weight(&c, &can, &crate::bugout::WeightInput { volume_ml: Some(5.0 * ML_PER_GAL), liquid: Some("gasoline".into()), ..Default::default() }).unwrap();
        let v = vehicles(&c).unwrap();
        let carv = v.iter().find(|x| x.name == "Car").unwrap();
        // The cans sit in the garage, not with the car: 32 mpg × 14 × 0.5 = 224 miles, and they could add 320.
        assert!((carv.range_miles.unwrap() - 224.0).abs() < 1e-6, "{:?}", carv.range_miles);
        assert!((carv.could_add_miles.unwrap() - 320.0).abs() < 1e-6);
        // In the car's trunk kit, they count: 32 × (7 + 10) = 544 miles.
        let trunk = create_location(&c, Some(&car), "Trunk kit", "storage").unwrap();
        crate::inventory::add_lots(&c, &can, &LotInput { quantity: 1.0, acquired_on: "2026-11-02".into(), date_type: Some("none".into()), ..Default::default() }, &[Split { location_id: Some(trunk.clone()), quantity: 1.0 }]).unwrap();
        let v = vehicles(&c).unwrap();
        let carv = v.iter().find(|x| x.name == "Car").unwrap();
        assert!((carv.cans_gal - 5.0).abs() < 1e-6 && (carv.elsewhere_gal - 10.0).abs() < 1e-6, "{carv:?}");
        // The truck doesn't count the car's can, nor list it as could-add.
        let truckv = v.iter().find(|x| x.name == "Truck").unwrap();
        assert!(truckv.cans_gal == 0.0 && (truckv.elsewhere_gal - 10.0).abs() < 1e-6);
        assert!(carv.best);
        assert!(!v.iter().find(|x| x.name == "Truck").unwrap().best);
        assert!(save_vehicle(&c, &car, &VehicleInput { fill: Some(1.5), ..Default::default() }).is_err());
        let shelf = create_location(&c, None, "Shelf", "storage").unwrap();
        assert!(save_vehicle(&c, &shelf, &VehicleInput::default()).is_err());
    }
}
