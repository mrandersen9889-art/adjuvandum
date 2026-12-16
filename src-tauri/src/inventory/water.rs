//! Water (author, 2026-11-30: "it needs to be a clear and concise process to ensure that this
//! vital item is accurately recorded"). The one place stored water is counted: Inventory › Water,
//! Readiness, the bug-out check, the "!" window and the reports all read it from here.
//!
//! ```text
//!  a container group = one lot of a Water product: how many containers, where, how full,
//!                      when filled, and when to refresh it
//!  gallons in a group = containers × gallons in each
//!      gallons in each = the lot's own figure (partly used, refilled)
//!                      else the product's "currently filled" figure
//!                      else, for water counted in gallons or litres, 1 container = 1 unit
//!  refresh by        = filled yourself: 6 months after filling (Ready.gov);
//!                      store-bought, sealed: the date printed on it (none: no date)
//!  sources           = rain barrels, a well, a spring, a creek: listed, never counted as stored
//! ```

use super::{bad, parse_date, path_of, InvError};
use crate::db::{self, new_id, now_iso};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const GAL_PER_LITER: f64 = 0.264_172;
/// Ready.gov: replace water you stored yourself every six months.
pub const REFRESH_MONTHS: i64 = 6;
/// Ready.gov: at least a gallon per person per day, two weeks if you can.
pub const GOAL_DAYS: f64 = 14.0;

/// The container sizes offered when water is added (gallons each). "Other" asks for the size.
pub const CONTAINERS: &[(&str, f64)] = &[
    ("1-gallon jug", 1.0),
    ("2.5-gallon jug", 2.5),
    ("5-gallon jug", 5.0),
    ("7-gallon container", 7.0),
    ("15-gallon drum", 15.0),
    ("30-gallon drum", 30.0),
    ("55-gallon drum", 55.0),
    ("Case of 24 bottles (16.9 oz)", 24.0 * 16.9 / 128.0),
    ("Case of 12 bottles (1 liter)", 12.0 * GAL_PER_LITER),
    ("Bathtub bladder (100 gallons)", 100.0),
];

pub const SOURCE_KINDS: &[(&str, &str)] = &[
    ("rain", "Rain barrel or rain catchment"),
    ("well", "Well"),
    ("spring", "Spring"),
    ("surface", "Creek, river, pond or lake"),
    ("municipal", "Town supply (tap)"),
    ("other", "Other"),
];

fn num(a: &serde_json::Value, k: &str) -> Option<f64> {
    a.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}

