//! Batch C (2026-11-24): shopping trips, vendors and the spending plan.
//!
//! The tracked inventory is the STOCKPILE. Everyday supplies are not entered,
//! and they are used first in an emergency; the stockpile is what the
//! household draws on after they run out. So the shopping list is the
//! stockpile's list: gaps to the target rung, then restocks.
//!
//! The spending plan. The household says how much it will spend on a trip;
//! the amount is split across the need tiers (Maslow: 1 body, 2 safety, ...)
//! by percentages. No preparedness source sets percentages, so the default is
//! worked out from the household's own list: each tier's share is its part of
//! the estimated cost of the list. The ORDER comes from the sources (FEMA,
//! Ready.gov, and the survival "rule of threes"): water, then food, medicine
//! and first aid, then the rest. On the trip, money a tier does not need goes
//! to the next tier in that order. The household may set its own split.

#[cfg(test)]
mod tests;

use crate::db::{self, now_iso};
use crate::inventory::{self, parse_date, InvError, LotInput, Split};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: Option<&str>) -> Result<(), InvError> {
    match value {
        Some(v) => conn.execute(
            "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
            params![key, v, now_iso()],
        )?,
        None => conn.execute("DELETE FROM household_setting WHERE key = ?1", [key])?,
    };
    Ok(())
}

// ------------------------------------------------------------------ vendors

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VendorKind {
    pub kind: String,
    pub carries: String,
    pub examples: Vec<String>,
}

#[derive(Deserialize)]
struct VendorFile {
    kinds: Vec<VendorKind>,
}

