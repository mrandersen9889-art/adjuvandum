//! Read-side queries for the Inventory screens: lists, detail, search,
//! locations and categories. Writes live in the parent module.

use super::{dispersal, flow, path_of, Dispersal, Flow, InvError, ProductInput};
use crate::db;
use crate::links::{self, LinkView};
use crate::templates::{self, FieldDef};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subcategory {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub code: i64,
    pub name: String,
    pub subcategories: Vec<Subcategory>,
}

pub fn categories(conn: &Connection) -> Result<Vec<Category>, InvError> {
    let mut cats: Vec<Category> = conn
        .prepare("SELECT id, code, name FROM category WHERE deleted = 0 ORDER BY code")?
        .query_map([], |r| Ok(Category { id: r.get(0)?, code: r.get(1)?, name: r.get(2)?, subcategories: vec![] }))?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn.prepare(
        "SELECT id, name FROM subcategory WHERE category_id = ?1 AND deleted = 0
         ORDER BY source = 'template' DESC, sort, name",
    )?;
    for c in &mut cats {
        c.subcategories = stmt.query_map([&c.id], |r| Ok(Subcategory { id: r.get(0)?, name: r.get(1)? }))?.collect::<Result<_, _>>()?;
    }
    Ok(cats)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: String,
    /// "Home › Basement › Shelf B"
    pub path: String,
    pub depth: usize,
    /// What it is for (author, 2026-12-14): hunkering down, bugging out, or both.
    pub for_hunker: bool,
    pub for_bugout: bool,
}