/// Gallons in one container (one unit) of a water product, from what was recorded about it.
pub fn gallons_each(attrs: &serde_json::Value, unit: &str, volume_ml: Option<f64>) -> Option<f64> {
    if let Some(f) = num(attrs, "filled_gal") {
        return Some(f);
    }
    if let Some(c) = num(attrs, "capacity_gal") {
        return Some(c); // a container with a size and no "filled" figure is taken as full
    }
    match unit.trim().to_lowercase().as_str() {
        "gal" | "gallon" | "gallons" => Some(1.0),
        "l" | "liter" | "liters" | "litre" | "litres" => Some(GAL_PER_LITER),
        _ => volume_ml.map(|ml| ml / 3785.411_784),
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WaterGroup {
    pub lot_id: String,
    pub product_id: String,
    pub name: String,
    pub container: String,
    pub location_id: Option<String>,
    /// "Home › Basement › Shelf B", or None when the place was never recorded.
    pub place: Option<String>,
    pub containers: f64,
    /// Size of each container, if known.
    pub capacity_each: Option<f64>,
    pub gallons_each: Option<f64>,
    pub gallons: f64,
    /// Store-bought and sealed, or filled at home.
    pub sealed: bool,
    pub filled_on: String,
    pub refresh_by: Option<String>,
    /// Refresh date reached or passed.
    pub due: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WaterSource {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub kind_label: String,
    pub place: Option<String>,
    pub capacity_gal: Option<f64>,
    pub treat: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WaterView {
    pub groups: Vec<WaterGroup>,
    /// Filled water, in gallons.
    pub stored_gal: f64,
    /// Room in containers that are not full (they can be filled before a storm).
    pub empty_gal: f64,
    pub people: usize,
    pub per_person_day_gal: f64,
    /// Stored water ÷ (people × a gallon a day), before the water food needs to prepare.
    pub days: Option<f64>,
    pub goal_days: f64,
    pub goal_gal: f64,
    /// Groups with a size or amount not recorded: they count as nothing until it is.
    pub unknown: usize,
    pub due: usize,
    pub sources: Vec<WaterSource>,
    pub containers: Vec<(String, f64)>,
    pub source_kinds: Vec<(String, String)>,
}

/// Every group of stored water, one per lot that still has containers on hand.
pub fn groups(conn: &Connection, today: &str) -> Result<Vec<WaterGroup>, InvError> {
    let rows: Vec<(String, String, String, String, String, Option<f64>, Option<String>, f64, Option<f64>, String, Option<String>)> = conn
        .prepare(
            "SELECT l.id, p.id, p.name, p.attributes, p.unit, p.volume_ml, l.location_id, l.on_hand, l.filled_each, l.acquired_on, l.expires_on
             FROM lot_on_hand l JOIN product p ON p.id = l.product_id AND p.deleted = 0
             JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
             WHERE c.code = 1 AND s.name = 'Water' AND l.on_hand > 0
             ORDER BY p.name, l.acquired_on",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (lot_id, product_id, name, attrs, unit, vol, loc, on_hand, filled_each, filled_on, refresh_by) in rows {
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let each = filled_each.or_else(|| gallons_each(&a, &unit, vol));
        let capacity_each = num(&a, "capacity_gal").or(each.filter(|_| filled_each.is_none() && num(&a, "filled_gal").is_none()));
        let place = match &loc {
            Some(l) => Some(path_of(conn, l)?.join(" › ")),
            None => None,
        };
        let sealed = a.get("treated").and_then(|v| v.as_str()) == Some("Sealed (store-bought)");
        out.push(WaterGroup {
            due: refresh_by.as_deref().is_some_and(|d| d <= today),
            lot_id,
            product_id,
            container: a.get("container_type").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| name.clone()),
            name,
            location_id: loc,
            place,
            containers: on_hand,
            capacity_each,
            gallons_each: each,
            gallons: each.map(|e| e * on_hand).unwrap_or(0.0),
            sealed,
            filled_on,
            refresh_by,
        });
    }
    Ok(out)
}

/// (filled gallons, total container capacity in gallons): what Readiness counts.
pub fn totals(conn: &Connection, today: &str) -> Result<(f64, f64), InvError> {
    let g = groups(conn, today)?;
    let stored: f64 = g.iter().map(|x| x.gallons).sum();
    let capacity: f64 = g.iter().map(|x| x.capacity_each.unwrap_or(x.gallons_each.unwrap_or(0.0)) * x.containers).sum();
    Ok((stored, capacity.max(stored)))
}

/// Gallons in one container of a product (for the bug-out check: what is carried).
pub fn product_gallons_each(conn: &Connection, product_id: &str) -> Result<Option<f64>, InvError> {
    let (attrs, unit, vol): (String, String, Option<f64>) =
        conn.query_row("SELECT attributes, unit, volume_ml FROM product WHERE id = ?1", [product_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(gallons_each(&serde_json::from_str(&attrs).unwrap_or_default(), &unit, vol))
}

pub fn sources(conn: &Connection) -> Result<Vec<WaterSource>, InvError> {
    let rows: Vec<(String, String, String, Option<String>, Option<f64>, i64, Option<String>)> = conn
        .prepare("SELECT id, name, kind, place, capacity_gal, treat, notes FROM water_source WHERE deleted = 0 ORDER BY created_at")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, name, kind, place, capacity_gal, treat, notes)| WaterSource {
            kind_label: SOURCE_KINDS.iter().find(|(k, _)| *k == kind).map(|(_, l)| l.to_string()).unwrap_or_else(|| kind.clone()),
            id,
            name,
            kind,
            place,
            capacity_gal,
            treat: treat == 1,
            notes,
        })
        .collect())
}

/// The same people Readiness counts, so both water figures agree.
fn household_size(conn: &Connection, today: &str) -> Result<usize, InvError> {
    Ok(crate::readiness::load_members(conn, today)?.0.len())
}

pub fn view(conn: &Connection, today: &str) -> Result<WaterView, InvError> {
    let groups = groups(conn, today)?;
    let stored: f64 = groups.iter().map(|g| g.gallons).sum();
    let empty: f64 = groups.iter().filter_map(|g| g.capacity_each.zip(g.gallons_each).map(|(c, e)| ((c - e).max(0.0)) * g.containers)).sum();
    let people = household_size(conn, today)?;
    let per = crate::readiness::WATER_GAL_PER_PERSON_DAY;
    Ok(WaterView {
        stored_gal: stored,
        empty_gal: empty,
        people,
        per_person_day_gal: per,
        days: (people > 0).then(|| stored / (people as f64 * per)),
        goal_days: GOAL_DAYS,
        goal_gal: people as f64 * per * GOAL_DAYS,
        unknown: groups.iter().filter(|g| g.gallons_each.is_none()).count(),
        due: groups.iter().filter(|g| g.due).count(),
        groups,
        sources: sources(conn)?,
        containers: CONTAINERS.iter().map(|(n, g)| (n.to_string(), *g)).collect(),
        source_kinds: SOURCE_KINDS.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
    })
}

fn months_after(date: &str, months: i64) -> Result<String, InvError> {
    let d = parse_date(date)?;
    let total = d.month() as i64 - 1 + months;
    let (y, m) = (d.year() as i64 + total.div_euclid(12), total.rem_euclid(12) + 1);
    let month = time::Month::try_from(m as u8).map_err(|_| bad("Bad month."))?;
    let last = time::util::days_in_month(month, y as i32);
    let day = d.day().min(last);
    Ok(time::Date::from_calendar_date(y as i32, month, day).map_err(|_| bad("Bad date."))?.to_string())
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AddWater {
    /// One of CONTAINERS, or "Other" with size_gal.
    pub container: String,
    pub size_gal: Option<f64>,
    pub count: f64,
    pub location_id: Option<String>,
    /// Gallons in each container now; None = full.
    pub filled_each: Option<f64>,
    /// Store-bought and sealed (true), or filled at home.
    pub sealed: bool,
    /// When it was filled (home) or bought (store).
    pub on: String,
    /// The date printed on store-bought water, if any.
    pub printed_date: Option<String>,
}

/// Add water in one step: the container kind becomes (or reuses) a Water product, and this group
/// becomes one lot with its place, fill date and refresh date.
pub fn add(conn: &Connection, w: &AddWater) -> Result<String, InvError> {
    let size = CONTAINERS.iter().find(|(n, _)| *n == w.container).map(|(_, g)| *g).or(w.size_gal).filter(|g| *g > 0.0);
    let Some(size) = size else {
        return Err(bad("How many gallons does each container hold?"));
    };
    if !(w.count > 0.0) {
        return Err(bad("How many containers?"));
    }
    parse_date(&w.on)?;
    let filled = w.filled_each.unwrap_or(size).clamp(0.0, size);
    let container = if CONTAINERS.iter().any(|(n, _)| *n == w.container) { w.container.clone() } else { format!("{} gallon container", crate::community::table::trim_num(size)) };
    let refresh_by = match (w.sealed, &w.printed_date) {
        (true, Some(d)) if !d.trim().is_empty() => Some(parse_date(d).map(|_| d.clone())?),
        (true, _) => None,
        (false, _) if filled > 0.0 => Some(months_after(&w.on, REFRESH_MONTHS)?),
        _ => None,
    };
    let name = format!("Water, {}", container.to_lowercase());
    let kind = if w.sealed { "Sealed (store-bought)" } else { "Treated" };
    let tx = db::Atomic::begin(conn)?;
    let sub = crate::templates::subcategory_id(1, "Water");
    let existing: Option<String> = tx
        .query_row(
            "SELECT id FROM product WHERE deleted = 0 AND name = ?1 AND subcategory_id = ?2 AND json_extract(attributes, '$.treated') = ?3",
            params![name, sub, kind],
            |r| r.get(0),
        )
        .optional()?;
    let pid = match existing {
        Some(p) => p,
        None => {
            let cat: String = tx.query_row("SELECT id FROM category WHERE code = 1", [], |r| r.get(0))?;
            super::create_product(
                &tx,
                &super::ProductInput {
                    name: name.clone(),
                    category_id: cat,
                    subcategory_id: Some(sub),
                    unit: Some("each".into()),
                    attributes: Some(serde_json::json!({ "capacity_gal": size, "filled_gal": size, "container_type": container, "treated": kind })),
                    critical: true,
                    ..Default::default()
                },
            )?
        }
    };
    let lot = super::LotInput {
        quantity: w.count,
        acquired_on: w.on.clone(),
        expires_on: refresh_by,
        date_type: Some(if w.sealed { "best_by" } else { "use_by" }.into()),
        ..Default::default()
    };
    let lots = super::add_lots(&tx, &pid, &lot, &[super::Split { location_id: w.location_id.clone(), quantity: w.count }])?;
    for l in &lots {
        tx.execute("UPDATE lot SET filled_each = ?2 WHERE id = ?1", params![l, filled])?;
    }
    tx.commit()?;
    Ok(lots.into_iter().next().unwrap_or_default())
}

/// "Refilled today": full again, filled today, refresh in six months.
pub fn refilled(conn: &Connection, lot_id: &str, on: &str) -> Result<(), InvError> {
    let g = one(conn, lot_id)?;
    let size = g.capacity_each.or(g.gallons_each).ok_or_else(|| bad("Record the size of these containers first (Change)."))?;
    let refresh = months_after(on, REFRESH_MONTHS)?;
    conn.execute(
        "UPDATE lot SET filled_each = ?2, acquired_on = ?3, expires_on = ?4, date_type = 'use_by', modified_at = ?5 WHERE id = ?1",
        params![lot_id, size, on, refresh, now_iso()],
    )?;
    db::log_change(conn, "lot", Some(lot_id), "updated", &format!("Water refilled: {} ({} gal each), refresh by {refresh}", g.container, crate::community::table::trim_num(size)))?;
    Ok(())
}

/// How full each container is now (some used, some poured into another).
pub fn set_filled(conn: &Connection, lot_id: &str, gallons_each: f64) -> Result<(), InvError> {
    let g = one(conn, lot_id)?;
    if !(gallons_each >= 0.0) || g.capacity_each.is_some_and(|c| gallons_each > c + 1e-9) {
        return Err(bad(&format!("Between 0 and {} gallons each.", crate::community::table::trim_num(g.capacity_each.unwrap_or(gallons_each)))));
    }
    conn.execute("UPDATE lot SET filled_each = ?2, modified_at = ?3 WHERE id = ?1", params![lot_id, gallons_each, now_iso()])?;
    Ok(())
}

fn one(conn: &Connection, lot_id: &str) -> Result<WaterGroup, InvError> {
    groups(conn, "9999-12-31")?.into_iter().find(|g| g.lot_id == lot_id).ok_or_else(|| bad("That water is no longer in the inventory."))
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SourceInput {
    pub name: String,
    pub kind: String,
    pub place: Option<String>,
    pub capacity_gal: Option<f64>,
    pub treat: bool,
    pub notes: Option<String>,
}

pub fn save_source(conn: &Connection, id: Option<&str>, s: &SourceInput) -> Result<String, InvError> {
    if s.name.trim().is_empty() {
        return Err(bad("Give the source a name (\"Rain barrel by the garage\")."));
    }
    if !SOURCE_KINDS.iter().any(|(k, _)| *k == s.kind) {
        return Err(bad("Choose what kind of source it is."));
    }
    let clean = |x: &Option<String>| x.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE water_source SET name=?2, kind=?3, place=?4, capacity_gal=?5, treat=?6, notes=?7, modified_at=?8 WHERE id=?1",
                params![id, s.name.trim(), s.kind, clean(&s.place), s.capacity_gal, s.treat, clean(&s.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO water_source (id, name, kind, place, capacity_gal, treat, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                params![id, s.name.trim(), s.kind, clean(&s.place), s.capacity_gal, s.treat, clean(&s.notes), now],
            )?;
            id
        }
    };
    Ok(id)
}

pub fn delete_source(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE water_source SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};

    const TODAY: &str = "2026-11-30";

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        for name in ["Adult one", "Adult two"] {
            let p = PersonInput { name: name.into(), birth_date: Some("1990-03-01".into()), sex: Some("female".into()), height_feet: Some(5.0), height_inches: Some(6.0), weight_lb: Some(150.0), activity_level: Some("low_active".into()), ..Default::default() };
            household::save(&c, None, &p, TODAY).unwrap();
        }
        (dir, c)
    }

    /// One clear process (author, 2026-11-30): added by container, kept by place, refreshed on time;
    /// and the same gallons in Inventory › Water, Readiness and the reports.
    #[test]
    fn water_is_added_by_container_kept_by_place_and_counted_the_same_everywhere() {
        let (_d, c) = db();
        let basement = super::super::create_location(&c, None, "Basement", "room").unwrap();
        let garage = super::super::create_location(&c, None, "Garage", "room").unwrap();
        // Three 5-gallon jugs filled at home; a case of bottles bought; a 55-gallon drum half full.
        let jugs = add(&c, &AddWater { container: "5-gallon jug".into(), count: 3.0, location_id: Some(basement.clone()), on: "2026-06-30".into(), ..Default::default() }).unwrap();
        add(&c, &AddWater { container: "Case of 24 bottles (16.9 oz)".into(), count: 2.0, location_id: Some(basement), sealed: true, on: TODAY.into(), printed_date: Some("2028-05-01".into()), ..Default::default() }).unwrap();
        add(&c, &AddWater { container: "55-gallon drum".into(), count: 1.0, location_id: Some(garage), filled_each: Some(27.5), on: TODAY.into(), ..Default::default() }).unwrap();
        assert!(add(&c, &AddWater { container: "Other".into(), count: 1.0, on: TODAY.into(), ..Default::default() }).is_err(), "a size is needed");

        let v = view(&c, TODAY).unwrap();
        let bottles = 2.0 * 24.0 * 16.9 / 128.0;
        assert!((v.stored_gal - (15.0 + bottles + 27.5)).abs() < 1e-9, "{}", v.stored_gal);
        assert!((v.empty_gal - 27.5).abs() < 1e-9, "the half-empty drum has room for 27.5");
        assert_eq!(v.people, 2);
        assert!((v.days.unwrap() - v.stored_gal / 2.0).abs() < 1e-9);
        assert_eq!(v.goal_gal, 28.0);
        let j = v.groups.iter().find(|g| g.lot_id == jugs).unwrap();
        assert_eq!((j.place.as_deref(), j.refresh_by.as_deref(), j.due), (Some("Basement"), Some("2026-12-30"), false), "filled at home: six months");
        let b = v.groups.iter().find(|g| g.sealed).unwrap();
        assert_eq!(b.refresh_by.as_deref(), Some("2028-05-01"), "store-bought: the printed date");

        // The same figure in Readiness (before what the food needs to prepare: no food here).
        let r = crate::readiness::compute(&c, TODAY).unwrap();
        assert!((r.water.stored_gal - v.stored_gal).abs() < 1e-9);
        // And in the report.
        let rep = crate::reports::build::build(&c, "readiness", TODAY).unwrap();
        let s = rep.sections.iter().find(|s| s.title == "Water").expect("a Water section");
        assert!(s.note.as_deref().unwrap().starts_with(&format!("{:.1} gallons stored, and room for 27.5 more", v.stored_gal)), "{:?}", s.note);
        assert_eq!(s.table.as_ref().unwrap().rows.len(), 3);

        // Six months on: due, reminded; Refilled today puts it right.
        let later = "2026-12-30";
        assert_eq!(view(&c, later).unwrap().due, 1);
        assert!(crate::attention::attention(&c, later).unwrap().caution.iter().any(|a| a.key == "water-refresh"));
        refilled(&c, &jugs, later).unwrap();
        let j = view(&c, later).unwrap().groups.into_iter().find(|g| g.lot_id == jugs).unwrap();
        assert_eq!((j.filled_on.as_str(), j.refresh_by.as_deref(), j.due), (later, Some("2027-06-30"), false));
        // Some used from the drum.
        let drum = view(&c, TODAY).unwrap().groups.into_iter().find(|g| g.container == "55-gallon drum").unwrap();
        set_filled(&c, &drum.lot_id, 10.0).unwrap();
        assert!(set_filled(&c, &drum.lot_id, 60.0).is_err());
        assert!((view(&c, TODAY).unwrap().groups.iter().find(|g| g.lot_id == drum.lot_id).unwrap().gallons - 10.0).abs() < 1e-9);
    }

    /// Water entered the old ways still counts: in gallons (or litres) with no container size, or
    /// with a size but no "filled" figure. Water with nothing recorded counts as none, and says so.
    #[test]
    fn water_entered_in_gallons_counts_and_unknown_sizes_are_flagged() {
        let (_d, c) = db();
        let cat: String = c.query_row("SELECT id FROM category WHERE code = 1", [], |r| r.get(0)).unwrap();
        let sub = crate::templates::subcategory_id(1, "Water");
        let mk = |name: &str, unit: &str, attrs: serde_json::Value, qty: f64| {
            super::super::create_entry(
                &c,
                &super::super::ProductInput { name: name.into(), category_id: cat.clone(), subcategory_id: Some(sub.clone()), unit: Some(unit.into()), attributes: Some(attrs), ..Default::default() },
                Some(&super::super::LotInput { quantity: qty, acquired_on: TODAY.into(), ..Default::default() }),
                &[],
            )
            .unwrap()
        };
        mk("Tap water", "gallon", serde_json::json!({}), 20.0);
        mk("Spring water", "L", serde_json::json!({}), 10.0);
        mk("Blue barrel", "each", serde_json::json!({ "capacity_gal": 30.0 }), 1.0);
        mk("Mystery jugs", "each", serde_json::json!({}), 4.0);
        let v = view(&c, TODAY).unwrap();
        assert!((v.stored_gal - (20.0 + 10.0 * GAL_PER_LITER + 30.0)).abs() < 1e-9, "{}", v.stored_gal);
        assert_eq!(v.unknown, 1);
        assert!(crate::attention::attention(&c, TODAY).unwrap().caution.iter().any(|a| a.key == "water-size"));
        let id = save_source(&c, None, &SourceInput { name: "Rain barrel by the garage".into(), kind: "rain".into(), capacity_gal: Some(55.0), treat: true, ..Default::default() }).unwrap();
        assert_eq!(view(&c, TODAY).unwrap().sources[0].kind_label, "Rain barrel or rain catchment");
        assert!((view(&c, TODAY).unwrap().stored_gal - v.stored_gal).abs() < 1e-9, "a source is never stored water");
        delete_source(&c, &id).unwrap();
        assert!(view(&c, TODAY).unwrap().sources.is_empty());
    }
}
