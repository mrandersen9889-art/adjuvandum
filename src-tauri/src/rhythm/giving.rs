//! The compassion budget (spec, decided).
//!
//! What can be given, without ever taking the household below a 3-month
//! supply in any category (the prudence floor):
//!
//! ```text
//! giving reserve lots ───────────────────────────────► always givable
//! near-expiry lots (60 days) ── minus use before expiry ─► givable, first in first out; anyone can log
//! surplus above the floor:
//!   food   ── days of food over 90 ──► that share of each food
//!   water  ── days of water over 90 ─► that share of each water container
//!   other  ── on hand − (90 days of use + safety stock, never below the spare) ─► surplus
//!            (items with no use rate can't show a surplus)
//! skills and time ── people who "Can teach" ──► hours given
//! money ───────────────────────────────────────► dollars given
//! ```
//!
//! Heads of household approve gifts from surplus; until then a surplus gift
//! is pending and stock is untouched. Every gift is kept: items, dates and
//! recipients, inside the encrypted database only. Donations recorded through
//! Take from stock show in the history too.
//!
//! The 10% giving reserve on top of stock targets is part of readiness
//! (`readiness::GIVING_RESERVE_SHARE`). The emergency recalculation from live
//! days left comes with Test Run (Phase 6).

use crate::db::{self, new_id, now_iso};
use crate::inventory::{self, parse_date, InvError};
use crate::{planning, readiness};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