/// Kinds of vendor with well-known chains for each (data/reference/vendors.json).
pub fn vendor_kinds() -> Vec<VendorKind> {
    let f: VendorFile = serde_json::from_str(include_str!("../../../data/reference/vendors.json")).expect("data/reference/vendors.json");
    f.kinds
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    pub id: String,
    pub name: String,
    pub vendor_kind: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    /// Products this store carries.
    pub products: usize,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct StoreInput {
    pub name: String,
    pub vendor_kind: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
}

pub fn stores(conn: &Connection) -> Result<Vec<Store>, InvError> {
    let v = conn
        .prepare(
            "SELECT s.id, s.name, s.vendor_kind, s.address, s.notes,
               (SELECT COUNT(*) FROM product_store ps JOIN product p ON p.id = ps.product_id WHERE ps.store_id = s.id AND p.deleted = 0)
             FROM store s WHERE s.deleted = 0 ORDER BY s.name COLLATE NOCASE",
        )?
        .query_map([], |r| {
            Ok(Store { id: r.get(0)?, name: r.get(1)?, vendor_kind: r.get(2)?, address: r.get(3)?, notes: r.get(4)?, products: r.get::<_, i64>(5)? as usize })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn save_store(conn: &Connection, id: Option<&str>, s: &StoreInput) -> Result<String, InvError> {
    let name = s.name.trim();
    if name.is_empty() {
        return Err(bad("A store needs a name."));
    }
    let dup: Option<String> = conn
        .query_row("SELECT id FROM store WHERE deleted = 0 AND name = ?1 COLLATE NOCASE AND id IS NOT ?2", params![name, id], |r| r.get(0))
        .optional()?;
    if dup.is_some() {
        return Err(bad(&format!("\"{name}\" is already a store.")));
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE store SET name = ?2, vendor_kind = ?3, address = ?4, notes = ?5, modified_at = ?6 WHERE id = ?1 AND deleted = 0",
                params![id, name, clean(&s.vendor_kind), clean(&s.address), clean(&s.notes), now],
            )?;
            if n == 0 {
                return Err(bad("That store no longer exists."));
            }
            id.to_string()
        }
        None => {
            let id = db::new_id();
            conn.execute(
                "INSERT INTO store (id, name, vendor_kind, address, notes, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![id, name, clean(&s.vendor_kind), clean(&s.address), clean(&s.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "store", Some(&id), "saved", &format!("Store: {name}"))?;
    Ok(id)
}

pub fn delete_store(conn: &Connection, id: &str) -> Result<(), InvError> {
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE store SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    tx.execute("DELETE FROM product_store WHERE store_id = ?1", [id])?;
    db::log_change(&tx, "store", Some(id), "deleted", "Store removed")?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProductVendor {
    pub vendor_kind: Option<String>,
    pub store_ids: Vec<String>,
}

pub fn product_vendor(conn: &Connection, product_id: &str) -> Result<ProductVendor, InvError> {
    let vendor_kind: Option<String> = conn.query_row("SELECT vendor_kind FROM product WHERE id = ?1", [product_id], |r| r.get(0)).optional()?.flatten();
    let store_ids = conn
        .prepare("SELECT ps.store_id FROM product_store ps JOIN store s ON s.id = ps.store_id WHERE ps.product_id = ?1 AND s.deleted = 0 ORDER BY s.name COLLATE NOCASE")?
        .query_map([product_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ProductVendor { vendor_kind, store_ids })
}

pub fn set_product_vendor(conn: &Connection, product_id: &str, vendor_kind: Option<&str>, store_ids: &[String]) -> Result<(), InvError> {
    if !crate::links::exists(conn, "product", product_id)? {
        return Err(bad("That product no longer exists."));
    }
    let tx = db::Atomic::begin(conn)?;
    let kind = vendor_kind.map(str::trim).filter(|s| !s.is_empty());
    tx.execute("UPDATE product SET vendor_kind = ?2, modified_at = ?3 WHERE id = ?1", params![product_id, kind, now_iso()])?;
    tx.execute("DELETE FROM product_store WHERE product_id = ?1", [product_id])?;
    for s in store_ids {
        let ok: bool = tx.query_row("SELECT COUNT(*) FROM store WHERE id = ?1 AND deleted = 0", [s], |r| r.get::<_, i64>(0))? > 0;
        if !ok {
            return Err(bad("A chosen store no longer exists."));
        }
        tx.execute("INSERT OR IGNORE INTO product_store (product_id, store_id) VALUES (?1, ?2)", params![product_id, s])?;
    }
    db::log_change(&tx, "product", Some(product_id), "updated", "Vendor and stores")?;
    tx.commit()?;
    Ok(())
}

// ------------------------------------------------------------ the pantry rule

/// About how many days the everyday pantry would last (the household's own
/// rough figure). Shown beside results as a buffer used FIRST; never counted
/// in a score.
pub fn pantry_days(conn: &Connection) -> Result<Option<f64>, InvError> {
    Ok(setting(conn, "pantry_days")?.and_then(|v| v.parse().ok()))
}

pub fn set_pantry_days(conn: &Connection, days: Option<f64>) -> Result<(), InvError> {
    if let Some(d) = days {
        if !(0.0..=3650.0).contains(&d) {
            return Err(bad("Pantry days should be between 0 and 3,650."));
        }
    }
    set_setting(conn, "pantry_days", days.map(|d| d.to_string()).as_deref())
}

// ---------------------------------------------------------------- the list

pub const TIER_NAMES: [&str; 5] = ["Physiological", "Safety", "Belonging", "Esteem", "Self-actualization"];

/// The need tier of a category, for products not taken from the catalog.
pub fn category_tier(code: i64) -> i64 {
    match code {
        1 | 2 | 3 | 7 => 1, // food and water, medicine, utilities (heat, light), baby
        5 | 6 | 8 => 2,     // security, communications, household
        4 => 3,             // knowledge and tools
        _ => 4,             // morale and enrichment
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShopLine {
    pub key: String,
    pub title: String,
    /// How much to get, when the app knows ("12 gal").
    pub amount: Option<f64>,
    pub unit: String,
    pub why: String,
    /// "gap" (to the target rung), "restock", or "added" (by hand, audit A1).
    pub kind: String,
    pub urgent: bool,
    pub tier: i64,
    pub product_id: Option<String>,
    pub category: Option<String>,
    pub vendor_kind: Option<String>,
    pub stores: Vec<String>,
    /// Last price paid per unit (from lots with a cost), in cents.
    pub unit_price_cents: Option<i64>,
    /// amount x unit price, when both are known.
    pub est_cents: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TierShare {
    pub tier: i64,
    pub pct: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShopList {
    pub today: String,
    pub lines: Vec<ShopLine>,
    /// The split in use: the household's own when set, else the default.
    pub split: Vec<TierShare>,
    pub default_split: Vec<TierShare>,
    pub split_is_custom: bool,
    /// How the default was worked out, in words.
    pub split_basis: String,
    pub pantry_days: Option<f64>,
}

struct ProductInfo {
    name: String,
    unit: String,
    tier: i64,
    category: Option<String>,
    vendor_kind: Option<String>,
    stores: Vec<String>,
    unit_price_cents: Option<i64>,
}

fn product_info(conn: &Connection, id: &str) -> Result<Option<ProductInfo>, InvError> {
    let row: Option<(String, Option<String>, String, Option<i64>, i64, String, Option<String>)> = conn
        .query_row(
            "SELECT p.name, p.brand, p.unit, ci.maslow_tier, c.code, c.name, p.vendor_kind FROM product p JOIN category c ON c.id = p.category_id
             LEFT JOIN catalog_item ci ON ci.id = p.catalog_item_id WHERE p.id = ?1 AND p.deleted = 0",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .optional()?;
    let Some((name, brand, unit, tier, code, cat, vendor_kind)) = row else { return Ok(None) };
    let stores = conn
        .prepare("SELECT s.name FROM product_store ps JOIN store s ON s.id = ps.store_id WHERE ps.product_id = ?1 AND s.deleted = 0 ORDER BY s.name COLLATE NOCASE")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    // The last lot with a cost gives the price per unit.
    let unit_price_cents: Option<i64> = conn
        .query_row(
            "SELECT CAST(ROUND(cost_cents / quantity) AS INTEGER) FROM lot WHERE product_id = ?1 AND deleted = 0 AND cost_cents IS NOT NULL AND quantity > 0
             ORDER BY acquired_on DESC, created_at DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let name = match brand.filter(|b| !b.trim().is_empty()) {
        Some(b) => format!("{b} {name}"),
        None => name,
    };
    Ok(Some(ProductInfo { name, unit, tier: tier.unwrap_or_else(|| category_tier(code)).clamp(1, 5), category: Some(cat), vendor_kind, stores, unit_price_cents }))
}

fn n2(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// The stockpile's shopping list: gaps to the target rung first (most basic
/// needs), then restocks, most urgent first, each with its tier.
pub fn list(conn: &Connection, today: &str) -> Result<ShopList, InvError> {
    let x = crate::readiness::compute(conn, today)?;
    let target = x.ladder.iter().find(|l| l.days == x.target_days).map(|l| l.name.clone()).unwrap_or_default();
    // Critical items in the targets carry their product through the lifelines.
    let mut by_name: BTreeMap<String, String> = BTreeMap::new();
    for l in &x.lifelines {
        for i in &l.items {
            by_name.entry(i.name.clone()).or_insert_with(|| i.product_id.clone());
        }
    }
    let mut lines: Vec<ShopLine> = vec![];
    for s in x.targets.iter().filter(|s| s.gap > 1e-9) {
        let pid = by_name.get(&s.name).cloned();
        let info = match &pid {
            Some(p) => product_info(conn, p)?,
            None => None,
        };
        let price = info.as_ref().and_then(|i| i.unit_price_cents);
        lines.push(ShopLine {
            key: format!("gap:{}", s.name),
            title: info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| s.name.clone()),
            amount: Some(s.gap),
            unit: s.unit.clone(),
            why: format!("Gap to the {target} target: {} {} still to get.", n2(s.gap), s.unit),
            kind: "gap".into(),
            urgent: false,
            tier: info.as_ref().map(|i| i.tier).unwrap_or(1),
            est_cents: price.map(|p| (p as f64 * s.gap).round() as i64),
            unit_price_cents: price,
            category: info.as_ref().and_then(|i| i.category.clone()).or_else(|| Some("Food and Water".into())),
            vendor_kind: info.as_ref().and_then(|i| i.vendor_kind.clone()),
            stores: info.map(|i| i.stores).unwrap_or_default(),
            product_id: pid,
        });
    }
    let d = crate::rhythm::digest(conn, today, None)?;
    let has_water_gap = lines.iter().any(|l| l.key == "gap:Water");
    for m in d.top.iter().chain(d.more.iter()).filter(|m| ["out", "reorder", "spare", "water", "expired"].contains(&m.kind.as_str())) {
        if m.kind == "water" && has_water_gap {
            continue;
        }
        if m.product_id.is_some() && lines.iter().any(|l| l.product_id == m.product_id) {
            continue;
        }
        let info = match &m.product_id {
            Some(p) => product_info(conn, p)?,
            None => None,
        };
        lines.push(ShopLine {
            key: format!("restock:{}", m.key),
            title: info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| m.title.clone()),
            amount: None,
            unit: info.as_ref().map(|i| i.unit.clone()).unwrap_or_default(),
            why: format!("{}: {}", m.title, m.detail),
            kind: "restock".into(),
            urgent: m.tier == "critical",
            tier: info.as_ref().map(|i| i.tier).unwrap_or(1),
            unit_price_cents: info.as_ref().and_then(|i| i.unit_price_cents),
            est_cents: info.as_ref().and_then(|i| i.unit_price_cents),
            category: info.as_ref().and_then(|i| i.category.clone()),
            vendor_kind: info.as_ref().and_then(|i| i.vendor_kind.clone()),
            stores: info.map(|i| i.stores).unwrap_or_default(),
            product_id: m.product_id.clone(),
        });
    }
    // Added by hand (audit A1): joins the trip unless the product is already on it.
    let added: Vec<(String, Option<String>, String, Option<f64>, String, Option<String>)> = conn
        .prepare("SELECT id, product_id, title, amount, unit, why FROM shop_added WHERE done = 0 AND deleted = 0 ORDER BY created_at")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    for (id, pid, title, amount, unit, why) in added {
        if pid.is_some() && lines.iter().any(|l| l.product_id == pid) {
            continue;
        }
        let info = match &pid {
            Some(p) => product_info(conn, p)?,
            None => None,
        };
        let price = info.as_ref().and_then(|i| i.unit_price_cents);
        lines.push(ShopLine {
            key: format!("added:{id}"),
            title: info.as_ref().map(|i| i.name.clone()).unwrap_or(title),
            amount,
            unit: if unit.is_empty() { info.as_ref().map(|i| i.unit.clone()).unwrap_or_default() } else { unit },
            why: why.map(|w| format!("Added by hand, from {w}.")).unwrap_or_else(|| "Added by hand.".into()),
            kind: "added".into(),
            urgent: false,
            tier: info.as_ref().map(|i| i.tier).unwrap_or(1),
            est_cents: price.map(|p| (p as f64 * amount.unwrap_or(1.0)).round() as i64),
            unit_price_cents: price,
            category: info.as_ref().and_then(|i| i.category.clone()),
            vendor_kind: info.as_ref().and_then(|i| i.vendor_kind.clone()),
            stores: info.map(|i| i.stores).unwrap_or_default(),
            product_id: pid,
        });
    }
    // Most basic need first; urgent restocks first inside a tier; gaps before restocks.
    lines.sort_by_key(|l| (l.tier, !l.urgent, l.kind != "gap"));
    let (default_split, split_basis) = default_split(&lines);
    let custom = custom_split(conn)?;
    Ok(ShopList {
        today: today.to_string(),
        split: custom.clone().unwrap_or_else(|| default_split.clone()),
        split_is_custom: custom.is_some(),
        default_split,
        split_basis,
        lines,
        pantry_days: pantry_days(conn)?,
    })
}

/// Each tier's share of the estimated cost of the list. Lines without a price
/// count at the average priced line; with no prices at all, by number of lines.
pub fn default_split(lines: &[ShopLine]) -> (Vec<TierShare>, String) {
    let priced: Vec<i64> = lines.iter().filter_map(|l| l.est_cents).collect();
    let avg = if priced.is_empty() { None } else { Some(priced.iter().sum::<i64>() as f64 / priced.len() as f64) };
    let mut weight = [0.0f64; 5];
    for l in lines {
        let w = match (l.est_cents, avg) {
            (Some(c), _) => c as f64,
            (None, Some(a)) => a,
            (None, None) => 1.0,
        };
        weight[(l.tier.clamp(1, 5) - 1) as usize] += w;
    }
    let total: f64 = weight.iter().sum();
    let basis = if lines.is_empty() {
        "Nothing on the list yet.".to_string()
    } else if avg.is_none() {
        "From your list: no prices recorded yet, so each tier's share is its share of the items. Prices on the trip sharpen it.".to_string()
    } else {
        "From your list: each tier's share of its estimated cost, from the last prices paid.".to_string()
    };
    if total <= 0.0 {
        return (vec![TierShare { tier: 1, pct: 100.0 }], basis);
    }
    // Whole percents that add to 100: round down, then give the remainder to the most basic tiers.
    let mut pct: Vec<f64> = weight.iter().map(|w| (w / total * 100.0).floor()).collect();
    let mut left = 100.0 - pct.iter().sum::<f64>();
    for (i, w) in weight.iter().enumerate() {
        if left <= 0.0 {
            break;
        }
        if *w > 0.0 {
            pct[i] += 1.0;
            left -= 1.0;
        }
    }
    let shares = pct.iter().enumerate().filter(|(i, p)| **p > 0.0 || weight[*i] > 0.0).map(|(i, p)| TierShare { tier: i as i64 + 1, pct: *p }).collect();
    (shares, basis)
}

fn custom_split(conn: &Connection) -> Result<Option<Vec<TierShare>>, InvError> {
    Ok(setting(conn, "shop_split")?.and_then(|v| serde_json::from_str(&v).ok()))
}

/// The household's own split; None goes back to the default.
pub fn save_split(conn: &Connection, split: Option<&[TierShare]>) -> Result<(), InvError> {
    if let Some(s) = split {
        check_split(s)?;
        set_setting(conn, "shop_split", Some(&serde_json::to_string(s).map_err(|e| bad(&e.to_string()))?))
    } else {
        set_setting(conn, "shop_split", None)
    }
}

fn check_split(s: &[TierShare]) -> Result<(), InvError> {
    if s.iter().any(|t| !(1..=5).contains(&t.tier) || !(0.0..=100.0).contains(&t.pct)) {
        return Err(bad("Each tier's share must be between 0 and 100 percent."));
    }
    let sum: f64 = s.iter().map(|t| t.pct).sum();
    if (sum - 100.0).abs() > 0.5 {
        return Err(bad(&format!("The shares add up to {sum:.0}%, not 100%.")));
    }
    Ok(())
}

// ---------------------------------------------------------------- the trip

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TripLine {
    pub product_id: String,
    pub quantity: f64,
    pub cost_cents: Option<i64>,
    pub expires_on: Option<String>,
    pub location_id: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TripInput {
    pub trip_date: String,
    pub store: Option<String>,
    pub budget_cents: Option<i64>,
    /// The trip's currency, when not the household's (shopping across a border).
    #[serde(default)]
    pub currency: Option<String>,
    pub split: Vec<TierShare>,
    pub notes: Option<String>,
    pub lines: Vec<TripLine>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TripDone {
    pub trip_id: String,
    pub lots: usize,
    /// Products put away without a date: marked to finish at home.
    pub to_finish: Vec<String>,
}

/// Finish a trip: every bought line becomes stock (a lot tied to the trip),
/// all in one step. Food, medicine and baby goods bought without a date are
/// marked incomplete (Quick save) so the date can be added at home.
pub fn finish_trip(conn: &Connection, t: &TripInput) -> Result<TripDone, InvError> {
    parse_date(&t.trip_date)?;
    if t.lines.is_empty() {
        return Err(bad("Nothing was checked off on this trip."));
    }
    if !t.split.is_empty() {
        check_split(&t.split)?;
    }
    if t.budget_cents.is_some_and(|b| b < 0) {
        return Err(bad("The amount to spend cannot be below zero."));
    }
    let currency = crate::money::check(t.currency.as_deref())?;
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    let trip_id = db::new_id();
    let spent: Option<i64> = if t.lines.iter().any(|l| l.cost_cents.is_some()) { Some(t.lines.iter().filter_map(|l| l.cost_cents).sum()) } else { None };
    tx.execute(
        "INSERT INTO shopping_trip (id, store, trip_date, receipt_total_cents, notes, budget_cents, split, created_at, modified_at, currency)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
        params![
            trip_id,
            clean(&t.store),
            t.trip_date,
            spent,
            clean(&t.notes),
            t.budget_cents,
            if t.split.is_empty() { None } else { serde_json::to_string(&t.split).ok() },
            now,
            currency
        ],
    )?;
    let mut to_finish = vec![];
    for l in &t.lines {
        if let Some(c) = l.cost_cents {
            if c < 0 {
                return Err(bad("A price cannot be below zero."));
            }
        }
        // Bought: a hand-added line for it is done.
        tx.execute("UPDATE shop_added SET done = 1, modified_at = ?2 WHERE product_id = ?1 AND done = 0", params![l.product_id, now])?;
        let lot = LotInput {
            quantity: l.quantity,
            acquired_on: t.trip_date.clone(),
            expires_on: l.expires_on.clone().filter(|e| !e.trim().is_empty()),
            cost_cents: l.cost_cents,
            currency: currency.clone(),
            trip_id: Some(trip_id.clone()),
            ..Default::default()
        };
        inventory::add_lots(&tx, &l.product_id, &lot, &[Split { location_id: l.location_id.clone(), quantity: l.quantity }])?;
        if lot.expires_on.is_none() {
            let (code, name): (i64, String) = tx.query_row(
                "SELECT c.code, p.name FROM product p JOIN category c ON c.id = p.category_id WHERE p.id = ?1",
                [&l.product_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if [1, 2, 7].contains(&code) {
                tx.execute("UPDATE product SET incomplete = 1, modified_at = ?2 WHERE id = ?1", params![l.product_id, now])?;
                to_finish.push(name);
            }
        }
    }
    db::log_change(&tx, "shopping_trip", Some(&trip_id), "created", &format!("Shopping trip: {} item(s) put away", t.lines.len()))?;
    tx.commit()?;
    Ok(TripDone { trip_id, lots: t.lines.len(), to_finish })
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TripSummary {
    pub id: String,
    pub trip_date: String,
    pub store: Option<String>,
    pub budget_cents: Option<i64>,
    pub spent_cents: i64,
    /// The trip's currency when not the household's.
    pub currency: Option<String>,
    pub items: usize,
    /// Spent per need tier (tier, cents), most basic first.
    pub by_tier: Vec<(i64, i64)>,
}

pub fn trips(conn: &Connection) -> Result<Vec<TripSummary>, InvError> {
    let heads: Vec<(String, String, Option<String>, Option<i64>, Option<String>)> = conn
        .prepare("SELECT id, trip_date, store, budget_cents, currency FROM shopping_trip WHERE deleted = 0 ORDER BY trip_date DESC, created_at DESC")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, date, store, budget, currency) in heads {
        let rows: Vec<(String, Option<i64>)> = conn
            .prepare("SELECT product_id, cost_cents FROM lot WHERE trip_id = ?1 AND deleted = 0")?
            .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut tiers: BTreeMap<i64, i64> = BTreeMap::new();
        let mut products = std::collections::BTreeSet::new();
        for (p, c) in &rows {
            products.insert(p.clone());
            let tier = product_info(conn, p)?.map(|i| i.tier).unwrap_or(1);
            *tiers.entry(tier).or_default() += c.unwrap_or(0);
        }
        out.push(TripSummary {
            id,
            trip_date: date,
            store,
            budget_cents: budget,
            spent_cents: tiers.values().sum(),
            currency,
            items: products.len(),
            by_tier: tiers.into_iter().collect(),
        });
    }
    Ok(out)
}

/// Add something to the shopping trip by hand (Readiness › Add to shopping trip, audit A1, 2026-12-11). A product
/// already on the trip is not added twice. Returns the line's id.
pub fn add_to_trip(conn: &Connection, product_id: Option<&str>, title: &str, amount: Option<f64>, unit: &str, why: Option<&str>) -> Result<String, InvError> {
    let title = title.trim();
    if title.is_empty() && product_id.is_none() {
        return Err(bad("Say what to get."));
    }
    if amount.is_some_and(|a| !(a > 0.0)) {
        return Err(bad("How much to get must be more than zero, or left blank."));
    }
    if let Some(p) = product_id {
        let open: Option<String> = conn
            .query_row("SELECT id FROM shop_added WHERE product_id = ?1 AND done = 0 AND deleted = 0", [p], |r| r.get(0))
            .optional()?;
        if let Some(id) = open {
            conn.execute("UPDATE shop_added SET amount = COALESCE(?2, amount), why = COALESCE(?3, why), modified_at = ?4 WHERE id = ?1", params![id, amount, why, now_iso()])?;
            return Ok(id);
        }
    }
    let id = db::new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO shop_added (id, product_id, title, amount, unit, why, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
        params![id, product_id, title, amount, unit.trim(), why, now],
    )?;
    db::log_change(conn, "shop_added", Some(&id), "created", &format!("Added to the shopping trip: {title}"))?;
    Ok(id)
}

/// Take a hand-added line off the trip.
pub fn remove_added(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE shop_added SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}
