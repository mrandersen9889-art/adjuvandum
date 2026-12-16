//! Phase 7, bug-out part A (docs/bugout-design.md): item weights, kits, grab marks and
//! carry capacity.
//!
//! ```text
//! product.weight_g | product.volume_ml × density(liquid) ──► weight per container
//! kit ── location (storage) ◄── lots moved in ("Packed") ──► computed weight; a weighed bag wins
//! product.grab ("Grab when leaving": stays where it is) ──► the list to organize (Bug-out screen)
//! person: body weight × ability % (household) | stated limit (cooperating relations) ──► carry limit
//! kit.carrier_id ──► each carrier's load against their limit
//! ```
//! Weights are stored metric and shown in US units first (standing user rule).

#[cfg(test)]
mod tests;
pub mod pack;
pub mod grab;
pub mod check;
pub mod vehicles;
pub mod evac;
pub mod papers;
pub mod towns;

use crate::db::{self, new_id, now_iso};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

pub const HOUSEHOLD_CIRCLE: &str = "c0000000-0000-4000-8000-000000000001";
pub const GRAMS_PER_POUND: f64 = 453.592_37;

// ------------------------------------------------------------- liquids

/// A liquid's weight per volume. `source` is a number in [`SOURCES`].
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Liquid {
    pub key: &'static str,
    pub name: &'static str,
    pub g_per_ml: f64,
    pub source: i64,
}

/// Water by default (USGS: 1 g/mL). Fuels from EPA Table MM-1, converted from metric tons
/// per 42-gallon barrel (158.987 L): gasoline uses conventional summer regular. Food liquids
/// (oils, honey, syrup, milk) have no source read yet, so they count as water unless the
/// item gives its own figure.
pub const LIQUIDS: &[Liquid] = &[
    Liquid { key: "water", name: "Water (and water-like drinks)", g_per_ml: 1.0, source: 1 },
    Liquid { key: "gasoline", name: "Gasoline", g_per_ml: 118.1 / 158.987, source: 2 },
    Liquid { key: "diesel", name: "Diesel (No. 2)", g_per_ml: 134.2 / 158.987, source: 2 },
    Liquid { key: "kerosene", name: "Kerosene", g_per_ml: 134.6 / 158.987, source: 2 },
    Liquid { key: "propane", name: "Propane (liquid, in its tank)", g_per_ml: 80.6 / 158.987, source: 2 },
];

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Source {
    pub n: i64,
    pub title: &'static str,
    pub url: &'static str,
}

pub const SOURCES: &[Source] = &[
    Source { n: 1, title: "USGS Water Science School, \"Water Density\": \"1 g/ml\" (8.34 lb a US gallon)", url: "https://www.usgs.gov/special-topics/water-science-school/science/water-density" },
    Source { n: 2, title: "EPA, 40 CFR Part 98, Table MM-1, density in metric tons per barrel", url: "https://www.law.cornell.edu/cfr/text/40/appendix-Table_MM-1_to_subpart_MM_of_part_98" },
    Source { n: 3, title: "American Academy of Pediatrics, \"School Backpack Safety\": no more than 15% of a child's body weight", url: "https://www.healthychildren.org/English/safety-prevention/at-play/Pages/Backpack-Safety.aspx" },
    Source { n: 4, title: "Highlands Fire Department, \"What Should I Take With Me??\" (the 5 P's)", url: "https://highlandsfire.specialdistrict.org/files/75e0b405e/What-Should-I-Take-With-Me.pdf" },
];

pub fn density(liquid: Option<&str>, own: Option<f64>) -> f64 {
    own.filter(|d| *d > 0.0).unwrap_or_else(|| LIQUIDS.iter().find(|l| Some(l.key) == liquid).map(|l| l.g_per_ml).unwrap_or(1.0))
}