/// Every location, in tree order (each place followed by what is inside it).
pub fn locations(conn: &Connection) -> Result<Vec<LocationRow>, InvError> {
    type Loc = (String, Option<String>, String, String, bool, bool);
    let all: Vec<Loc> = conn
        .prepare("SELECT id, parent_id, name, kind, for_hunker, for_bugout FROM location WHERE deleted = 0 ORDER BY sort, name COLLATE NOCASE")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    fn walk(all: &[Loc], parent: Option<&str>, trail: &[String], out: &mut Vec<LocationRow>) {
        for (id, p, name, kind, h, b) in all.iter().filter(|l| l.1.as_deref() == parent) {
            let mut t = trail.to_vec();
            t.push(name.clone());
            out.push(LocationRow { id: id.clone(), parent_id: p.clone(), name: name.clone(), kind: kind.clone(), path: t.join(" › "), depth: t.len() - 1, for_hunker: *h, for_bugout: *b });
            if t.len() < 32 {
                walk(all, Some(id), &t, out);
            }
        }
    }
    walk(&all, None, &[], &mut out);
    Ok(out)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductRow {
    pub id: String,
    pub name: String,
    pub brand: Option<String>,
    pub category: String,
    pub subcategory: Option<String>,
    pub unit: String,
    pub on_hand: f64,
    pub incomplete: bool,
    pub critical: bool,
    pub below_reorder_point: bool,
    pub days_of_coverage: Option<f64>,
    pub needs_spare: bool,
    pub single_place: bool,
    pub next_expiry: Option<String>,
    /// The spec's category number (1-9), for grouping.
    pub category_code: i64,
    /// A dated lot on hand, or food, water or medicine (the author, 2026-11-25).
    pub perishable: bool,
    /// Food, water or medicine with no date entered yet: "add a date".
    pub needs_date: bool,
    /// The household's tick for a non-perishable: "used_up" or "kept" (None: not set yet).
    pub keep_kind: Option<String>,
}

/// Food and water (1) and medicine (2) spoil whether or not a date has been entered.
pub const PERISHABLE_CATEGORIES: &[i64] = &[1, 2];

pub fn products(conn: &Connection, category_id: Option<&str>, query: Option<&str>, today: &str) -> Result<Vec<ProductRow>, InvError> {
    let like = query.map(|q| format!("%{}%", q.trim())).filter(|q| q.len() > 2);
    #[allow(clippy::type_complexity)]
    let ids: Vec<(String, String, Option<String>, String, Option<String>, String, i64, i64, i64, Option<String>)> = conn
        .prepare(
            "SELECT p.id, p.name, p.brand, c.name, s.name, p.unit, p.incomplete, p.critical, c.code, p.keep_kind FROM product p
             JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
             WHERE p.deleted = 0 AND (?1 IS NULL OR p.category_id = ?1)
               AND (?2 IS NULL OR p.name LIKE ?2 OR p.brand LIKE ?2)
             ORDER BY c.code, p.name COLLATE NOCASE",
        )?
        .query_map(params![category_id, like], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(ids.len());
    for (id, name, brand, category, subcategory, unit, incomplete, critical, category_code, keep_kind) in ids {
        let f: Flow = flow(conn, &id, today)?;
        let d: Dispersal = dispersal(conn, &id)?;
        let next_expiry: Option<String> = conn.query_row(
            "SELECT MIN(expires_on) FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0 AND expires_on IS NOT NULL",
            [&id],
            |r| r.get(0),
        )?;
        out.push(ProductRow {
            id,
            name,
            brand,
            category,
            subcategory,
            unit,
            on_hand: f.on_hand,
            incomplete: incomplete == 1,
            critical: critical == 1,
            below_reorder_point: f.below_reorder_point,
            days_of_coverage: f.days_of_coverage,
            needs_spare: f.has_spare == Some(false),
            single_place: d.at_risk,
            perishable: next_expiry.is_some() || PERISHABLE_CATEGORIES.contains(&category_code),
            needs_date: next_expiry.is_none() && PERISHABLE_CATEGORIES.contains(&category_code) && f.on_hand > 1e-9,
            next_expiry,
            category_code,
            keep_kind,
        });
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LotRow {
    pub id: String,
    pub quantity: f64,
    pub on_hand: f64,
    pub location: Option<String>,
    /// The place's id (taking asks which place, 2026-12-10).
    pub location_id: Option<String>,
    pub acquired_on: String,
    /// When the lot was entered (UTC, with time).
    pub recorded_at: String,
    pub expires_on: Option<String>,
    pub date_type: String,
    pub cost_cents: Option<i64>,
    /// The cost's currency when not the household's.
    pub currency: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductDetail {
    pub id: String,
    pub catalog_item_id: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub category_id: String,
    pub category: String,
    pub subcategory_id: Option<String>,
    pub subcategory: Option<String>,
    pub unit: String,
    pub condition: Option<String>,
    pub notes: Option<String>,
    pub attributes: serde_json::Value,
    pub incomplete: bool,
    pub min_on_hand: Option<f64>,
    pub burn_rate_estimate: Option<f64>,
    pub lead_time_days: Option<f64>,
    pub renewable: String,
    pub critical: bool,
    pub redundancy_target: Option<i64>,
    pub safety_stock: Option<f64>,
    pub uses_count: Option<i64>,
    pub plan_tag: Option<String>,
    pub held_for: String,
    /// The household's tick for a non-perishable: "used_up" or "kept".
    pub keep_kind: Option<String>,
    pub fields: Vec<FieldDef>,
    pub lots: Vec<LotRow>,
    /// Set aside as needing repair: owned, not counted as ready.
    pub needs_repair: f64,
    pub repairs: Vec<super::repairs::Repair>,
    pub flow: Flow,
    pub dispersal: Dispersal,
    pub links: Vec<LinkView>,
}

pub fn product_detail(conn: &Connection, id: &str, today: &str) -> Result<ProductDetail, InvError> {
    let mut d = conn.query_row(
        "SELECT p.id, p.catalog_item_id, p.name, p.brand, p.category_id, c.name, p.subcategory_id, s.name, p.unit, p.condition,
                p.notes, p.attributes, p.incomplete, p.min_on_hand, p.burn_rate_estimate, p.lead_time_days, p.renewable,
                p.critical, p.redundancy_target, p.safety_stock, p.uses_count, p.plan_tag, p.held_for, p.keep_kind
         FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.id = ?1 AND p.deleted = 0",
        [id],
        |r| {
            Ok(ProductDetail {
                id: r.get(0)?,
                catalog_item_id: r.get(1)?,
                name: r.get(2)?,
                brand: r.get(3)?,
                category_id: r.get(4)?,
                category: r.get(5)?,
                subcategory_id: r.get(6)?,
                subcategory: r.get(7)?,
                unit: r.get(8)?,
                condition: r.get(9)?,
                notes: r.get(10)?,
                attributes: serde_json::from_str(&r.get::<_, String>(11)?).unwrap_or_default(),
                incomplete: r.get::<_, i64>(12)? == 1,
                min_on_hand: r.get(13)?,
                burn_rate_estimate: r.get(14)?,
                lead_time_days: r.get(15)?,
                renewable: r.get(16)?,
                critical: r.get::<_, i64>(17)? == 1,
                redundancy_target: r.get(18)?,
                safety_stock: r.get(19)?,
                uses_count: r.get(20)?,
                plan_tag: r.get(21)?,
                held_for: r.get(22)?,
                keep_kind: r.get(23)?,
                fields: vec![],
                lots: vec![],
                needs_repair: 0.0,
                repairs: vec![],
                flow: Flow {
                    on_hand: 0.0,
                    burn_rate_actual: None,
                    burn_rate_estimate: None,
                    burn_rate_scheduled: None,
                    burn_rate: None,
                    lead_time_days: None,
                    safety_stock: 0.0,
                    reorder_point: 0.0,
                    below_reorder_point: false,
                    days_of_coverage: None,
                    critical: false,
                    redundancy_target: None,
                    has_spare: None,
                    units_per_package: None,
                    unit_name: None,
                    on_hand_units: None,
                    burn_rate_containers: None,
                },
                dispersal: Dispersal { places: vec![], at_risk: false },
                links: vec![],
            })
        },
    )?;
    d.fields = templates::fields_for(conn, &d.category_id, d.subcategory_id.as_deref())?;
    let lots: Vec<(String, f64, f64, Option<String>, String, Option<String>, String, Option<i64>, String, Option<String>)> = conn
        .prepare(
            "SELECT id, quantity, on_hand, location_id, acquired_on, expires_on, date_type, cost_cents, created_at, currency FROM lot_on_hand
             WHERE product_id = ?1 ORDER BY on_hand = 0, expires_on IS NULL, expires_on, acquired_on",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))?
        .collect::<Result<_, _>>()?;
    for (lid, quantity, on_hand, loc, acquired_on, expires_on, date_type, cost_cents, recorded_at, currency) in lots {
        let location = match &loc {
            Some(l) => Some(path_of(conn, l)?.join(" › ")),
            None => None,
        };
        d.lots.push(LotRow { id: lid, quantity, on_hand, location, location_id: loc, acquired_on, recorded_at, expires_on, date_type, cost_cents, currency });
    }
    d.needs_repair = super::repairs::open_quantity(conn, id)?;
    d.repairs = super::repairs::list(conn, id)?;
    d.flow = flow(conn, id, today)?;
    d.dispersal = dispersal(conn, id)?;
    d.links = links::for_entity(conn, "product", id)?;
    Ok(d)
}

/// Replace a product's editable fields (used to finish a Quick save, or to edit).
pub fn update_product(conn: &Connection, id: &str, p: &ProductInput) -> Result<(), InvError> {
    if p.name.trim().is_empty() {
        return Err(InvError::Invalid("A product needs a name.".into()));
    }
    // Use a week is counted in containers until what's inside is set, then in inner units. When the
    // count inside changes and the rate was left as it was, convert it so it means the same amount
    // (walk-through, 2026-12-08: "0.5 bottles" became "0.5 tablets" once 60 tablets a bottle was set).
    let (old_rate, old_attrs): (Option<f64>, Option<String>) = conn
        .query_row("SELECT burn_rate_estimate, attributes FROM product WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or((None, None));
    let old_attrs: serde_json::Value = old_attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let old_per = super::inner_units(&old_attrs).0.unwrap_or(1.0);
    let new_per = p.attributes.as_ref().and_then(|a| super::inner_units(a).0).unwrap_or(1.0);
    let rate = match (p.burn_rate_estimate, old_rate) {
        (Some(r), Some(o)) if (r - o).abs() < 1e-9 && (new_per - old_per).abs() > 1e-9 => Some(r * new_per / old_per),
        (r, _) => r,
    };
    let n = conn.execute(
        "UPDATE product SET name=?2, brand=?3, category_id=?4, subcategory_id=?5, unit=?6, condition=?7, notes=?8, attributes=?9,
           incomplete=?10, min_on_hand=?11, burn_rate_estimate=?12, lead_time_days=?13, renewable=?14, critical=?15,
           redundancy_target=?16, safety_stock=?17, uses_count=?18, plan_tag=?19, held_for=?20, modified_at=?21
         WHERE id = ?1 AND deleted = 0",
        params![
            id, p.name.trim(), p.brand.as_deref().map(str::trim).filter(|b| !b.is_empty()), p.category_id, p.subcategory_id,
            p.unit.as_deref().unwrap_or("each"), p.condition, p.notes, p.attributes.clone().unwrap_or(serde_json::json!({})).to_string(),
            p.incomplete as i64, p.min_on_hand, rate, p.lead_time_days, p.renewable.as_deref().unwrap_or("unknown"),
            p.critical as i64, p.redundancy_target, p.safety_stock, p.uses_count, p.plan_tag, p.held_for.as_deref().unwrap_or("household"),
            db::now_iso()
        ],
    )?;
    if n == 0 {
        return Err(InvError::Invalid("That product no longer exists.".into()));
    }
    let label = match p.brand.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
        Some(b) => format!("{b} {}", p.name.trim()),
        None => p.name.trim().to_string(),
    };
    super::stoves::sync_product(conn, id, &label, p.attributes.as_ref())?;
    db::log_change(conn, "product", Some(id), "updated", &format!("Product updated: {}", p.name.trim()))?;
    Ok(())
}

/// Remove a product and its lots (marked deleted, never erased). Used by Undo
/// right after a save, and by an explicit delete.
pub fn delete_product(conn: &Connection, id: &str) -> Result<(), InvError> {
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let name: String = tx.query_row("SELECT name FROM product WHERE id = ?1", [id], |r| r.get(0))?;
    tx.execute("UPDATE stock_reduction SET deleted = 1, modified_at = ?2 WHERE lot_id IN (SELECT id FROM lot WHERE product_id = ?1)", params![id, now])?;
    tx.execute("UPDATE lot SET deleted = 1, modified_at = ?2 WHERE product_id = ?1", params![id, now])?;
    tx.execute("UPDATE link SET deleted = 1, modified_at = ?2 WHERE (from_type = 'product' AND from_id = ?1) OR (to_type = 'product' AND to_id = ?1)", params![id, now])?;
    tx.execute("UPDATE product SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    db::log_change(&tx, "product", Some(id), "deleted", &format!("Product removed: {name}"))?;
    tx.commit()?;
    Ok(())
}

// ------------------------------------------------------------------- search

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    /// "product", "catalog_item", "location" or "person"
    pub kind: String,
    pub id: String,
    pub name: String,
    pub detail: String,
}

/// Search for Create New Entry and for link targets: the household's own
/// products first, then the curated catalog (spec: "Search first").
pub fn search(conn: &Connection, query: &str, kinds: &[&str], limit: usize) -> Result<Vec<Hit>, InvError> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let like = format!("%{q}%");
    let starts = format!("{q}%");
    let mut hits = Vec::new();
    let lim = limit as i64;
    if kinds.contains(&"product") {
        let mut s = conn.prepare(
            "SELECT p.id, p.name, COALESCE(p.brand || ' · ', '') || c.name FROM product p JOIN category c ON c.id = p.category_id
             WHERE p.deleted = 0 AND (p.name LIKE ?1 OR p.brand LIKE ?1)
             ORDER BY (p.name LIKE ?2 OR p.brand LIKE ?2) DESC, p.name COLLATE NOCASE LIMIT ?3",
        )?;
        for h in s.query_map(params![like, starts, lim], |r| Ok(Hit { kind: "product".into(), id: r.get(0)?, name: r.get(1)?, detail: r.get(2)? }))? {
            hits.push(h?);
        }
    }
    if kinds.contains(&"catalog_item") {
        let mut s = conn.prepare(
            "SELECT ci.id, ci.name, 'Catalog · ' || c.name || COALESCE(' · ' || sc.name, ' · ' || ci.sheet) FROM catalog_item ci
             JOIN category c ON c.id = ci.category_id LEFT JOIN subcategory sc ON sc.id = ci.subcategory_id
             WHERE ci.deleted = 0 AND (ci.name LIKE ?1 OR ci.tags LIKE ?1)
             ORDER BY (ci.name LIKE ?2) DESC, ci.active DESC, ci.name COLLATE NOCASE LIMIT ?3",
        )?;
        for h in s.query_map(params![like, starts, lim], |r| Ok(Hit { kind: "catalog_item".into(), id: r.get(0)?, name: r.get(1)?, detail: r.get(2)? }))? {
            hits.push(h?);
        }
    }
    if kinds.contains(&"location") {
        for l in locations(conn)?.into_iter().filter(|l| l.path.to_lowercase().contains(&q.to_lowercase())).take(limit) {
            hits.push(Hit { kind: "location".into(), id: l.id, name: l.name, detail: l.path });
        }
    }
    if kinds.contains(&"guide") {
        let mut s = conn.prepare(
            "SELECT id, title, CASE kind WHEN 'quick_card' THEN 'Quick card' WHEN 'manual' THEN 'Manual' WHEN 'document' THEN 'Document'
               WHEN 'recipe' THEN 'Family recipe' WHEN 'note' THEN 'Note' ELSE 'Guide' END
             FROM guide WHERE deleted = 0 AND title LIKE ?1 ORDER BY (title LIKE ?2) DESC, title LIMIT ?3",
        )?;
        for h in s.query_map(params![like, starts, lim], |r| Ok(Hit { kind: "guide".into(), id: r.get(0)?, name: r.get(1)?, detail: r.get(2)? }))? {
            hits.push(h?);
        }
    }
    if kinds.contains(&"person") {
        let mut s = conn.prepare("SELECT id, name FROM person WHERE deleted = 0 AND name LIKE ?1 ORDER BY name LIMIT ?2")?;
        for h in s.query_map(params![like, lim], |r| Ok(Hit { kind: "person".into(), id: r.get(0)?, name: r.get(1)?, detail: "Household member".into() }))? {
            hits.push(h?);
        }
    }
    Ok(hits)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub category_id: String,
    pub subcategory_id: Option<String>,
    pub what: Option<String>,
    pub how_used: Option<String>,
    pub tags: Option<String>,
    pub source: Option<String>,
    /// Look-alike warning, cautions and other extra columns, as written.
    pub extra: serde_json::Value,
    pub links: Vec<LinkView>,
}

pub fn catalog_entry(conn: &Connection, id: &str) -> Result<CatalogEntry, InvError> {
    let mut e = conn.query_row(
        "SELECT id, name, category_id, subcategory_id, what, how_used, tags, source, extra FROM catalog_item WHERE id = ?1",
        [id],
        |r| {
            Ok(CatalogEntry {
                id: r.get(0)?,
                name: r.get(1)?,
                category_id: r.get(2)?,
                subcategory_id: r.get(3)?,
                what: r.get(4)?,
                how_used: r.get(5)?,
                tags: r.get(6)?,
                source: r.get(7)?,
                extra: serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default(),
                links: vec![],
            })
        },
    )?;
    e.links = links::for_entity(conn, "catalog_item", id)?;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::crypto::DbKey;

    #[test]
    fn perishable_is_food_water_medicine_or_dated_and_the_rest_carry_the_households_tick() {
        let dir = tempfile::tempdir().unwrap();
        let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let cat = |code: i64| -> String { c.query_row("SELECT id FROM category WHERE code = ?1", [code], |r| r.get(0)).unwrap() };
        let mk = |id: &str, name: &str, code: i64| {
            c.execute("INSERT INTO product (id, category_id, name, unit, created_at, modified_at) VALUES (?1, ?2, ?3, 'each', '2026-01-01', '2026-01-01')", params![id, cat(code), name]).unwrap();
            c.execute("INSERT INTO lot (id, product_id, quantity, acquired_on, created_at, modified_at) VALUES (?1, ?1, 1, '2026-01-01', '2026-01-01', '2026-01-01')", [id]).unwrap();
        };
        mk("rice", "Rice", 1);
        mk("axe", "Axe", 4);
        mk("bleach", "Bleach", 8);
        c.execute("UPDATE lot SET expires_on = '2027-06-01' WHERE id = 'bleach'", []).unwrap();
        set_keep_kind(&c, "axe", Some("kept")).unwrap();
        assert!(set_keep_kind(&c, "axe", Some("sometimes")).is_err());
        let rows = products(&c, None, None, "2026-11-25").unwrap();
        let get = |n: &str| rows.iter().find(|r| r.name == n).unwrap();
        assert!(get("Rice").perishable && get("Rice").needs_date, "food with no date: perishable, add a date");
        assert!(get("Bleach").perishable && !get("Bleach").needs_date, "dated: perishable");
        assert!(!get("Axe").perishable);
        assert_eq!(get("Axe").keep_kind.as_deref(), Some("kept"));
    }

    #[test]
    fn search_lists_household_products_before_the_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::catalog::sync(&c).unwrap();
        crate::templates::sync(&c).unwrap();
        let p = ProductInput { name: "Felling axe".into(), brand: Some("Gransfors".into()), category_id: "ca000000-0000-4000-8000-000000000004".into(), ..Default::default() };
        create_product(&c, &p).unwrap();
        let hits = search(&c, "axe", &["product", "catalog_item"], 5).unwrap();
        assert_eq!(hits[0].kind, "product");
        assert!(hits.iter().any(|h| h.kind == "catalog_item" && h.name == "Felling axe"));

        let home = create_location(&c, None, "Home", "place").unwrap();
        create_location(&c, Some(&home), "Basement", "room").unwrap();
        let locs = locations(&c).unwrap();
        assert_eq!(locs.iter().map(|l| l.path.as_str()).collect::<Vec<_>>(), ["Home", "Home › Basement"]);
        let cats = categories(&c).unwrap();
        assert_eq!(cats.len(), 9);
        assert_eq!(cats[0].subcategories[0].name, "Canned", "template subcategories come first");
        assert!(cats[3].subcategories.iter().all(|s| s.name != "Carpentry"), "trades are not subcategories");
    }
}

/// The household's tick on a non-perishable: used up, or kept and reused (None clears it).
pub fn set_keep_kind(conn: &Connection, id: &str, kind: Option<&str>) -> Result<(), InvError> {
    if let Some(k) = kind {
        if k != "used_up" && k != "kept" {
            return Err(InvError::Invalid("Choose used up, or kept and reused.".into()));
        }
    }
    let n = conn.execute("UPDATE product SET keep_kind = ?1, modified_at = ?2 WHERE id = ?3 AND deleted = 0", params![kind, crate::db::now_iso(), id])?;
    if n == 0 {
        return Err(InvError::Invalid("That item no longer exists.".into()));
    }
    Ok(())
}