/// Giving never takes the household below this many days in any category.
pub const FLOOR_DAYS: f64 = 90.0;
/// Lots good for no more than this many days are offered as near-expiry gifts.
pub const NEAR_EXPIRY_DAYS: i64 = 60;
pub const KINDS: &[&str] = &["near_expiry", "surplus", "reserve", "skill", "money"];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Givable {
    pub product_id: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    /// Household stock (giving reserve not included).
    pub on_hand: f64,
    /// What the floor keeps.
    pub keep: f64,
    pub givable: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NearExpiry {
    pub lot_id: String,
    pub product_id: String,
    pub name: String,
    pub unit: String,
    pub good_through: String,
    pub on_hand: f64,
    /// On hand less what the household will use before it expires.
    pub givable: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Teacher {
    pub person: String,
    pub skill: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GiftRow {
    pub id: Option<String>,
    pub given_on: String,
    pub recipient: String,
    pub circle: Option<String>,
    pub kind: String,
    /// What was given, in words: "2 bottles of Ibuprofen", "3 hours: Canning lesson", "$40".
    pub what: String,
    pub status: String,
    pub approved_by: Option<String>,
    /// When the gift was logged (UTC, with time); None for figures not yet given.
    pub recorded_at: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Giving {
    pub floor_days: f64,
    pub food_days: Option<f64>,
    pub water_days: Option<f64>,
    pub reserve: Vec<Givable>,
    pub near_expiry: Vec<NearExpiry>,
    pub surplus: Vec<Givable>,
    /// Non-food items with no use rate: their surplus can't be known.
    pub unrated: usize,
    pub teachers: Vec<Teacher>,
    pub heads: Vec<Head>,
    pub pending: Vec<GiftRow>,
    pub history: Vec<GiftRow>,
}

fn household_lots(conn: &Connection, product_id: &str, reserve: bool) -> Result<Vec<(String, f64)>, InvError> {
    Ok(conn
        .prepare(
            "SELECT l.id, l.on_hand FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             WHERE l.product_id = ?1 AND l.on_hand > 1e-9 AND (COALESCE(l.held_for, p.held_for) = 'giving_reserve') = ?2
             ORDER BY l.expires_on IS NULL, l.expires_on, l.acquired_on",
        )?
        .query_map(params![product_id, reserve], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

fn sum(lots: &[(String, f64)]) -> f64 {
    lots.iter().map(|l| l.1).sum()
}

#[allow(clippy::type_complexity)]
fn products(conn: &Connection) -> Result<Vec<(String, String, String, i64, Option<String>, String)>, InvError> {
    Ok(conn
        .prepare(
            "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, c.name, c.code, s.name, p.unit FROM product p
             JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
             WHERE p.deleted = 0 AND p.active = 1 ORDER BY c.code, p.name",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?)
}

/// Surplus above the 3-month floor, per product.
fn surplus(conn: &Connection, today: &str) -> Result<(Vec<Givable>, usize, Option<f64>, Option<f64>), InvError> {
    let r = readiness::compute(conn, today)?;
    let food_days = r.shelf_stable.calories_and_macros.days;
    let water_days = r.water.days;
    let share = |days: Option<f64>| days.filter(|d| *d > FLOOR_DAYS).map(|d| (d - FLOOR_DAYS) / d).unwrap_or(0.0);
    let (food_share, water_share) = (share(food_days), share(water_days));
    let (mut out, mut unrated) = (vec![], 0);
    for (id, name, category, code, sub, unit) in products(conn)? {
        let on_hand = sum(&household_lots(conn, &id, false)?);
        if on_hand <= 1e-9 {
            continue;
        }
        let is_water = code == 1 && sub.as_deref() == Some("Water");
        let is_food = code == 1 && !is_water && sub.as_deref() != Some("Filters");
        let givable = if is_food {
            on_hand * food_share
        } else if is_water {
            on_hand * water_share
        } else {
            let f = inventory::flow(conn, &id, today)?;
            match f.burn_rate_containers.filter(|b| *b > 0.0) {
                Some(b) => {
                    let keep = (FLOOR_DAYS * b / 7.0 + f.safety_stock).max(f.redundancy_target.unwrap_or(0) as f64);
                    (on_hand - keep).max(0.0)
                }
                None => {
                    unrated += 1;
                    0.0
                }
            }
        };
        if givable > 1e-9 {
            out.push(Givable { product_id: id, name, category, unit, on_hand, keep: on_hand - givable, givable });
        }
    }
    Ok((out, unrated, food_days, water_days))
}

fn heads(conn: &Connection) -> Result<Vec<Head>, InvError> {
    Ok(conn
        .prepare(
            "SELECT id, name FROM person WHERE deleted = 0 AND head_of_household = 1
             AND circle_id = 'c0000000-0000-4000-8000-000000000001' ORDER BY name",
        )?
        .query_map([], |r| Ok(Head { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

fn fmt(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}").trim_end_matches('0').trim_end_matches('.').to_string() }
}

fn gift_rows(conn: &Connection, pending: bool) -> Result<Vec<GiftRow>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT g.id, g.given_on, g.recipient, c.name, g.kind, COALESCE(p.brand || ' ', '') || p.name, p.unit, g.quantity, g.hours, g.amount_usd,
                g.description, g.status, a.name, g.created_at, g.currency
         FROM gift g LEFT JOIN product p ON p.id = g.product_id LEFT JOIN circle c ON c.id = g.circle_id LEFT JOIN person a ON a.id = g.approved_by
         WHERE g.deleted = 0 AND (g.status = 'pending') = ?1 ORDER BY g.given_on DESC, g.created_at DESC",
    )?;
    let home = crate::money::household(conn)?;
    let rows = stmt.query_map([pending], |r| {
        let cur: Option<String> = r.get(14)?;
        let (product, unit, qty, hours, usd, desc): (Option<String>, Option<String>, Option<f64>, Option<f64>, Option<f64>, Option<String>) =
            (r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?);
        let what = match (product, qty, hours, usd) {
            (Some(p), Some(q), _, _) => format!("{} {} of {p}", fmt(q), unit.unwrap_or_default()),
            (_, _, Some(h), _) => format!("{} hour{}{}", fmt(h), if (h - 1.0).abs() < 1e-9 { "" } else { "s" }, desc.as_ref().map(|d| format!(": {d}")).unwrap_or_default()),
            (_, _, _, Some(d)) => crate::money::fmt_units(d, cur.as_deref(), &home),
            _ => desc.clone().unwrap_or_default(),
        };
        Ok(GiftRow {
            id: Some(r.get(0)?),
            given_on: r.get(1)?,
            recipient: r.get(2)?,
            circle: r.get(3)?,
            kind: r.get(4)?,
            what,
            status: r.get(11)?,
            approved_by: r.get(12)?,
            recorded_at: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Everything the Giving screen shows.
pub fn giving(conn: &Connection, today: &str) -> Result<Giving, InvError> {
    let t = parse_date(today)?;
    let (surplus, unrated, food_days, water_days) = surplus(conn, today)?;

    let mut reserve = vec![];
    for (id, name, category, _, _, unit) in products(conn)? {
        let q = sum(&household_lots(conn, &id, true)?);
        if q > 1e-9 {
            reserve.push(Givable { product_id: id, name, category, unit, on_hand: q, keep: 0.0, givable: q });
        }
    }

    // Near expiry: household lots good for 60 days or less, oldest first.
    let mut stmt = conn.prepare(
        "SELECT l.id, p.id, COALESCE(p.brand || ' ', '') || p.name, p.unit, l.on_hand, l.expires_on, l.date_type, p.attributes
         FROM lot_on_hand l JOIN product p ON p.id = l.product_id
         WHERE p.deleted = 0 AND l.on_hand > 1e-9 AND l.expires_on IS NOT NULL AND l.date_type != 'none'
           AND COALESCE(l.held_for, p.held_for) != 'giving_reserve'
         ORDER BY l.expires_on",
    )?;
    #[allow(clippy::type_complexity)]
    let lots: Vec<(String, String, String, String, f64, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<Result<_, _>>()?;
    let mut near_expiry = vec![];
    for (lot, pid, name, unit, on_hand, exp, dtype, attrs) in lots {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let grace = if dtype == "best_by" { attrs.get("grace_days").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64 } else { 0 };
        let last = parse_date(&exp)? + time::Duration::days(grace);
        let days_left = (last - t).whole_days();
        if days_left < 0 || days_left > NEAR_EXPIRY_DAYS {
            continue;
        }
        let rate = inventory::flow(conn, &pid, today)?.burn_rate_containers.unwrap_or(0.0);
        let givable = (on_hand - rate / 7.0 * days_left as f64).max(0.0);
        if givable > 1e-9 {
            near_expiry.push(NearExpiry { lot_id: lot, product_id: pid, name, unit, good_through: last.to_string(), on_hand, givable });
        }
    }

    let teachers = planning::person_skills(conn)?
        .into_iter()
        .filter(|s| s.level >= 4)
        .map(|s| Teacher { person: s.person, skill: s.skill })
        .collect();

    // History: gifts, then donations recorded through Take from stock.
    let mut history = gift_rows(conn, false)?;
    let donated: Vec<GiftRow> = conn
        .prepare(
            "SELECT r.occurred_on, COALESCE(p.brand || ' ', '') || p.name, p.unit, SUM(r.quantity), r.notes, max(r.created_at) FROM stock_reduction r
             JOIN lot l ON l.id = r.lot_id JOIN product p ON p.id = l.product_id
             WHERE r.reason = 'donated' AND r.gift_id IS NULL AND r.deleted = 0 GROUP BY r.occurred_on, p.id, r.notes ORDER BY r.occurred_on DESC",
        )?
        .query_map([], |r| {
            let (on, name, unit, q, notes): (String, String, String, f64, Option<String>) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            Ok(GiftRow {
                id: None,
                given_on: on,
                recipient: notes.unwrap_or_else(|| "Not recorded".into()),
                circle: None,
                kind: "donated".into(),
                what: format!("{} {unit} of {name}", fmt(q)),
                status: "given".into(),
                approved_by: None,
                recorded_at: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    history.extend(donated);
    history.sort_by(|a, b| b.given_on.cmp(&a.given_on));

    Ok(Giving {
        floor_days: FLOOR_DAYS,
        food_days,
        water_days,
        reserve,
        near_expiry,
        surplus,
        unrated,
        teachers,
        heads: heads(conn)?,
        pending: gift_rows(conn, true)?,
        history,
    })
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GiftInput {
    pub kind: String,
    pub given_on: String,
    pub recipient: String,
    pub circle_id: Option<String>,
    pub product_id: Option<String>,
    pub lot_id: Option<String>,
    /// Goods, in the product's containers.
    pub quantity: Option<f64>,
    pub hours: Option<f64>,
    /// Money given, in whole units of the currency (the column keeps its first name, amount_usd).
    pub amount_usd: Option<f64>,
    /// Given in another currency than the household's (ISO code); None for the household's.
    pub currency: Option<String>,
    pub description: Option<String>,
    /// A head of household approving a surplus gift as it is logged.
    pub approved_by: Option<String>,
    /// The contact it went to; the same step logs the help on their page (user, 2026-11-20).
    pub person_id: Option<String>,
    /// A typed name to save as a new contact, in this circle.
    pub save_contact_circle: Option<String>,
}

/// Who a gift went to: a contact (name and circle from their record), or a typed name,
/// optionally saved as a new contact. Returns (name, contact id, circle).
pub fn resolve_recipient(conn: &Connection, person_id: Option<&str>, typed: &str, save_circle: Option<&str>) -> Result<(String, Option<String>, Option<String>), InvError> {
    if let Some(pid) = person_id.filter(|p| !p.is_empty()) {
        let (name, circle): (String, String) = conn
            .query_row("SELECT name, circle_id FROM person WHERE id = ?1 AND deleted = 0", [pid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or_else(|| bad("That person is no longer listed."))?;
        return Ok((name, Some(pid.to_string()), Some(circle)));
    }
    let name = typed.trim();
    if name.is_empty() {
        return Err(bad("Who received it? Choose a contact or type a name."));
    }
    if let Some(circle) = save_circle.filter(|c| !c.is_empty()) {
        let id = crate::people::save(conn, None, &crate::people::ContactInput { name: name.into(), circle_id: circle.into(), consent: false, ..Default::default() })?;
        return Ok((name.to_string(), Some(id), Some(circle.to_string())));
    }
    Ok((name.to_string(), None, None))
}

/// Log the help on a contact's page (household members have no help log).
fn log_help_for(conn: &Connection, person: &Option<String>, on: &str, what: &str, hours: Option<f64>) -> Result<(), InvError> {
    let Some(pid) = person else { return Ok(()) };
    let circle: String = conn.query_row("SELECT circle_id FROM person WHERE id = ?1", [pid], |r| r.get(0))?;
    if circle == crate::bugout::HOUSEHOLD_CIRCLE {
        return Ok(());
    }
    crate::people::log_help(conn, &crate::people::HelpInput { person_id: pid.clone(), direction: "given".into(), on_date: on.into(), what: what.into(), hours, notes: None })?;
    // Phase 9: a gift to someone of a paired household also goes into the aid ledger.
    crate::community::ledger::from_gift(conn, pid, on, what)?;
    Ok(())
}

fn gift_words(conn: &Connection, kind: &str, product: Option<&str>, qty: Option<f64>, hours: Option<f64>, usd: Option<f64>, currency: Option<&str>, desc: Option<&str>) -> Result<String, InvError> {
    Ok(match kind {
        "skill" => format!("{} hour{}{}", fmt(hours.unwrap_or(0.0)), if hours == Some(1.0) { "" } else { "s" }, desc.map(|d| format!(": {}", d.trim())).unwrap_or_default()),
        "money" => crate::money::fmt_units(usd.unwrap_or(0.0), currency, &crate::money::household(conn)?),
        _ => {
            let (name, unit): (String, String) = conn.query_row(
                "SELECT COALESCE(brand || ' ', '') || name, unit FROM product WHERE id = ?1",
                [product.unwrap_or_default()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            format!("{} {unit} of {name}", fmt(qty.unwrap_or(0.0)))
        }
    })
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GiveInput {
    pub product_id: String,
    pub quantity: f64,
    pub on: String,
    pub lot_id: Option<String>,
    pub person_id: Option<String>,
    pub recipient: String,
    pub save_contact_circle: Option<String>,
    /// The head of household approving it, in the same window (every gift needs approval).
    pub approved_by: Option<String>,
}

/// "Gave to someone" from the Take window: out of stock, into the giving record, and the
/// help logged on the person's page, in one step, approved by a head of household in the
/// same window.
pub fn give_from_stock(conn: &Connection, g: &GiveInput) -> Result<String, InvError> {
    parse_date(&g.on)?;
    match g.approved_by.as_deref() {
        Some(a) if is_head(conn, a)? => {}
        Some(_) => return Err(bad("Only a head of household can approve a gift.")),
        None => return Err(bad("Every gift needs a head of household's approval. Choose who approves it.")),
    }
    let tx = db::Atomic::begin(conn)?;
    let (name, person, _) = resolve_recipient(&tx, g.person_id.as_deref(), &g.recipient, g.save_contact_circle.as_deref())?;
    inventory::reduce(&tx, &g.product_id, g.quantity, "donated", &g.on, g.lot_id.as_deref(), Some(&format!("To {name}")))?;
    let what = gift_words(&tx, "goods", Some(&g.product_id), Some(g.quantity), None, None, None, None)?;
    log_help_for(&tx, &person, &g.on, &what, None)?;
    tx.commit()?;
    Ok(format!("Gave {what} to {name}."))
}

fn is_head(conn: &Connection, id: &str) -> Result<bool, InvError> {
    Ok(heads(conn)?.iter().any(|h| h.id == id))
}

/// Take a quantity from a product's lots: household or reserve lots only, oldest first.
fn take(conn: &Connection, product_id: &str, qty: f64, reserve: bool, on: &str, gift_id: &str, to: &str) -> Result<(), InvError> {
    let mut left = qty;
    for (lot, avail) in household_lots(conn, product_id, reserve)? {
        if left <= 1e-9 {
            break;
        }
        let q = left.min(avail);
        inventory::reduce_for_gift(conn, product_id, q, "donated", on, Some(&lot), Some(to), Some(gift_id))?;
        left -= q;
    }
    if left > 1e-6 {
        return Err(bad("Not enough on hand for that gift."));
    }
    Ok(())
}

fn surplus_of(conn: &Connection, product_id: &str, today: &str) -> Result<f64, InvError> {
    Ok(surplus(conn, today)?.0.into_iter().find(|g| g.product_id == product_id).map(|g| g.givable).unwrap_or(0.0))
}

/// Record a gift. Near-expiry, reserve, skill and money gifts are recorded as
/// given. A surplus gift is given only with a head of household's approval;
/// otherwise it waits, pending, and stock is untouched.
pub fn log_gift(conn: &Connection, g: &GiftInput, today: &str) -> Result<String, InvError> {
    if !KINDS.contains(&g.kind.as_str()) {
        return Err(bad("Choose what kind of gift this is."));
    }
    parse_date(&g.given_on)?;
    if g.person_id.is_none() && g.recipient.trim().is_empty() {
        return Err(bad("Who received it? A name, family or group is enough."));
    }
    let qty = g.quantity.filter(|q| *q > 0.0);
    let goods = ["near_expiry", "surplus", "reserve"].contains(&g.kind.as_str());
    if goods && (g.product_id.is_none() || qty.is_none()) {
        return Err(bad("Choose the item and how much."));
    }
    let product = g.product_id.as_deref().unwrap_or_default();
    let mut status = "given";
    match g.kind.as_str() {
        "near_expiry" => {
            let lot = g.lot_id.as_deref().ok_or_else(|| bad("Choose the lot to give."))?;
            let have: f64 = conn
                .query_row("SELECT on_hand FROM lot_on_hand WHERE id = ?1 AND product_id = ?2", params![lot, product], |r| r.get(0))
                .optional()?
                .ok_or_else(|| bad("That lot is gone."))?;
            if qty.unwrap() > have + 1e-9 {
                return Err(bad(&format!("Only {} in that lot.", fmt(have))));
            }
        }
        "reserve" => {
            let have = sum(&household_lots(conn, product, true)?);
            if qty.unwrap() > have + 1e-9 {
                return Err(bad(&format!("Only {} in the giving reserve.", fmt(have))));
            }
        }
        "surplus" => {
            let can = surplus_of(conn, product, today)?;
            if qty.unwrap() > can + 1e-9 {
                return Err(bad(&format!(
                    "That would go below the 3-month floor. Up to {} can be given from surplus.",
                    fmt((can * 100.0).floor() / 100.0)
                )));
            }
        }
        "skill" => {
            if !g.hours.is_some_and(|h| h > 0.0) || g.description.as_deref().is_none_or(|d| d.trim().is_empty()) {
                return Err(bad("Give the hours and what was taught or done."));
            }
        }
        "money" => {
            if !g.amount_usd.is_some_and(|a| a > 0.0) {
                return Err(bad("Enter the amount of money."));
            }
        }
        _ => unreachable!(),
    }
    // Every gift needs a head of household's approval (user decision 2026-11-20: "without
    // approval it is theft"). Approved as it is logged, or waiting until approved.
    match g.approved_by.as_deref() {
        Some(a) if is_head(conn, a)? => {}
        Some(_) => return Err(bad("Only a head of household can approve a gift.")),
        None => status = "pending",
    }
    let now = now_iso();
    let id = new_id();
    let approved = (status == "given").then(|| g.approved_by.clone()).flatten();
    let tx = db::Atomic::begin(conn)?;
    let (recipient, person, circle) = resolve_recipient(&tx, g.person_id.as_deref(), &g.recipient, g.save_contact_circle.as_deref())?;
    let circle_id = g.circle_id.clone().or(circle);
    let currency = if g.kind == "money" { crate::money::check(g.currency.as_deref())? } else { None };
    tx.execute(
        "INSERT INTO gift (id, given_on, recipient, circle_id, kind, product_id, lot_id, quantity, hours, amount_usd, description, status,
           approved_by, approved_on, created_at, modified_at, person_id, currency)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15,?16,?17)",
        params![
            id, g.given_on, recipient, circle_id, g.kind, g.product_id, g.lot_id, qty, g.hours, g.amount_usd,
            g.description.as_deref().map(str::trim), status, approved, approved.as_ref().map(|_| today), now, person, currency
        ],
    )?;
    if status == "given" {
        let what = gift_words(&tx, &g.kind, g.product_id.as_deref(), qty, g.hours, g.amount_usd, currency.as_deref(), g.description.as_deref())?;
        log_help_for(&tx, &person, &g.given_on, &what, if g.kind == "skill" { g.hours } else { None })?;
    }
    if status == "given" && goods {
        let to = recipient.as_str();
        match g.kind.as_str() {
            "near_expiry" => {
                inventory::reduce_for_gift(&tx, product, qty.unwrap(), "donated", &g.given_on, g.lot_id.as_deref(), Some(to), Some(&id))?;
            }
            "reserve" => take(&tx, product, qty.unwrap(), true, &g.given_on, &id, to)?,
            _ => take(&tx, product, qty.unwrap(), false, &g.given_on, &id, to)?,
        }
    }
    db::log_change(&tx, "gift", Some(&id), status, &format!("Gift ({}) to {}", g.kind, recipient))?;
    tx.commit()?;
    Ok(id)
}

/// A head of household approves a pending surplus gift: the floor is checked
/// again (stock may have changed) and the goods leave stock.
pub fn approve_gift(conn: &Connection, id: &str, approver: &str, today: &str) -> Result<(), InvError> {
    if !is_head(conn, approver)? {
        return Err(bad("Only a head of household can approve a gift."));
    }
    #[allow(clippy::type_complexity)]
    let (kind, product, qty, lot, on, to, person, hours, usd, desc, cur): (String, Option<String>, Option<f64>, Option<String>, String, String, Option<String>, Option<f64>, Option<f64>, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT kind, product_id, quantity, lot_id, given_on, recipient, person_id, hours, amount_usd, description, currency
             FROM gift WHERE id = ?1 AND status = 'pending' AND deleted = 0",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)),
        )
        .optional()?
        .ok_or_else(|| bad("That gift isn't waiting for approval."))?;
    if kind == "surplus" {
        let can = surplus_of(conn, product.as_deref().unwrap_or_default(), today)?;
        if qty.unwrap_or(0.0) > can + 1e-9 {
            return Err(bad(&format!("Stock has changed: only {} can be given now without going below the 3-month floor.", fmt(can))));
        }
    }
    let tx = db::Atomic::begin(conn)?;
    if let (Some(prod), Some(q)) = (product.as_deref(), qty) {
        match kind.as_str() {
            "near_expiry" => {
                inventory::reduce_for_gift(&tx, prod, q, "donated", &on, lot.as_deref(), Some(&to), Some(id))?;
            }
            "reserve" => take(&tx, prod, q, true, &on, id, &to)?,
            "surplus" => take(&tx, prod, q, false, &on, id, &to)?,
            _ => {}
        }
    }
    let what = gift_words(&tx, &kind, product.as_deref(), qty, hours, usd, cur.as_deref(), desc.as_deref())?;
    log_help_for(&tx, &person, &on, &what, if kind == "skill" { hours } else { None })?;
    tx.execute(
        "UPDATE gift SET status = 'given', approved_by = ?2, approved_on = ?3, modified_at = ?4 WHERE id = ?1",
        params![id, approver, today, now_iso()],
    )?;
    db::log_change(&tx, "gift", Some(id), "approved", &format!("Gift to {to} approved"))?;
    tx.commit()?;
    Ok(())
}

pub fn decline_gift(conn: &Connection, id: &str, approver: &str) -> Result<(), InvError> {
    if !is_head(conn, approver)? {
        return Err(bad("Only a head of household can decline a gift."));
    }
    let n = conn.execute(
        "UPDATE gift SET status = 'declined', approved_by = ?2, modified_at = ?3 WHERE id = ?1 AND status = 'pending'",
        params![id, approver, now_iso()],
    )?;
    if n == 0 {
        return Err(bad("That gift isn't waiting for approval."));
    }
    db::log_change(conn, "gift", Some(id), "declined", "Gift from surplus declined")?;
    Ok(())
}