/// A food's net weight from its label: serving size in grams × servings per container
/// (user, 2026-11-20: weight should be worked out in the background where it can be).
pub fn label_weight_g(attributes: &str) -> Option<f64> {
    let a: serde_json::Value = serde_json::from_str(attributes).ok()?;
    let g = crate::readiness::num(&a, "serving_size_g")?;
    let n = crate::readiness::num(&a, "servings_per_container")?;
    (g > 0.0 && n > 0.0).then_some(g * n)
}

/// Weight of one container: its weight if given, else its volume times the liquid's density.
pub fn unit_weight_g(weight_g: Option<f64>, volume_ml: Option<f64>, liquid: Option<&str>, own_density: Option<f64>) -> Option<f64> {
    weight_g.or_else(|| volume_ml.map(|v| v * density(liquid, own_density)))
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WeightInput {
    pub weight_g: Option<f64>,
    pub volume_ml: Option<f64>,
    pub liquid: Option<String>,
    pub density_g_ml: Option<f64>,
}

pub fn set_weight(conn: &Connection, product_id: &str, w: &WeightInput) -> Result<(), InvError> {
    if w.weight_g.is_some_and(|x| x < 0.0) || w.volume_ml.is_some_and(|x| x < 0.0) {
        return Err(bad("Weight and volume can't be negative."));
    }
    if w.density_g_ml.is_some_and(|x| x <= 0.0) {
        return Err(bad("A liquid's own weight must be more than zero."));
    }
    let liquid = clean(&w.liquid);
    if let Some(l) = &liquid {
        if !LIQUIDS.iter().any(|x| x.key == l) {
            return Err(bad("Unknown liquid."));
        }
    }
    let n = conn.execute(
        "UPDATE product SET weight_g = ?2, volume_ml = ?3, liquid = ?4, density_g_ml = ?5, modified_at = ?6 WHERE id = ?1 AND deleted = 0",
        params![product_id, w.weight_g, w.volume_ml, liquid, w.density_g_ml, now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That item is no longer saved."));
    }
    db::log_change(conn, "product", Some(product_id), "updated", "Weight per container")?;
    Ok(())
}

// --------------------------------------------------------------- grab marks

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GrabInput {
    pub grab: bool,
    /// "first" (the 5 P's), "then" (secondary items) or "if_time"; None = still to organize.
    pub tier: Option<String>,
    pub grabber_id: Option<String>,
}

fn check_tier(t: &Option<String>) -> Result<(), InvError> {
    match t.as_deref() {
        None | Some("first") | Some("then") | Some("if_time") => Ok(()),
        _ => Err(bad("Tier is Grab first, Then, or If time allows.")),
    }
}

/// "Grab when leaving": the item stays where it is and goes on the grab list.
pub fn set_grab(conn: &Connection, product_id: &str, g: &GrabInput) -> Result<(), InvError> {
    check_tier(&g.tier)?;
    let (tier, grabber) = if g.grab { (g.tier.clone(), g.grabber_id.clone()) } else { (None, None) };
    let n = conn.execute(
        "UPDATE product SET grab = ?2, grab_tier = ?3, grabber_id = ?4, modified_at = ?5 WHERE id = ?1 AND deleted = 0",
        params![product_id, g.grab, tier, grabber, now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That item is no longer saved."));
    }
    db::log_change(conn, "product", Some(product_id), "updated", if g.grab { "Marked: grab when leaving" } else { "No longer grabbed when leaving" })?;
    Ok(())
}

// --------------------------------------------------------------------- kits

/// Kit kinds, each with its purpose (round 1: "content follows from definition and purpose")
/// and a starting length in days.
pub const KINDS: &[(&str, &str, &str, Option<i64>)] = &[
    ("go_bag", "Personal go-bag", "Keep one person going while leaving on foot or by public transit.", Some(3)),
    ("household", "Household evacuation kit", "Supplies for traveling longer distances by car.", Some(7)),
    ("vehicle", "Vehicle kit", "Survive being stranded in the car.", Some(1)),
    ("get_home", "Work or get-home kit", "Shelter at work for 24 hours, then walk home.", Some(1)),
    ("child", "Infant and child kit", "What small children need that adults' bags don't hold.", Some(3)),
    ("medical", "Medical kit", "Continuity of medicine and first aid.", Some(7)),
    ("documents", "Documents and cash pouch", "Prove identity and ownership; pay when systems are up.", None),
    ("hygiene", "Hygiene and sanitation kit", "Prevent illness away from home.", Some(7)),
    ("shelter_in_place", "Shelter-in-place kit", "Seal a room when told not to leave.", None),
    ("pet", "Pet kit", "Food and water for pets; most public shelters take only service animals.", Some(3)),
    ("start_over", "Start-over kit", "Rebuild after losing the home.", Some(30)),
];

pub fn kind_label(k: &str) -> &'static str {
    KINDS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or("Kit")
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct KitInput {
    pub kind: String,
    /// Shown as the kit's location name, e.g. "Go-bag: Jacob".
    pub name: String,
    pub purpose: Option<String>,
    pub days: Option<i64>,
    pub owner_id: Option<String>,
    pub carrier_id: Option<String>,
    /// Where the kit itself is kept (its location's parent), e.g. the hall closet.
    pub kept_in: Option<String>,
    pub tier: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KitItem {
    pub product_id: String,
    pub name: String,
    pub quantity: f64,
    pub unit: String,
    pub unit_weight_g: Option<f64>,
    pub weight_g: Option<f64>,
    /// What it's for in a kit: water, food, light ... (check::function_of).
    pub function: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Kit {
    pub id: String,
    pub location_id: String,
    pub kind: String,
    pub kind_label: String,
    pub name: String,
    pub purpose: Option<String>,
    pub days: Option<i64>,
    pub owner_id: Option<String>,
    pub owner: Option<String>,
    pub carrier_id: Option<String>,
    pub carrier: Option<String>,
    pub kept_in: Option<String>,
    pub kept_in_path: Option<String>,
    pub tier: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<KitItem>,
    /// Sum of the items that have a weight.
    pub computed_g: f64,
    /// Items with no weight entered.
    pub unweighed_items: usize,
    pub weighed_g: Option<f64>,
    pub weighed_on: Option<String>,
    /// The weighed bag if weighed, else the computed sum.
    pub weight_g: f64,
    /// What the kit's purpose needs, and what serves each need.
    pub check: Vec<check::FunctionCheck>,
}

fn kit_items(conn: &Connection, location_id: &str) -> Result<Vec<KitItem>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, SUM(l.on_hand), p.unit, p.weight_g, p.volume_ml, p.liquid, p.density_g_ml, p.attributes,
                c.code, s.name
         FROM lot_on_hand l JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
         LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE l.location_id = ?1 AND l.on_hand > 1e-9 AND p.deleted = 0 GROUP BY p.id ORDER BY 2",
    )?;
    let rows = stmt.query_map([location_id], |r| {
        let (w, v, liq, d): (Option<f64>, Option<f64>, Option<String>, Option<f64>) = (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?);
        let qty: f64 = r.get(2)?;
        let unit_w = unit_weight_g(w, v, liq.as_deref(), d).or_else(|| label_weight_g(&r.get::<_, String>(8).unwrap_or_default()));
        let name: String = r.get(1)?;
        let function = check::function_of(r.get(9)?, r.get::<_, Option<String>>(10)?.as_deref(), &name).to_string();
        Ok(KitItem { product_id: r.get(0)?, name, quantity: qty, unit: r.get(3)?, unit_weight_g: unit_w, weight_g: unit_w.map(|u| u * qty), function })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn kits(conn: &Connection) -> Result<Vec<Kit>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT k.id, k.location_id, k.kind, l.name, k.purpose, k.days, k.owner_id, o.name, k.carrier_id, c.name, l.parent_id,
                k.weighed_g, k.weighed_on, k.tier, k.notes
         FROM kit k JOIN location l ON l.id = k.location_id LEFT JOIN person o ON o.id = k.owner_id LEFT JOIN person c ON c.id = k.carrier_id
         WHERE k.deleted = 0 ORDER BY k.kind, l.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, Option<f64>>(11)?,
                r.get::<_, Option<String>>(12)?,
                r.get::<_, Option<String>>(13)?,
                r.get::<_, Option<String>>(14)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for (id, location_id, kind, name, purpose, days, owner_id, owner, carrier_id, carrier, parent, weighed_g, weighed_on, tier, notes) in rows {
        let items = kit_items(conn, &location_id)?;
        let computed_g: f64 = items.iter().filter_map(|i| i.weight_g).sum();
        let unweighed_items = items.iter().filter(|i| i.weight_g.is_none()).count();
        let kept_in_path = match &parent {
            Some(p) => Some(crate::inventory::path_of(conn, p)?.join(" › ")),
            None => None,
        };
        let funcs: Vec<(String, String)> = items.iter().map(|i| (i.name.clone(), i.function.clone())).collect();
        out.push(Kit {
            check: check::check(&kind, &funcs),
            kind_label: kind_label(&kind).into(),
            weight_g: weighed_g.unwrap_or(computed_g),
            id,
            location_id,
            kind,
            name,
            purpose,
            days,
            owner_id,
            owner,
            carrier_id,
            carrier,
            kept_in: parent,
            kept_in_path,
            tier,
            notes,
            items,
            computed_g,
            unweighed_items,
            weighed_g,
            weighed_on,
        });
    }
    Ok(out)
}

fn person_exists(conn: &Connection, id: &Option<String>) -> Result<(), InvError> {
    if let Some(p) = id {
        let n: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [p], |r| r.get(0))?;
        if n == 0 {
            return Err(bad("That person is no longer saved."));
        }
    }
    Ok(())
}

/// Make or change a kit. A new kit makes its own storage location, inside `kept_in`.
pub fn save_kit(conn: &Connection, id: Option<&str>, k: &KitInput) -> Result<String, InvError> {
    let Some(&(kind, label, purpose, days)) = KINDS.iter().find(|x| x.0 == k.kind) else {
        return Err(bad("Choose what kind of kit it is."));
    };
    check_tier(&k.tier)?;
    person_exists(conn, &k.owner_id)?;
    person_exists(conn, &k.carrier_id)?;
    if k.days.is_some_and(|d| d < 1) {
        return Err(bad("A kit covers at least 1 day."));
    }
    let owner_name: Option<String> = match &k.owner_id {
        Some(o) => conn.query_row("SELECT name FROM person WHERE id = ?1", [o], |r| r.get(0)).optional()?,
        None => None,
    };
    let name = if k.name.trim().is_empty() { owner_name.map(|o| format!("{label}: {o}")).unwrap_or_else(|| label.to_string()) } else { k.name.trim().to_string() };
    let purpose = clean(&k.purpose).or_else(|| Some(purpose.to_string()));
    let days = k.days.or(days);
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    let id = match id {
        Some(id) => {
            let loc: String = tx
                .query_row("SELECT location_id FROM kit WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
                .optional()?
                .ok_or_else(|| bad("That kit is no longer saved."))?;
            tx.execute("UPDATE location SET name = ?2, parent_id = ?3, modified_at = ?4 WHERE id = ?1", params![loc, name, k.kept_in, now])?;
            tx.execute(
                "UPDATE kit SET kind = ?2, purpose = ?3, days = ?4, owner_id = ?5, carrier_id = ?6, tier = ?7, notes = ?8, modified_at = ?9 WHERE id = ?1",
                params![id, kind, purpose, days, k.owner_id, k.carrier_id, k.tier, clean(&k.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let loc = crate::inventory::create_location(&tx, k.kept_in.as_deref(), &name, "storage")?;
            // A kit is for bugging out (author, 2026-12-14).
            crate::inventory::set_location_use(&tx, &loc, false, true)?;
            let id = new_id();
            tx.execute(
                "INSERT INTO kit (id, location_id, kind, purpose, days, owner_id, carrier_id, tier, notes, created_at, modified_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                params![id, loc, kind, purpose, days, k.owner_id, k.carrier_id, k.tier, clean(&k.notes), now],
            )?;
            id
        }
    };
    db::log_change(&tx, "kit", Some(&id), "saved", &format!("Kit: {name}"))?;
    tx.commit()?;
    Ok(id)
}

/// Record the bag's weight from a scale. None clears it (back to the calculated sum).
pub fn weigh_kit(conn: &Connection, id: &str, grams: Option<f64>, today: &str) -> Result<(), InvError> {
    if grams.is_some_and(|g| g < 0.0) {
        return Err(bad("Weight can't be negative."));
    }
    parse_date(today)?;
    let n = conn.execute(
        "UPDATE kit SET weighed_g = ?2, weighed_on = ?3, modified_at = ?4 WHERE id = ?1 AND deleted = 0",
        params![id, grams, grams.map(|_| today.to_string()), now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That kit is no longer saved."));
    }
    db::log_change(conn, "kit", Some(id), "weighed", "Kit weighed")?;
    Ok(())
}

/// Remove a kit. Its contents must be moved out first, so nothing is lost from the counts.
pub fn delete_kit(conn: &Connection, id: &str) -> Result<(), InvError> {
    let loc: String = conn
        .query_row("SELECT location_id FROM kit WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("That kit is no longer saved."))?;
    if !kit_items(conn, &loc)?.is_empty() {
        return Err(bad("Move what's in the kit somewhere else first."));
    }
    let now = now_iso();
    conn.execute("UPDATE kit SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    conn.execute("UPDATE location SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![loc, now])?;
    db::log_change(conn, "kit", Some(id), "deleted", "Kit removed")?;
    Ok(())
}

// --------------------------------------------------------- carry capacity

/// Ability levels and their share of body weight (household judgments, round 4). Normal is
/// the AAP's 15% for children, used for adults until a source is found.
pub const ABILITY: &[(&str, &str, f64)] = &[("none", "Can't carry", 0.0), ("light", "Light", 7.5), ("normal", "Normal", 15.0), ("strong", "Strong", 30.0)];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Carrier {
    pub person_id: String,
    pub name: String,
    pub household: bool,
    pub age_years: Option<i32>,
    pub body_weight_g: Option<f64>,
    /// Household: an ability level, or an exact percent. Relations: their stated limit.
    pub ability: String,
    pub pct: Option<f64>,
    pub custom_pct: bool,
    pub limit_g: Option<f64>,
    /// The kits this person carries, and their weight.
    pub carries: Vec<String>,
    pub load_g: f64,
    pub over: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Capacity {
    pub carriers: Vec<Carrier>,
    pub total_limit_g: f64,
    pub total_load_g: f64,
    /// Kits with no carrier, and their weight: not counted against anyone.
    pub uncarried: Vec<String>,
    pub uncarried_g: f64,
    /// Household members with no body weight on their profile: no limit can be worked out.
    pub missing_weight: Vec<String>,
}

pub fn capacity(conn: &Connection, today: &str) -> Result<Capacity, InvError> {
    let kits = kits(conn)?;
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.circle_id = ?1, p.birth_date, p.weight_kg, p.carry_ability, p.carry_pct, p.carry_limit_g
         FROM person p WHERE p.deleted = 0 AND (p.circle_id = ?1 OR (p.consent = 1 AND p.carry_limit_g IS NOT NULL))
         ORDER BY p.circle_id = ?1 DESC, p.birth_date IS NULL, p.birth_date, p.name",
    )?;
    let today = parse_date(today)?;
    let rows = stmt
        .query_map([HOUSEHOLD_CIRCLE], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<f64>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<f64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut carriers = vec![];
    let mut missing_weight = vec![];
    for (id, name, household, birth, kg, ability, pct, stated) in rows {
        let age_years = birth.as_deref().and_then(|b| parse_date(b).ok()).map(|b| crate::profile::age_years(b, today));
        let body = kg.map(|k| k * 1000.0);
        let (ability, pct, custom_pct, limit) = if household {
            let level = ability.unwrap_or_else(|| "normal".into());
            let p = pct.unwrap_or_else(|| ABILITY.iter().find(|a| a.0 == level).map(|a| a.2).unwrap_or(15.0));
            if body.is_none() {
                missing_weight.push(name.clone());
            }
            (level, Some(p), pct.is_some(), body.map(|b| b * p / 100.0))
        } else {
            ("stated".to_string(), None, false, stated)
        };
        let mine: Vec<&Kit> = kits.iter().filter(|k| k.carrier_id.as_deref() == Some(&id)).collect();
        let load_g: f64 = mine.iter().map(|k| k.weight_g).sum();
        carriers.push(Carrier {
            over: limit.is_some_and(|l| load_g > l + 1e-6),
            carries: mine.iter().map(|k| k.name.clone()).collect(),
            person_id: id,
            name,
            household,
            age_years,
            body_weight_g: body,
            ability,
            pct,
            custom_pct,
            limit_g: limit,
            load_g,
        });
    }
    let uncarried: Vec<&Kit> = kits.iter().filter(|k| k.carrier_id.is_none() && k.kind != "vehicle" && k.kind != "shelter_in_place").collect();
    Ok(Capacity {
        total_limit_g: carriers.iter().filter_map(|c| c.limit_g).sum(),
        total_load_g: carriers.iter().map(|c| c.load_g).sum(),
        uncarried_g: uncarried.iter().map(|k| k.weight_g).sum(),
        uncarried: uncarried.iter().map(|k| k.name.clone()).collect(),
        carriers,
        missing_weight,
    })
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CarryInput {
    pub ability: Option<String>,
    /// An exact percent of body weight; None returns to the ability level.
    pub pct: Option<f64>,
    /// For cooperating relations: the limit they state, in grams. None takes them off the list.
    pub limit_g: Option<f64>,
}

pub fn set_carry(conn: &Connection, person_id: &str, c: &CarryInput) -> Result<(), InvError> {
    let row: Option<(String, bool, String)> = conn
        .query_row("SELECT name, consent = 1, circle_id FROM person WHERE id = ?1 AND deleted = 0", [person_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    let (name, consent, circle) = row.ok_or_else(|| bad("That person is no longer saved."))?;
    if circle == HOUSEHOLD_CIRCLE {
        if let Some(a) = &c.ability {
            if !ABILITY.iter().any(|x| x.0 == a) {
                return Err(bad("Ability is Can't carry, Light, Normal or Strong."));
            }
        }
        if c.pct.is_some_and(|p| !(0.0..=100.0).contains(&p)) {
            return Err(bad("A percent of body weight is between 0 and 100."));
        }
        conn.execute(
            "UPDATE person SET carry_ability = ?2, carry_pct = ?3, modified_at = ?4 WHERE id = ?1",
            params![person_id, c.ability, c.pct, now_iso()],
        )?;
    } else {
        if c.limit_g.is_some() && !consent {
            return Err(bad("Only relations who have agreed to cooperate (consent on their contact) can be counted."));
        }
        if c.limit_g.is_some_and(|g| g < 0.0) {
            return Err(bad("A carry limit can't be negative."));
        }
        conn.execute("UPDATE person SET carry_limit_g = ?2, modified_at = ?3 WHERE id = ?1", params![person_id, c.limit_g, now_iso()])?;
    }
    db::log_change(conn, "person", Some(person_id), "updated", &format!("Carry capacity: {name}"))?;
    Ok(())
}

// ------------------------------------------------------- the list to organize

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Marked {
    pub product_id: String,
    pub name: String,
    /// "grab" (grabbed when leaving) or "packed" (in a kit).
    pub how: String,
    /// For packed items, the kit; for grab items, where they are kept.
    #[serde(rename = "where")]
    pub where_: String,
    pub quantity: f64,
    pub unit: String,
    pub unit_weight_g: Option<f64>,
    pub weight_g: Option<f64>,
    pub tier: Option<String>,
    pub grabber_id: Option<String>,
    pub grabber: Option<String>,
}

/// Everything marked for bug-out: grab items and what is packed in kits (user, round 4).
pub fn marked(conn: &Connection) -> Result<Vec<Marked>, InvError> {
    let mut out = vec![];
    for k in kits(conn)? {
        for i in k.items {
            out.push(Marked {
                product_id: i.product_id,
                name: i.name,
                how: "packed".into(),
                where_: k.name.clone(),
                quantity: i.quantity,
                unit: i.unit,
                unit_weight_g: i.unit_weight_g,
                weight_g: i.weight_g,
                tier: k.tier.clone(),
                grabber_id: k.carrier_id.clone(),
                grabber: k.carrier.clone(),
            });
        }
    }
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, p.unit, p.weight_g, p.volume_ml, p.liquid, p.density_g_ml, p.grab_tier, p.grabber_id, g.name,
                (SELECT COALESCE(sum(h.on_hand), 0) FROM lot_on_hand h WHERE h.product_id = p.id),
                (SELECT group_concat(DISTINCT lo.name) FROM lot_on_hand h JOIN location lo ON lo.id = h.location_id WHERE h.product_id = p.id AND h.on_hand > 1e-9),
                p.attributes
         FROM product p LEFT JOIN person g ON g.id = p.grabber_id WHERE p.deleted = 0 AND p.grab = 1 ORDER BY 2",
    )?;
    let rows = stmt.query_map([], |r| {
        let (w, v, liq, d): (Option<f64>, Option<f64>, Option<String>, Option<f64>) = (r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
        let qty: f64 = r.get(10)?;
        let unit_w = unit_weight_g(w, v, liq.as_deref(), d).or_else(|| label_weight_g(&r.get::<_, String>(12).unwrap_or_default()));
        Ok(Marked {
            product_id: r.get(0)?,
            name: r.get(1)?,
            how: "grab".into(),
            where_: r.get::<_, Option<String>>(11)?.unwrap_or_else(|| "Place not set".into()),
            quantity: qty,
            unit: r.get(2)?,
            unit_weight_g: unit_w,
            weight_g: unit_w.map(|u| u * qty),
            tier: r.get(7)?,
            grabber_id: r.get(8)?,
            grabber: r.get(9)?,
        })
    })?;
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// One product's bug-out facts, for its page in Inventory.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProductBugout {
    pub weight: WeightInput,
    pub unit_weight_g: Option<f64>,
    /// The weight comes from the food label (serving size × servings), not typed in.
    pub from_label: bool,
    pub grab: GrabInput,
    /// Kits holding some of it: (kit name, quantity).
    pub packed: Vec<(String, f64)>,
}

pub fn product_bugout(conn: &Connection, product_id: &str) -> Result<ProductBugout, InvError> {
    let (weight, grab, attributes): (WeightInput, GrabInput, String) = conn
        .query_row(
            "SELECT weight_g, volume_ml, liquid, density_g_ml, grab, grab_tier, grabber_id, attributes FROM product WHERE id = ?1 AND deleted = 0",
            [product_id],
            |r| {
                Ok((
                    WeightInput { weight_g: r.get(0)?, volume_ml: r.get(1)?, liquid: r.get(2)?, density_g_ml: r.get(3)? },
                    GrabInput { grab: r.get(4)?, tier: r.get(5)?, grabber_id: r.get(6)? },
                    r.get(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| bad("That item is no longer saved."))?;
    let packed = conn
        .prepare(
            "SELECT lo.name, SUM(h.on_hand) FROM lot_on_hand h JOIN kit k ON k.location_id = h.location_id AND k.deleted = 0
             JOIN location lo ON lo.id = k.location_id WHERE h.product_id = ?1 AND h.on_hand > 1e-9 GROUP BY lo.id ORDER BY lo.name",
        )?
        .query_map([product_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let typed = unit_weight_g(weight.weight_g, weight.volume_ml, weight.liquid.as_deref(), weight.density_g_ml);
    let label = label_weight_g(&attributes);
    Ok(ProductBugout { from_label: typed.is_none() && label.is_some(), unit_weight_g: typed.or(label), weight, grab, packed })
}
