//! Inventory: products, lots, locations, stock reductions, and the flow
//! numbers built on them.
//!
//! Systems thinking (spec: "Systems-thinking review"): a stock changes only
//! through flows, so alongside what is on hand we track the burn rate (actual
//! use per week), the lead time (the delay before more can arrive), and the
//! reorder point that follows from them:
//!
//! ```text
//! reorder point = burn rate × lead time + safety stock
//! ```
//!
//! Robustness (spec: "Principles review"): a critical item should have a
//! spare (redundancy target, N+1 by default) and should not all sit where one
//! fire, flood or theft could take it (the dispersal check).

pub mod repairs;
pub mod views;
pub mod water;
pub mod meals;
pub mod addons;
pub mod fuel;
pub mod stoves;
pub mod safety;

use crate::db::{self, DbError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum InvError {
    #[error("{0}")]
    Invalid(String),
    #[error("Only {have} on hand; can't take away {want}.")]
    NotEnough { have: f64, want: f64 },
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for InvError {
    fn from(e: rusqlite::Error) -> Self {
        InvError::Db(e.into())
    }
}

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

pub fn parse_date(s: &str) -> Result<time::Date, InvError> {
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    time::Date::parse(s.get(..10).unwrap_or(s), &fmt).map_err(|_| bad(&format!("\"{s}\" is not a date (YYYY-MM-DD).")))
}

// ---------------------------------------------------------------- locations

pub fn create_location(conn: &Connection, parent_id: Option<&str>, name: &str, kind: &str) -> Result<String, InvError> {
    if name.trim().is_empty() {
        return Err(bad("A location needs a name."));
    }
    if let Some(p) = parent_id {
        if !crate::links::exists(conn, "location", p)? {
            return Err(bad("The parent location no longer exists."));
        }
    }
    // What it is for (author, 2026-12-14): a place inside another starts as its parent is; a vehicle as bugging out;
    // any other place as hunkering down. Either can be changed on Locations, and both may be ticked.
    let (hunker, bugout): (bool, bool) = match parent_id {
        Some(p) => conn.query_row("SELECT for_hunker, for_bugout FROM location WHERE id = ?1", [p], |r| Ok((r.get(0)?, r.get(1)?)))?,
        None => (kind != "vehicle", kind == "vehicle"),
    };
    let id = db::new_id();
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO location (id, parent_id, name, kind, for_hunker, for_bugout, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, parent_id, name.trim(), kind, hunker, bugout, now],
    )?;
    db::log_change(conn, "location", Some(&id), "created", &format!("Location added: {}", path_of(conn, &id)?.join(" › ")))?;
    Ok(id)
}

/// What a place is for: hunkering down, bugging out, or both (author, 2026-12-14: "I will allow a location to have
/// more than one purpose"). At least one.
pub fn set_location_use(conn: &Connection, id: &str, hunker: bool, bugout: bool) -> Result<(), InvError> {
    if !hunker && !bugout {
        return Err(bad("Tick at least one: hunkering down, bugging out, or both."));
    }
    let n = conn.execute(
        "UPDATE location SET for_hunker = ?2, for_bugout = ?3, modified_at = ?4 WHERE id = ?1 AND deleted = 0",
        params![id, hunker, bugout, db::now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That location is no longer saved."));
    }
    let said = match (hunker, bugout) {
        (true, true) => "hunkering down and bugging out",
        (true, false) => "hunkering down",
        _ => "bugging out",
    };
    db::log_change(conn, "location", Some(id), "saved", &format!("{} is for {said}", path_of(conn, id)?.join(" › ")))?;
    Ok(())
}

/// Names from the top of the tree down: ["Home", "Basement", "Shelf B"].
pub fn path_of(conn: &Connection, id: &str) -> Result<Vec<String>, InvError> {
    let mut path = Vec::new();
    let mut cur = Some(id.to_string());
    while let Some(c) = cur {
        let (name, parent): (String, Option<String>) =
            conn.query_row("SELECT name, parent_id FROM location WHERE id = ?1", [&c], |r| Ok((r.get(0)?, r.get(1)?)))?;
        path.push(name);
        cur = parent;
        if path.len() > 64 {
            break; // guards against a loop in damaged data
        }
    }
    path.reverse();
    Ok(path)
}

// ----------------------------------------------------------------- products

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct ProductInput {
    pub catalog_item_id: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub category_id: String,
    pub subcategory_id: Option<String>,
    pub unit: Option<String>,
    pub condition: Option<String>,
    pub notes: Option<String>,
    pub attributes: Option<serde_json::Value>,
    pub min_on_hand: Option<f64>,
    pub burn_rate_estimate: Option<f64>,
    pub lead_time_days: Option<f64>,
    pub renewable: Option<String>,
    pub critical: bool,
    pub redundancy_target: Option<i64>,
    pub safety_stock: Option<f64>,
    pub uses_count: Option<i64>,
    pub plan_tag: Option<String>,
    pub held_for: Option<String>,
    /// Quick save: saved with only the essentials; finish later.
    pub incomplete: bool,
    /// What the person confirmed for a plant or fungus (knowledge::safety). Checked, never trusted blindly.
    pub safety: Option<crate::knowledge::safety::SafetyAck>,
}

pub fn create_product(conn: &Connection, p: &ProductInput) -> Result<String, InvError> {
    if p.name.trim().is_empty() {
        return Err(bad("A product needs a name."));
    }
    let cat_ok: i64 = conn.query_row("SELECT count(*) FROM category WHERE id = ?1", [&p.category_id], |r| r.get(0))?;
    if cat_ok == 0 {
        return Err(bad("Choose a category."));
    }
    crate::knowledge::safety::check_stock(conn, p.catalog_item_id.as_deref(), &p.name, p.safety.as_ref())?;
    for (v, what) in [(p.min_on_hand, "Minimum on hand"), (p.burn_rate_estimate, "Burn rate"), (p.lead_time_days, "Lead time"), (p.safety_stock, "Safety stock")] {
        if v.is_some_and(|x| !(x >= 0.0)) {
            return Err(bad(&format!("{what} can't be negative.")));
        }
    }
    let id = db::new_id();
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO product (id, catalog_item_id, name, brand, category_id, subcategory_id, unit, condition, notes, attributes,
           incomplete, min_on_hand, burn_rate_estimate, lead_time_days, renewable, critical, redundancy_target, safety_stock,
           uses_count, plan_tag, held_for, created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?22)",
        params![
            id, p.catalog_item_id, p.name.trim(), p.brand.as_deref().map(str::trim).filter(|b| !b.is_empty()),
            p.category_id, p.subcategory_id, p.unit.as_deref().unwrap_or("each"), p.condition, p.notes,
            p.attributes.clone().unwrap_or(serde_json::json!({})).to_string(), p.incomplete as i64,
            p.min_on_hand, p.burn_rate_estimate, p.lead_time_days, p.renewable.as_deref().unwrap_or("unknown"),
            p.critical as i64, p.redundancy_target, p.safety_stock, p.uses_count, p.plan_tag,
            p.held_for.as_deref().unwrap_or("household"), now,
        ],
    )?;
    let label = match &p.brand {
        Some(b) if !b.trim().is_empty() => format!("{} {}", b.trim(), p.name.trim()),
        _ => p.name.trim().to_string(),
    };
    let how = if p.incomplete { "Quick save" } else { "Product added" };
    stoves::sync_product(conn, &id, &label, p.attributes.as_ref())?;
    db::log_change(conn, "product", Some(&id), "created", &format!("{how}: {label}"))?;
    Ok(id)
}

// --------------------------------------------------------------------- lots

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LotInput {
    pub quantity: f64,
    pub acquired_on: String,
    pub expires_on: Option<String>,
    pub date_type: Option<String>,
    pub cost_cents: Option<i64>,
    /// Paid in another currency than the household's (ISO code); None for the household's.
    pub currency: Option<String>,
    pub variant_id: Option<String>,
    pub trip_id: Option<String>,
    pub held_for: Option<String>,
    pub notes: Option<String>,
    /// Add stock to a plant or fungus: the same safety gates as a new entry.
    pub safety: Option<crate::knowledge::safety::SafetyAck>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub location_id: Option<String>,
    pub quantity: f64,
}

/// Record one purchase, split across locations in the same step
/// ("8 to Pantry, 4 to Basement Shelf B"). The splits must add up to the
/// quantity. Cost, if given, is shared out in proportion.
pub fn add_lots(conn: &Connection, product_id: &str, lot: &LotInput, splits: &[Split]) -> Result<Vec<String>, InvError> {
    let (catalog, name): (Option<String>, String) = conn
        .query_row("SELECT catalog_item_id, name FROM product WHERE id = ?1", [product_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or_default();
    crate::knowledge::safety::check_stock(conn, catalog.as_deref(), &name, lot.safety.as_ref())?;
    add_lots_checked(conn, product_id, lot, splits)
}

/// add_lots after the safety gates have been passed (create_entry checks them on the product).
fn add_lots_checked(conn: &Connection, product_id: &str, lot: &LotInput, splits: &[Split]) -> Result<Vec<String>, InvError> {
    if !(lot.quantity > 0.0) {
        return Err(bad("Quantity must be more than zero."));
    }
    if !crate::links::exists(conn, "product", product_id)? {
        return Err(bad("That product no longer exists."));
    }
    parse_date(&lot.acquired_on)?;
    if let Some(e) = &lot.expires_on {
        parse_date(e)?;
    }
    let default_split = [Split { location_id: None, quantity: lot.quantity }];
    let splits = if splits.is_empty() { &default_split[..] } else { splits };
    let total: f64 = splits.iter().map(|s| s.quantity).sum();
    if splits.iter().any(|s| !(s.quantity > 0.0)) {
        return Err(bad("Each location needs a quantity more than zero."));
    }
    if (total - lot.quantity).abs() > 1e-9 {
        return Err(bad(&format!("The locations add up to {total}, not {}.", lot.quantity)));
    }
    let date_type = lot.date_type.as_deref().unwrap_or(if lot.expires_on.is_some() { "best_by" } else { "none" });
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let mut ids = Vec::new();
    let mut cost_left = lot.cost_cents;
    let currency = if lot.cost_cents.is_some() { crate::money::check(lot.currency.as_deref())? } else { None };
    for (i, s) in splits.iter().enumerate() {
        if let Some(l) = &s.location_id {
            if !crate::links::exists(&tx, "location", l)? {
                return Err(bad("A chosen location no longer exists."));
            }
        }
        // Share the cost by quantity; the last split takes the remainder so cents add up.
        let cost = match (lot.cost_cents, cost_left) {
            (Some(c), Some(left)) if i + 1 < splits.len() => {
                let part = (c as f64 * s.quantity / lot.quantity).round() as i64;
                cost_left = Some(left - part);
                Some(part)
            }
            (Some(_), left) => left,
            _ => None,
        };
        let id = db::new_id();
        tx.execute(
            "INSERT INTO lot (id, product_id, variant_id, location_id, trip_id, quantity, acquired_on, expires_on, date_type,
               cost_cents, held_for, notes, created_at, modified_at, currency)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?13,?14)",
            params![
                id, product_id, lot.variant_id, s.location_id, lot.trip_id, s.quantity, lot.acquired_on, lot.expires_on,
                date_type, cost, lot.held_for, lot.notes, now, currency
            ],
        )?;
        ids.push(id);
    }
    let name: String = tx.query_row("SELECT name FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
    db::log_change(&tx, "lot", Some(product_id), "created", &format!("Received {} of {name} in {} location(s)", lot.quantity, splits.len()))?;
    tx.commit()?;
    Ok(ids)
}

/// Create New Entry and Quick save: the product and its first lots, together.
/// If the lots are refused (say, splits that don't add up), the product is not
/// kept either.
pub fn create_entry(conn: &Connection, product: &ProductInput, lot: Option<&LotInput>, splits: &[Split]) -> Result<String, InvError> {
    let tx = db::Atomic::begin(conn)?;
    let id = create_product(&tx, product)?;
    if let Some(l) = lot {
        add_lots_checked(&tx, &id, l, splits)?;
    }
    tx.commit()?;
    Ok(id)
}

/// Move a lot to another location. With `quantity` less than what is on hand,
/// only that many move: they become a new lot at the new location, with the
/// same dates and their share of the cost, and the original lot keeps the rest.
/// Returns the id of the lot now at the new location.
pub fn move_lot(conn: &Connection, lot_id: &str, to_location: Option<&str>, quantity: Option<f64>) -> Result<String, InvError> {
    if let Some(l) = to_location {
        if !crate::links::exists(conn, "location", l)? {
            return Err(bad("That location no longer exists."));
        }
    }
    let (product_id, received, on_hand, from, cost): (String, f64, f64, Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT product_id, quantity, on_hand, location_id, cost_cents FROM lot_on_hand WHERE id = ?1",
            [lot_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| bad("That lot no longer exists."))?;
    let q = quantity.unwrap_or(on_hand);
    if !(q > 0.0) || q > on_hand + 1e-9 {
        return Err(bad(&format!("Move between 0 and {on_hand}.")));
    }
    let place = |l: &Option<String>| -> Result<String, InvError> {
        Ok(match l {
            Some(id) => path_of(conn, id)?.join(" › "),
            None => "no location".into(),
        })
    };
    let (from_name, to_name) = (place(&from)?, place(&to_location.map(String::from))?);
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    // Counts stay by location: if the destination already holds this same
    // purchase (same product and dates), the moved units join that row.
    let same: Option<String> = tx
        .query_row(
            "SELECT t.id FROM lot t JOIN lot s ON s.id = ?1
             WHERE t.id <> s.id AND t.deleted = 0 AND t.product_id = s.product_id AND t.location_id IS ?2
               AND t.acquired_on = s.acquired_on AND t.expires_on IS s.expires_on AND t.date_type = s.date_type
               AND t.variant_id IS s.variant_id AND t.currency IS s.currency
             LIMIT 1",
            params![lot_id, to_location],
            |r| r.get(0),
        )
        .optional()?;
    let moved_id = if let Some(target) = same {
        let share = cost.map(|c| (c as f64 * q / received).round() as i64);
        tx.execute(
            "UPDATE lot SET quantity = quantity + ?2, cost_cents = CASE WHEN ?3 IS NULL THEN cost_cents ELSE COALESCE(cost_cents, 0) + ?3 END,
               modified_at = ?4 WHERE id = ?1",
            params![target, q, share, now],
        )?;
        tx.execute(
            "UPDATE lot SET quantity = quantity - ?2, cost_cents = cost_cents - COALESCE(?3, 0), modified_at = ?4 WHERE id = ?1",
            params![lot_id, q, share, now],
        )?;
        target
    } else if (q - on_hand).abs() < 1e-9 {
        // The whole remaining lot moves.
        tx.execute("UPDATE lot SET location_id = ?2, modified_at = ?3 WHERE id = ?1", params![lot_id, to_location, now])?;
        lot_id.to_string()
    } else {
        // Part moves: a new lot takes q, the original's received quantity drops by q.
        let share = cost.map(|c| (c as f64 * q / received).round() as i64);
        let id = db::new_id();
        tx.execute(
            "INSERT INTO lot (id, product_id, variant_id, location_id, trip_id, quantity, acquired_on, expires_on, date_type, cost_cents,
               held_for, notes, created_at, modified_at, currency)
             SELECT ?2, product_id, variant_id, ?3, trip_id, ?4, acquired_on, expires_on, date_type, ?5, held_for, notes, ?6, ?6, currency
             FROM lot WHERE id = ?1",
            params![lot_id, id, to_location, q, share, now],
        )?;
        tx.execute(
            "UPDATE lot SET quantity = quantity - ?2, cost_cents = cost_cents - COALESCE(?3, 0), modified_at = ?4 WHERE id = ?1",
            params![lot_id, q, share, now],
        )?;
        id
    };
    let name: String = tx.query_row("SELECT name FROM product WHERE id = ?1", [&product_id], |r| r.get(0))?;
    db::log_change(&tx, "lot", Some(&moved_id), "moved", &format!("Moved {q} of {name} from {from_name} to {to_name}"))?;
    tx.commit()?;
    Ok(moved_id)
}

/// Correct a lot's dates (a misread label, a new best-by after checking).
pub fn update_lot_dates(conn: &Connection, lot_id: &str, acquired_on: &str, expires_on: Option<&str>, date_type: &str) -> Result<(), InvError> {
    parse_date(acquired_on)?;
    if let Some(e) = expires_on {
        parse_date(e)?;
    }
    if !["best_by", "use_by", "none"].contains(&date_type) {
        return Err(bad("Choose best by, use by, or no date."));
    }
    let date_type = if expires_on.is_none() { "none" } else { date_type };
    let n = conn.execute(
        "UPDATE lot SET acquired_on = ?2, expires_on = ?3, date_type = ?4, modified_at = ?5 WHERE id = ?1 AND deleted = 0",
        params![lot_id, acquired_on, expires_on, date_type, db::now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That lot no longer exists."));
    }
    db::log_change(conn, "lot", Some(lot_id), "updated", &format!("Lot dates corrected (expires {})", expires_on.unwrap_or("no date")))?;
    Ok(())
}

pub fn on_hand(conn: &Connection, product_id: &str) -> Result<f64, InvError> {
    Ok(conn.query_row("SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1", [product_id], |r| r.get(0))?)
}

// --------------------------------------------------------- stock reductions

pub const REASONS: &[&str] = &["used", "donated", "spoiled", "expired", "broken", "lost", "stolen", "count_correction"];
/// What kind of use, when "used" needs saying more (agreed 2026-12-10: pet food is its own reason for food).
pub const DETAILS: &[&str] = &["pet_food"];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Taken {
    pub lot_id: String,
    pub quantity: f64,
}

/// Take stock away, with a reason. Draws from the oldest lot first (soonest
/// expiry, then earliest acquired), or from one chosen lot when overridden.
pub fn reduce(
    conn: &Connection,
    product_id: &str,
    quantity: f64,
    reason: &str,
    occurred_on: &str,
    from_lot: Option<&str>,
    notes: Option<&str>,
) -> Result<Vec<Taken>, InvError> {
    reduce_for_gift(conn, product_id, quantity, reason, occurred_on, from_lot, notes, None)
}

/// Take stock from one place (agreed 2026-12-10: every take asks where it came from; the earliest-expiring lot
/// there goes first). `place` is a location id, or "" for stock with no place set. `detail` says what kind of
/// use ("pet_food").
#[allow(clippy::too_many_arguments)]
pub fn take_from_place(
    conn: &Connection,
    product_id: &str,
    quantity: f64,
    reason: &str,
    occurred_on: &str,
    place: Option<&str>,
    detail: Option<&str>,
    notes: Option<&str>,
) -> Result<Vec<Taken>, InvError> {
    if detail.is_some() && reason != "used" {
        return Err(bad("A kind of use goes with Used."));
    }
    reduce_inner(conn, product_id, quantity, reason, occurred_on, None, notes, None, None, None, place, detail)
}

/// `reduce`, recording which compassion-budget gift the stock went to.
#[allow(clippy::too_many_arguments)]
pub fn reduce_for_gift(
    conn: &Connection,
    product_id: &str,
    quantity: f64,
    reason: &str,
    occurred_on: &str,
    from_lot: Option<&str>,
    notes: Option<&str>,
    gift_id: Option<&str>,
) -> Result<Vec<Taken>, InvError> {
    reduce_inner(conn, product_id, quantity, reason, occurred_on, from_lot, notes, gift_id, None, None, None, None)
}

/// Stock lent or given through the Community aid ledger (Phase 9). "lent" is only ever
/// made here: it is undone when the loan comes back, and it is never counted as use.
pub fn reduce_for_aid(conn: &Connection, product_id: &str, quantity: f64, reason: &str, occurred_on: &str, notes: Option<&str>, aid_id: &str) -> Result<Vec<Taken>, InvError> {
    if reason != "lent" && reason != "donated" {
        return Err(bad("Only lent or given stock goes through the aid ledger."));
    }
    reduce_inner(conn, product_id, quantity, reason, occurred_on, None, notes, None, Some(aid_id), None, None, None)
}

/// Food eaten in a logged meal (Inventory › Meals): "used", tied to the meal so undoing it puts the food back.
pub fn reduce_for_meal(conn: &Connection, product_id: &str, quantity: f64, occurred_on: &str, notes: Option<&str>, meal_log_id: &str) -> Result<Vec<Taken>, InvError> {
    reduce_inner(conn, product_id, quantity, "used", occurred_on, None, notes, None, None, Some(meal_log_id), None, None)
}

#[allow(clippy::too_many_arguments)]
fn reduce_inner(
    conn: &Connection,
    product_id: &str,
    quantity: f64,
    reason: &str,
    occurred_on: &str,
    from_lot: Option<&str>,
    notes: Option<&str>,
    gift_id: Option<&str>,
    aid_id: Option<&str>,
    meal_log_id: Option<&str>,
    place: Option<&str>,
    detail: Option<&str>,
) -> Result<Vec<Taken>, InvError> {
    if !REASONS.contains(&reason) && !(reason == "lent" && aid_id.is_some()) {
        return Err(bad("Choose a reason: used, given, spoiled, expired, broken, lost, stolen or count correction."));
    }
    if detail.is_some_and(|d| !DETAILS.contains(&d)) {
        return Err(bad("That kind of use is not known."));
    }
    if !(quantity > 0.0) {
        return Err(bad("Quantity must be more than zero."));
    }
    parse_date(occurred_on)?;
    let mut stmt = conn.prepare(
        "SELECT id, on_hand FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0 AND (?2 IS NULL OR id = ?2)
           AND (?3 IS NULL OR COALESCE(location_id, '') = ?3)
         ORDER BY expires_on IS NULL, expires_on, acquired_on, created_at",
    )?;
    let lots: Vec<(String, f64)> = stmt.query_map(params![product_id, from_lot, place], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let have: f64 = lots.iter().map(|l| l.1).sum();
    if have + 1e-9 < quantity {
        return Err(InvError::NotEnough { have, want: quantity });
    }
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let mut left = quantity;
    let mut taken = Vec::new();
    for (lot_id, avail) in lots {
        if left <= 1e-9 {
            break;
        }
        let q = left.min(avail);
        tx.execute(
            "INSERT INTO stock_reduction (id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, gift_id, aid_id, meal_log_id, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11)",
            params![db::new_id(), lot_id, q, reason, occurred_on, notes, now, gift_id, aid_id, meal_log_id, detail],
        )?;
        taken.push(Taken { lot_id, quantity: q });
        left -= q;
    }
    let name: String = tx.query_row("SELECT name FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
    db::log_change(&tx, "stock", Some(product_id), reason, &format!("{quantity} of {name} {reason}"))?;
    tx.commit()?;
    Ok(taken)
}

// ------------------------------------------------------------------- flows

/// Weeks of history the actual burn rate looks back over.
pub const BURN_WINDOW_WEEKS: f64 = 12.0;
/// Less history than this and the actual rate is too noisy to trust.
pub const MIN_HISTORY_WEEKS: f64 = 2.0;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub on_hand: f64,
    /// Actual use per week over recent history (None until there is enough).
    pub burn_rate_actual: Option<f64>,
    pub burn_rate_estimate: Option<f64>,
    /// Use per week from the dose schedules in Medicines (inner units), when any.
    pub burn_rate_scheduled: Option<f64>,
    /// The rate used for planning: the dose schedule or actual use (whichever is more), else the estimate.
    pub burn_rate: Option<f64>,
    pub lead_time_days: Option<f64>,
    pub safety_stock: f64,
    pub reorder_point: f64,
    pub below_reorder_point: bool,
    /// on hand ÷ daily burn rate; None when nothing is being used.
    pub days_of_coverage: Option<f64>,
    pub critical: bool,
    /// Units a critical item should hold (N+1: at least 2).
    pub redundancy_target: Option<i64>,
    pub has_spare: Option<bool>,
    /// Units inside each container (pills per bottle, cells per pack), when set.
    /// Use rates are then counted in those units, and days follow from units,
    /// not containers. Stock, safety stock and spares stay in containers.
    pub units_per_package: Option<f64>,
    /// What one inner unit is called ("pill", "AA cell"); None means "unit".
    pub unit_name: Option<String>,
    /// On hand counted in inner units (None without units per package).
    pub on_hand_units: Option<f64>,
    /// The planning rate converted to containers per week (equals `burn_rate`
    /// when there are no inner units). Everything sized in containers uses it.
    pub burn_rate_containers: Option<f64>,
}

/// Units per container and the unit's name, from a product's attributes.
/// `units_per_package` is the Medicine template's field and the planning
/// field for every other non-food item; it applies only when above zero.
pub fn inner_units(attrs: &serde_json::Value) -> (Option<f64>, Option<String>) {
    let upp = attrs
        .get("units_per_package")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
        .filter(|u| *u > 0.0);
    let name = attrs.get("unit_name").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    (upp, name)
}

/// The measured use rate (per week, in containers): use logged over the last 12 weeks, divided
/// by the weeks since use was first logged (review finding 2, author 2026-12-04: "as from first
/// used, not when first purchased"). Stock bought long ago does not count as weeks of history.
/// Until two weeks of logging have passed, the household's own estimate stands.
pub fn burn_rate_actual(conn: &Connection, product_id: &str, today: &str) -> Result<Option<f64>, InvError> {
    let today = parse_date(today)?;
    // No use ever logged is not a measured rate of zero: the estimate stands
    // until the household starts recording use.
    let first: Option<String> = conn.query_row(
        "SELECT MIN(r.occurred_on) FROM stock_reduction r JOIN lot l ON l.id = r.lot_id WHERE l.product_id = ?1 AND r.reason = 'used' AND r.deleted = 0",
        [product_id],
        |r| r.get(0),
    )?;
    let Some(first) = first else { return Ok(None) };
    // Days of logging, counting the first day: use logged today and every day since.
    let days = ((today - parse_date(&first)?).whole_days() + 1).min((BURN_WINDOW_WEEKS * 7.0) as i64);
    let history_weeks = days as f64 / 7.0;
    if history_weeks < MIN_HISTORY_WEEKS {
        return Ok(None);
    }
    let since = today - time::Duration::days(days - 1);
    let used: f64 = conn.query_row(
        "SELECT COALESCE(SUM(r.quantity), 0) FROM stock_reduction r JOIN lot l ON l.id = r.lot_id
         WHERE l.product_id = ?1 AND r.reason = 'used' AND r.deleted = 0 AND r.occurred_on >= ?2 AND r.occurred_on <= ?3",
        params![product_id, since.to_string(), today.to_string()],
        |r| r.get(0),
    )?;
    Ok(Some(used / history_weeks))
}

pub fn flow(conn: &Connection, product_id: &str, today: &str) -> Result<Flow, InvError> {
    #[allow(clippy::type_complexity)]
    let (estimate, lead, safety, min_on_hand, critical, target, attrs): (Option<f64>, Option<f64>, Option<f64>, Option<f64>, i64, Option<i64>, Option<String>) = conn
        .query_row(
            "SELECT burn_rate_estimate, lead_time_days, safety_stock, min_on_hand, critical, redundancy_target, attributes FROM product WHERE id = ?1",
            [product_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .optional()?
        .ok_or_else(|| bad("That product no longer exists."))?;
    let attrs: serde_json::Value = attrs.as_deref().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let (upp, unit_name) = inner_units(&attrs);
    let per = upp.unwrap_or(1.0);
    let on_hand = on_hand(conn, product_id)?;
    // Use is logged in containers; the rate is shown and entered in inner units.
    let actual = burn_rate_actual(conn, product_id, today)?.map(|b| b * per);
    // A medicine taken on a schedule (Medicines) is used at that rate, whatever was guessed here
    // (walk-through, 2026-12-08: a guess of 0.5 a week read as 1,680 days of a daily pill).
    let scheduled = crate::medicine::scheduled_per_week(conn, product_id, today)?;
    let burn = match (actual, scheduled) {
        (Some(a), Some(s)) => Some(a.max(s)),
        (a, s) => a.or(s).or(estimate),
    };
    let burn_containers = burn.map(|b| b / per);
    let safety = safety.unwrap_or(0.0);
    let critical = critical == 1;
    let target = if critical { Some(target.unwrap_or(2).max(2)) } else { target };

    // Reorder point: enough to cover use until more can arrive, plus the margin.
    let mut reorder = burn_containers.unwrap_or(0.0) * lead.unwrap_or(0.0) / 7.0 + safety;
    if let Some(m) = min_on_hand {
        reorder = reorder.max(m); // a hand-set minimum is a floor
    }
    if let Some(t) = target {
        reorder = reorder.max(t as f64); // never plan to drop below the spare
    }
    let days = burn_containers.filter(|b| *b > 0.0).map(|b| on_hand / (b / 7.0));
    Ok(Flow {
        on_hand,
        burn_rate_actual: actual,
        burn_rate_estimate: estimate,
        burn_rate_scheduled: scheduled,
        burn_rate: burn,
        lead_time_days: lead,
        safety_stock: safety,
        reorder_point: reorder,
        below_reorder_point: on_hand < reorder - 1e-9,
        days_of_coverage: days,
        critical,
        redundancy_target: target,
        has_spare: target.map(|t| on_hand >= t as f64),
        units_per_package: upp,
        unit_name,
        on_hand_units: upp.map(|u| on_hand * u),
        burn_rate_containers: burn_containers,
    })
}

// ---------------------------------------------------------------- dispersal

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dispersal {
    /// The separate places holding stock, by name ("Home › Basement").
    pub places: Vec<String>,
    /// True for a critical item whose stock sits in only one place.
    pub at_risk: bool,
}

/// A "place" is a location's top two levels (Home › Basement): two shelves in
/// one basement share a fate in a flood; the basement and the garage do not.
pub fn dispersal(conn: &Connection, product_id: &str) -> Result<Dispersal, InvError> {
    let critical: i64 = conn.query_row("SELECT critical FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
    let mut stmt = conn.prepare("SELECT DISTINCT location_id FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0")?;
    let locs: Vec<Option<String>> = stmt.query_map([product_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut places: Vec<String> = Vec::new();
    for l in &locs {
        let p = match l {
            Some(id) => path_of(conn, id)?.into_iter().take(2).collect::<Vec<_>>().join(" › "),
            None => "No location set".to_string(),
        };
        if !places.contains(&p) {
            places.push(p);
        }
    }
    places.sort();
    Ok(Dispersal { at_risk: critical == 1 && places.len() == 1, places })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    const UTILITIES: &str = "ca000000-0000-4000-8000-000000000003";

    fn fresh() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        (dir, conn)
    }

    fn product(c: &Connection, f: impl FnOnce(&mut ProductInput)) -> String {
        let mut p = ProductInput { name: "Water filter cartridge".into(), category_id: UTILITIES.into(), ..Default::default() };
        f(&mut p);
        create_product(c, &p).unwrap()
    }

    fn lot(q: f64, on: &str, exp: Option<&str>) -> LotInput {
        LotInput { quantity: q, acquired_on: on.into(), expires_on: exp.map(Into::into), ..Default::default() }
    }

    #[test]
    fn split_at_entry_divides_quantity_and_cost() {
        let (_d, c) = fresh();
        let home = create_location(&c, None, "Home", "place").unwrap();
        let pantry = create_location(&c, Some(&home), "Pantry", "room").unwrap();
        let shelf = create_location(&c, Some(&create_location(&c, Some(&home), "Basement", "room").unwrap()), "Shelf B", "storage").unwrap();
        assert_eq!(path_of(&c, &shelf).unwrap(), ["Home", "Basement", "Shelf B"]);

        let p = product(&c, |_| {});
        let mut l = lot(12.0, "2026-11-01", None);
        l.cost_cents = Some(1000);
        let ids = add_lots(&c, &p, &l, &[Split { location_id: Some(pantry), quantity: 8.0 }, Split { location_id: Some(shelf), quantity: 4.0 }]).unwrap();
        assert_eq!(ids.len(), 2);
        assert_eq!(on_hand(&c, &p).unwrap(), 12.0);
        let cents: i64 = c.query_row("SELECT SUM(cost_cents) FROM lot WHERE product_id = ?1", [&p], |r| r.get(0)).unwrap();
        assert_eq!(cents, 1000);

        let wrong = add_lots(&c, &p, &l, &[Split { location_id: None, quantity: 5.0 }]);
        assert!(matches!(wrong, Err(InvError::Invalid(_))));
    }

    #[test]
    fn reductions_draw_from_the_oldest_lot_first_and_need_a_reason() {
        let (_d, c) = fresh();
        let p = product(&c, |_| {});
        let late = add_lots(&c, &p, &lot(5.0, "2026-10-01", Some("2028-01-01")), &[]).unwrap()[0].clone();
        let soon = add_lots(&c, &p, &lot(5.0, "2026-11-01", Some("2027-01-01")), &[]).unwrap()[0].clone();

        let t = reduce(&c, &p, 7.0, "used", "2026-11-10", None, None).unwrap();
        assert_eq!(t, vec![Taken { lot_id: soon.clone(), quantity: 5.0 }, Taken { lot_id: late.clone(), quantity: 2.0 }]);
        assert_eq!(on_hand(&c, &p).unwrap(), 3.0);

        assert!(matches!(reduce(&c, &p, 1.0, "misplaced", "2026-11-10", None, None), Err(InvError::Invalid(_))));
        assert!(matches!(reduce(&c, &p, 4.0, "used", "2026-11-10", None, None), Err(InvError::NotEnough { .. })));
        // Override: take from a chosen lot.
        let t = reduce(&c, &p, 1.0, "donated", "2026-11-10", Some(&late), None).unwrap();
        assert_eq!(t[0].lot_id, late);
    }

    #[test]
    fn reorder_point_recalculates_when_burn_rate_changes() {
        let (_d, c) = fresh();
        // Estimate 2 a week, 14-day lead time, safety stock 3: 2 × 2 + 3 = 7.
        let p = product(&c, |p| {
            p.burn_rate_estimate = Some(2.0);
            p.lead_time_days = Some(14.0);
            p.safety_stock = Some(3.0);
        });
        add_lots(&c, &p, &lot(60.0, "2026-08-25", None), &[]).unwrap();
        let f = flow(&c, &p, "2026-08-26").unwrap();
        assert_eq!(f.burn_rate_actual, None, "too little history yet");
        assert_eq!(f.reorder_point, 7.0);

        // 12 weeks later, actual use has been 4 a week: 4 × 2 + 3 = 11.
        for w in 0..12 {
            let d = parse_date("2026-08-26").unwrap() + time::Duration::weeks(w);
            reduce(&c, &p, 4.0, "used", &d.to_string(), None, None).unwrap();
        }
        let f = flow(&c, &p, "2026-11-17").unwrap();
        assert!((f.burn_rate.unwrap() - 4.0).abs() < 0.01, "burn {:?}", f.burn_rate);
        assert!((f.reorder_point - 11.0).abs() < 0.05, "reorder {}", f.reorder_point);
        assert_eq!(f.on_hand, 12.0);
        assert!((f.days_of_coverage.unwrap() - 21.0).abs() < 0.1, "12 on hand at 4 a week is 3 weeks");
        // Donations and spoilage are not use: they don't move the burn rate.
        add_lots(&c, &p, &lot(10.0, "2026-11-17", None), &[]).unwrap();
        reduce(&c, &p, 5.0, "donated", "2026-11-17", None, None).unwrap();
        assert!((flow(&c, &p, "2026-11-17").unwrap().burn_rate.unwrap() - 4.0).abs() < 0.01);
    }

    /// Review finding 2: pills bought in August, logging started this week. The rate counts from
    /// the first logged use, not the purchase date; the estimate stands for the first two weeks.
    #[test]
    fn use_rate_counts_from_first_logged_use_not_the_purchase_date() {
        let (_d, c) = fresh();
        let p = product(&c, |p| {
            p.unit = Some("bottle".into());
            p.burn_rate_estimate = Some(14.0);
            p.attributes = Some(serde_json::json!({ "units_per_package": 90, "unit_name": "pill" }));
        });
        add_lots(&c, &p, &lot(2.0, "2026-08-01", None), &[]).unwrap();
        // 2 pills a day from 2026-11-20 (logged in bottles).
        let day = |n: i64| (parse_date("2026-11-20").unwrap() + time::Duration::days(n)).to_string();
        for n in 0..7 {
            reduce(&c, &p, 2.0 / 90.0, "used", &day(n), None, None).unwrap();
        }
        let f = flow(&c, &p, &day(6)).unwrap();
        assert_eq!(f.burn_rate_actual, None, "one week of logging: the estimate stands");
        assert!((f.burn_rate.unwrap() - 14.0).abs() < 1e-9);
        for n in 7..14 {
            reduce(&c, &p, 2.0 / 90.0, "used", &day(n), None, None).unwrap();
        }
        let f = flow(&c, &p, &day(13)).unwrap();
        // Before the fix: 28 pills over 12 weeks (from August) = about 2.3 a week.
        assert!((f.burn_rate_actual.unwrap() - 14.0).abs() < 0.01, "14 pills a week, measured: {:?}", f.burn_rate_actual);
    }

    #[test]
    fn use_rate_counts_units_inside_containers() {
        let (_d, c) = fresh();
        // 5 bottles of 60 pills, 2 pills a day (14 a week): 300 pills last 150 days.
        let p = product(&c, |p| {
            p.unit = Some("bottle".into());
            p.burn_rate_estimate = Some(14.0);
            p.lead_time_days = Some(14.0);
            p.attributes = Some(serde_json::json!({ "units_per_package": 60, "unit_name": "pill" }));
        });
        add_lots(&c, &p, &lot(5.0, "2026-08-25", None), &[]).unwrap();
        let f = flow(&c, &p, "2026-08-26").unwrap();
        assert_eq!(f.units_per_package, Some(60.0));
        assert_eq!(f.unit_name.as_deref(), Some("pill"));
        assert_eq!(f.on_hand_units, Some(300.0));
        assert!((f.days_of_coverage.unwrap() - 150.0).abs() < 1e-9, "days {:?}", f.days_of_coverage);
        // Reorder point in bottles: 14 pills a week for 2 weeks = 28 pills ≈ 0.47 bottle.
        assert!((f.reorder_point - 28.0 / 60.0).abs() < 1e-9, "reorder {}", f.reorder_point);

        // Use is logged in bottles (half a bottle a week = 30 pills a week).
        for w in 0..12 {
            let d = parse_date("2026-08-26").unwrap() + time::Duration::weeks(w);
            reduce(&c, &p, 0.25, "used", &d.to_string(), None, None).unwrap();
        }
        let f = flow(&c, &p, "2026-11-17").unwrap();
        assert!((f.burn_rate.unwrap() - 15.0).abs() < 0.1, "measured in pills a week: {:?}", f.burn_rate);
        assert!((f.burn_rate_containers.unwrap() - 0.25).abs() < 0.01);
        // 2 bottles left = 120 pills at 15 a week = 56 days.
        assert!((f.days_of_coverage.unwrap() - 56.0).abs() < 0.5, "days {:?}", f.days_of_coverage);
    }

    #[test]
    fn critical_items_want_a_spare_and_two_places() {
        let (_d, c) = fresh();
        let home = create_location(&c, None, "Home", "place").unwrap();
        let basement = create_location(&c, Some(&home), "Basement", "room").unwrap();
        let shelf_a = create_location(&c, Some(&basement), "Shelf A", "storage").unwrap();
        let shelf_b = create_location(&c, Some(&basement), "Shelf B", "storage").unwrap();
        let garage = create_location(&c, Some(&home), "Garage", "room").unwrap();
        let p = product(&c, |p| p.critical = true);

        add_lots(&c, &p, &lot(1.0, "2026-11-01", None), &[Split { location_id: Some(shelf_a.clone()), quantity: 1.0 }]).unwrap();
        let f = flow(&c, &p, "2026-11-17").unwrap();
        assert_eq!((f.redundancy_target, f.has_spare), (Some(2), Some(false)), "one is none");

        // Two shelves in one basement: still one place.
        add_lots(&c, &p, &lot(1.0, "2026-11-01", None), &[Split { location_id: Some(shelf_b), quantity: 1.0 }]).unwrap();
        assert_eq!(flow(&c, &p, "2026-11-17").unwrap().has_spare, Some(true));
        let d = dispersal(&c, &p).unwrap();
        assert!(d.at_risk);
        assert_eq!(d.places, ["Home › Basement"]);

        add_lots(&c, &p, &lot(1.0, "2026-11-01", None), &[Split { location_id: Some(garage), quantity: 1.0 }]).unwrap();
        assert!(!dispersal(&c, &p).unwrap().at_risk);
    }

    /// The exact path the Save and Quick save buttons take. (This is the test
    /// that would have caught "cannot start a transaction within a transaction".)
    #[test]
    fn create_entry_saves_product_and_lots_together() {
        let (_d, c) = fresh();
        let home = create_location(&c, None, "Home", "place").unwrap();
        let p = ProductInput { name: "Canned beans".into(), category_id: "ca000000-0000-4000-8000-000000000001".into(), ..Default::default() };
        let id = create_entry(&c, &p, Some(&lot(12.0, "2026-11-17", Some("2028-01-01"))), &[
            Split { location_id: Some(home.clone()), quantity: 8.0 },
            Split { location_id: None, quantity: 4.0 },
        ])
        .unwrap();
        assert_eq!(on_hand(&c, &id).unwrap(), 12.0);

        // Quick save: same path, marked incomplete.
        let q = ProductInput { incomplete: true, name: "Batteries AA".into(), ..p.clone() };
        let qid = create_entry(&c, &q, Some(&lot(24.0, "2026-11-17", None)), &[]).unwrap();
        assert_eq!(on_hand(&c, &qid).unwrap(), 24.0);

        // A refused split leaves no half-saved product behind.
        let before: i64 = c.query_row("SELECT count(*) FROM product", [], |r| r.get(0)).unwrap();
        let bad = create_entry(&c, &p, Some(&lot(10.0, "2026-11-17", None)), &[Split { location_id: None, quantity: 3.0 }]);
        assert!(bad.is_err());
        let after: i64 = c.query_row("SELECT count(*) FROM product", [], |r| r.get(0)).unwrap();
        assert_eq!(before, after);

        // Grouped writes nest: a reduction and a delete inside an outer group.
        let outer = db::Atomic::begin(&c).unwrap();
        reduce(&outer, &id, 2.0, "used", "2026-11-17", None, None).unwrap();
        views::delete_product(&outer, &qid).unwrap();
        outer.commit().unwrap();
        assert_eq!(on_hand(&c, &id).unwrap(), 10.0);
    }

    #[test]
    fn lots_move_whole_or_in_part() {
        let (_d, c) = fresh();
        let home = create_location(&c, None, "Home", "place").unwrap();
        let pantry = create_location(&c, Some(&home), "Pantry", "room").unwrap();
        let garage = create_location(&c, Some(&home), "Garage", "room").unwrap();
        let p = product(&c, |p| p.critical = true);
        let mut l = lot(10.0, "2026-11-01", Some("2028-01-01"));
        l.cost_cents = Some(1000);
        let lid = add_lots(&c, &p, &l, &[Split { location_id: Some(pantry.clone()), quantity: 10.0 }]).unwrap()[0].clone();
        reduce(&c, &p, 2.0, "used", "2026-11-10", None, None).unwrap(); // 8 left in the pantry
        assert!(dispersal(&c, &p).unwrap().at_risk);

        // Move 3 of the 8 to the garage: now two places, same total.
        let moved = move_lot(&c, &lid, Some(&garage), Some(3.0)).unwrap();
        assert_ne!(moved, lid);
        assert_eq!(on_hand(&c, &p).unwrap(), 8.0);
        assert!(!dispersal(&c, &p).unwrap().at_risk);
        let (exp, cents): (String, i64) = c.query_row("SELECT expires_on, cost_cents FROM lot WHERE id = ?1", [&moved], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(exp, "2028-01-01", "dates travel with the units");
        let total: i64 = c.query_row("SELECT SUM(cost_cents) FROM lot WHERE product_id = ?1", [&p], |r| r.get(0)).unwrap();
        assert_eq!((cents, total), (300, 1000), "cost is shared, never lost");

        // Moving the rest into the garage, which already holds this same purchase,
        // joins that row: one line per place, not one per move.
        assert_eq!(move_lot(&c, &lid, Some(&garage), None).unwrap(), moved);
        let rows: i64 = c.query_row("SELECT count(*) FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0", [&p], |r| r.get(0)).unwrap();
        assert_eq!(rows, 1);
        assert_eq!(on_hand(&c, &p).unwrap(), 8.0);
        let total: i64 = c.query_row("SELECT SUM(cost_cents) FROM lot WHERE product_id = ?1", [&p], |r| r.get(0)).unwrap();
        assert_eq!(total, 1000, "cost is never lost in a merge");
        assert!(dispersal(&c, &p).unwrap().at_risk);
        assert!(move_lot(&c, &moved, Some(&pantry), Some(99.0)).is_err());

        // A different purchase in the same place stays its own row (its dates differ).
        add_lots(&c, &p, &lot(2.0, "2026-11-15", Some("2029-01-01")), &[Split { location_id: Some(garage.clone()), quantity: 2.0 }]).unwrap();
        let rows: i64 = c.query_row("SELECT count(*) FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0", [&p], |r| r.get(0)).unwrap();
        assert_eq!(rows, 2);

        update_lot_dates(&c, &moved, "2026-11-01", Some("2027-06-30"), "use_by").unwrap();
        let dt: String = c.query_row("SELECT date_type FROM lot WHERE id = ?1", [&moved], |r| r.get(0)).unwrap();
        assert_eq!(dt, "use_by");
    }

    #[test]
    fn quick_save_is_flagged_incomplete() {
        let (_d, c) = fresh();
        let p = product(&c, |p| p.incomplete = true);
        let inc: i64 = c.query_row("SELECT incomplete FROM product WHERE id = ?1", [&p], |r| r.get(0)).unwrap();
        assert_eq!(inc, 1);
    }
}

#[cfg(test)]
mod take_tests {
    use super::*;
    use crate::crypto::DbKey;
    fn test_db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        (dir, c)
    }

    /// Agreed 2026-12-10: every take says which place; the earliest-expiring lot there goes first; a count
    /// correction is its own reason, and pet food is a kind of use.
    #[test]
    fn take_from_a_place_with_its_reason() {
        let (_d, c) = test_db();
        let shelf = create_location(&c, None, "Pantry shelf", "storage").unwrap();
        let p = create_entry(&c, &ProductInput { name: "Rice".into(), category_id: "ca000000-0000-4000-8000-000000000001".into(), ..Default::default() }, None, &[]).unwrap();
        add_lots(&c, &p, &LotInput { quantity: 3.0, acquired_on: "2026-11-01".into(), expires_on: Some("2027-06-01".into()), ..Default::default() }, &[Split { location_id: Some(shelf.clone()), quantity: 3.0 }]).unwrap();
        add_lots(&c, &p, &LotInput { quantity: 2.0, acquired_on: "2026-11-02".into(), expires_on: Some("2027-01-01".into()), ..Default::default() }, &[]).unwrap();
        // From the shelf only, though the lot with no place expires sooner.
        let t = take_from_place(&c, &p, 1.0, "spoiled", "2026-12-11", Some(&shelf), None, None).unwrap();
        let shelf_lot: String = c.query_row("SELECT id FROM lot WHERE product_id = ?1 AND location_id = ?2", params![p, shelf], |r| r.get(0)).unwrap();
        assert_eq!(t[0].lot_id, shelf_lot);
        // No place set: "".
        take_from_place(&c, &p, 2.0, "count_correction", "2026-12-11", Some(""), None, None).unwrap();
        assert!(take_from_place(&c, &p, 1.0, "used", "2026-12-11", Some(""), None, None).is_err(), "nothing left there");
        take_from_place(&c, &p, 1.0, "used", "2026-12-11", Some(&shelf), Some("pet_food"), None).unwrap();
        let detail: String = c.query_row("SELECT detail FROM stock_reduction WHERE detail IS NOT NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(detail, "pet_food");
        assert!(take_from_place(&c, &p, 0.5, "spoiled", "2026-12-11", Some(&shelf), Some("pet_food"), None).is_err());
        assert!((on_hand(&c, &p).unwrap() - 1.0).abs() < 1e-9);
    }
}
