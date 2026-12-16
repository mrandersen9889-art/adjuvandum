//! The Table, at home: what we could put on it, what is locked, the floor warning, the impact
//! preview, and the record of each exchange agreed there (docs/features/exchange-table.md).
//!
//! ```text
//!  You have ── tray(): our inventory, skills and prepared list, with locks and the floor
//!  They have ─ their_side(): what they shared (news) — their prepared lists arrive live
//!  placing ─── place(): locks (prescription, firearms, carrot family), floor and reserve warnings
//!              (a reason is recorded, never a block), what the receiver should know
//!  preview ─── preview(): Test Run before and after, with our lines taken from stock in a
//!              savepoint that is rolled back, so it is the very figure a Test Run would give
//!  agreed ──── save_agreed(): the frozen record, the same on both computers
//!  handed ──── hand_over() / handed_by_them(): one line at a time; stock leaves then, and the
//!              ledger entry is written with the line's own id, so both ledgers match
//!  completed ─ every line handed over
//! ```

use super::table::{self, Lists, ListEntry, Placed, Private, TableItem, TableView};
use super::{bad, decide, ledger, share, CResult};
use crate::db::{self, new_id, now_iso};
use crate::inventory::{self, parse_date};
use crate::knowledge::safety;
use crate::rhythm::giving;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The household setting that lets firearms and ammunition onto the table (off by default).
pub const FIREARMS_KEY: &str = "table_firearms";
pub const PRESCRIPTION_LOCK: &str = "Prescription items cannot be exchanged.";
pub const CARROT_LOCK: &str = "Carrot-family plants are never exchanged: their deadly look-alikes are too close.";
pub const DANGEROUS_LOCK: &str = "Kept for identification only; never exchanged.";
pub const FIREARMS_NOTICE: &str =
    "Transfer laws for firearms and ammunition vary by state and must be checked before anything is handed over. Adjuvandum records the exchange only; it never arranges a transfer.";

// ------------------------------------------------------------------ You have

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrayGood {
    pub product_id: String,
    pub name: String,
    pub category: String,
    pub code: i64,
    pub subcategory: Option<String>,
    pub unit: String,
    pub on_hand: f64,
    pub days: Option<f64>,
    /// "ok", "low" or "out".
    pub cue: String,
    /// Kept and reused (tools, equipment): it can be lent.
    pub kept: bool,
    /// Why it can't go on the table, if it can't.
    pub lock: Option<String>,
    /// Giving any of it takes the household under the 3-month floor.
    pub reserve: bool,
    /// How much can be given without going under the floor.
    pub givable: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TraySkill {
    pub skill: String,
    pub people: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tray {
    pub goods: Vec<TrayGood>,
    pub skills: Vec<TraySkill>,
    /// Our prepared list for this household (Prepare for a visit), as table items.
    pub prepared: Vec<PreparedItem>,
    pub firearms_allowed: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreparedItem {
    pub id: String,
    /// bring, ask, talk, promise (the Prepare list's own words).
    pub list: String,
    pub what: String,
    pub product_id: Option<String>,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    /// good, skill, service, loan or info; None for lines prepared before it was asked.
    pub table_kind: Option<String>,
}

pub fn firearms_allowed(conn: &Connection) -> CResult<bool> {
    Ok(conn
        .query_row("SELECT value FROM household_setting WHERE key = ?1", [FIREARMS_KEY], |r| r.get::<_, String>(0))
        .optional()?
        .is_some_and(|v| v == "1"))
}

/// Firearms at the table: a decision for the heads of the household.
pub fn set_firearms(conn: &Connection, on: bool, agreed: &[String], today: &str) -> CResult<()> {
    let by = decide::check(conn, today, agreed)?;
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![FIREARMS_KEY, if on { "1" } else { "0" }, now_iso()],
    )?;
    db::log_change(conn, "community", None, "updated", &format!("Firearms at the Table {} by {by}", if on { "allowed" } else { "turned off" }))?;
    Ok(())
}

/// What a product says about itself for the Table: category, and any lock.
struct ProductFacts {
    name: String,
    category: String,
    code: i64,
    sub: Option<String>,
    unit: String,
    kept: bool,
    catalog_item_id: Option<String>,
}

fn facts(conn: &Connection, product_id: &str) -> CResult<ProductFacts> {
    conn.query_row(
        "SELECT COALESCE(p.brand || ' ', '') || p.name, c.name, c.code, s.name, p.unit, COALESCE(p.keep_kind, '') = 'kept', p.catalog_item_id
         FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.id = ?1 AND p.deleted = 0",
        [product_id],
        |r| Ok(ProductFacts { name: r.get(0)?, category: r.get(1)?, code: r.get(2)?, sub: r.get(3)?, unit: r.get(4)?, kept: r.get(5)?, catalog_item_id: r.get(6)? }),
    )
    .optional()?
    .ok_or_else(|| bad("That item is no longer in the inventory."))
}

/// The rules of §6: why an item may not go on the table (None: it may).
fn lock_of(conn: &Connection, f: &ProductFacts, product_id: &str) -> CResult<Option<String>> {
    if f.code == 2 && f.sub.as_deref().is_some_and(|s| s.to_lowercase().starts_with("prescription")) {
        return Ok(Some(PRESCRIPTION_LOCK.into()));
    }
    if let Some(g) = safety::gates_for(conn, f.catalog_item_id.as_deref(), Some(product_id), Some(&f.name))? {
        if g.carrot_family {
            return Ok(Some(CARROT_LOCK.into()));
        }
        if g.dangerous {
            return Ok(Some(DANGEROUS_LOCK.into()));
        }
    }
    Ok(None)
}

/// A typed name, not from the inventory: the plant rules still apply.
fn lock_of_name(conn: &Connection, name: &str) -> CResult<Option<String>> {
    if let Some(id) = safety::herbal_by_name(conn, name)? {
        if let Some(g) = safety::gates(conn, &id)? {
            if g.carrot_family {
                return Ok(Some(CARROT_LOCK.into()));
            }
            if g.dangerous {
                return Ok(Some(DANGEROUS_LOCK.into()));
            }
        }
    }
    if name.to_lowercase().contains("prescription") {
        return Ok(Some(PRESCRIPTION_LOCK.into()));
    }
    Ok(None)
}

/// How much of each product can be given without going under the floor: surplus and
/// near-expiry first, then the giving reserve.
struct Givable {
    free: HashMap<String, f64>,
    reserve: HashMap<String, f64>,
}

fn givable(conn: &Connection, today: &str) -> CResult<Givable> {
    let g = giving::giving(conn, today)?;
    let mut free: HashMap<String, f64> = HashMap::new();
    for s in &g.surplus {
        *free.entry(s.product_id.clone()).or_default() += s.givable;
    }
    for n in &g.near_expiry {
        *free.entry(n.product_id.clone()).or_default() += n.givable;
    }
    let mut reserve: HashMap<String, f64> = HashMap::new();
    for r in &g.reserve {
        *reserve.entry(r.product_id.clone()).or_default() += r.givable;
    }
    Ok(Givable { free, reserve })
}

pub fn tray(conn: &Connection, peer: &str, today: &str) -> CResult<Tray> {
    let goods = tray_goods(conn, today)?;
    let skills = share::skills(conn, true)?.into_iter().map(|s| TraySkill { skill: s.skill, people: s.people }).collect();
    let prepared = super::visit::view(conn, peer, today)?
        .items
        .into_iter()
        .map(|i| {
            let lesson = i.product_id.is_none() && is_lesson(&i.what);
            PreparedItem {
                table_kind: if lesson { Some("skill".into()) } else { i.table_kind },
                id: i.id.unwrap_or_default(),
                list: i.kind,
                what: i.what,
                product_id: i.product_id,
                quantity: if lesson { None } else { i.quantity },
                unit: i.unit,
            }
        })
        .collect();
    Ok(Tray { goods, skills, prepared, firearms_allowed: firearms_allowed(conn)? })
}

/// Our goods for "You have", with locks, the floor and the status cue.
pub fn tray_goods(conn: &Connection, today: &str) -> CResult<Vec<TrayGood>> {
    let fire = firearms_allowed(conn)?;
    let gv = givable(conn, today)?;
    let ids: Vec<String> = conn
        .prepare(
            "SELECT p.id FROM product p JOIN category c ON c.id = p.category_id
             WHERE p.deleted = 0 AND p.active = 1 AND (SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand l WHERE l.product_id = p.id) > 1e-9
             ORDER BY c.code, p.name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut goods = vec![];
    for id in ids {
        let f = facts(conn, &id)?;
        // Firearms and ammunition stay hidden until the heads turn them on.
        if f.code == 5 && !fire {
            continue;
        }
        let fl = inventory::flow(conn, &id, today)?;
        let free = gv.free.get(&id).copied().unwrap_or(0.0);
        let res = gv.reserve.get(&id).copied().unwrap_or(0.0);
        let cue = if fl.on_hand <= 1e-9 { "out" } else if fl.below_reorder_point { "low" } else { "ok" };
        goods.push(TrayGood {
            lock: lock_of(conn, &f, &id)?,
            reserve: free <= 1e-9 && !f.kept,
            givable: free + res,
            product_id: id,
            name: f.name,
            category: f.category,
            code: f.code,
            subcategory: f.sub,
            unit: f.unit,
            on_hand: fl.on_hand,
            days: fl.days_of_coverage,
            cue: cue.into(),
            kept: f.kept,
        });
    }
    Ok(goods)
}

/// Our prepared lists as they cross when we sit down: words only, no notes, no inventory ids.
pub fn my_lists(conn: &Connection, peer: &str, today: &str) -> CResult<Lists> {
    let v = super::visit::view(conn, peer, today)?;
    let entry = |i: &super::visit::VisitItem| ListEntry {
        id: i.id.clone().unwrap_or_default(),
        kind: if i.product_id.is_some() || i.quantity.is_some() { "good".into() } else { "service".into() },
        what: i.what.clone(),
        quantity: i.quantity,
        unit: i.unit.clone(),
        details: None,
    };
    Ok(Lists {
        offers: v.items.iter().filter(|i| i.kind == "bring" || i.kind == "promise").map(entry).collect(),
        needs: v.items.iter().filter(|i| i.kind == "ask").map(entry).collect(),
    })
}

// ------------------------------------------------------------------ They have

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TheirSide {
    pub received_on: Option<String>,
    pub stale: bool,
    pub coverage: Vec<share::Coverage>,
    pub offers: Vec<String>,
    pub needs: Vec<String>,
    pub skills: Vec<TraySkill>,
    pub relationship: String,
    pub fingerprint: Vec<String>,
    pub last_exchange: Option<String>,
}

pub fn their_side(conn: &Connection, peer: &str, today: &str) -> CResult<TheirSide> {
    let p = super::peers::get(conn, peer, today)?;
    let last: Option<String> = conn.query_row("SELECT MAX(on_date) FROM exchange WHERE peer_id = ?1 AND status != 'cancelled'", [peer], |r| r.get(0))?;
    let rel = if p.level == "cooperation" { "Fellowship" } else { "Village" };
    let (received_on, stale, s) = match p.received {
        Some(r) => (Some(r.received_on), r.stale, Some(r.share)),
        None => (None, false, None),
    };
    let s = s.unwrap_or_default();
    Ok(TheirSide {
        received_on,
        stale,
        coverage: s.coverage.unwrap_or_default(),
        offers: s.offers.unwrap_or_default(),
        needs: s.needs.unwrap_or_default(),
        skills: s.skills.unwrap_or_default().into_iter().map(|k| TraySkill { skill: k.skill, people: k.people }).collect(),
        relationship: rel.into(),
        fingerprint: p.fingerprint,
        last_exchange: last,
    })
}

// ------------------------------------------------------------------ placing

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PutInput {
    pub item: TableItem,
    /// One of our inventory items, when the line is a thing of ours.
    pub product_id: Option<String>,
    /// Why we give it under the 3-month floor or from the reserve (asked when warned).
    pub reason: Option<String>,
}

/// Refused to place: a lock (never), or a warning that needs a reason.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PutRefusal {
    Locked { text: String },
    Warning { warnings: Vec<String> },
    Invalid { text: String },
}

impl std::fmt::Display for PutRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PutRefusal::Locked { text } | PutRefusal::Invalid { text } => write!(f, "{text}"),
            PutRefusal::Warning { warnings } => write!(f, "{} Give a reason to go ahead.", warnings.join(" ")),
        }
    }
}

fn catalog_notes(conn: &Connection, catalog_item_id: Option<&str>) -> CResult<Vec<String>> {
    let Some(id) = catalog_item_id else { return Ok(vec![]) };
    let extra: Option<String> = conn.query_row("SELECT extra FROM catalog_item WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    let extra: serde_json::Map<String, serde_json::Value> = extra.and_then(|e| serde_json::from_str(&e).ok()).unwrap_or_default();
    let mut out = vec![];
    for (k, v) in extra {
        let key = k.to_lowercase();
        let Some(text) = v.as_str().map(str::trim).filter(|t| !t.is_empty()) else { continue };
        if text.to_lowercase().starts_with("none") {
            continue;
        }
        if ["caution", "avoid for", "warning", "safety", "child", "storage"].iter().any(|w| key.contains(w)) {
            out.push(format!("{k}: {text}"));
        }
    }
    Ok(out)
}

/// The warnings for giving `qty` of a product: under the 3-month floor, or into the 10% reserve.
pub fn floor_warnings(conn: &Connection, product_id: &str, qty: f64, kind: &str, today: &str) -> CResult<Vec<String>> {
    let f = facts(conn, product_id)?;
    let on = inventory::on_hand(conn, product_id)?;
    let mut w = vec![];
    if qty > on + 1e-9 {
        w.push(format!("You have {} {} of {} on hand.", table::trim_num(on), f.unit, f.name));
        return Ok(w);
    }
    // A loan comes back; only gifts are measured against the floor.
    if kind != "good" {
        return Ok(w);
    }
    let gv = givable(conn, today)?;
    let free = gv.free.get(product_id).copied().unwrap_or(0.0);
    let res = gv.reserve.get(product_id).copied().unwrap_or(0.0);
    if qty > free + res + 1e-9 {
        w.push(format!(
            "Giving {} {} of {} takes the household below its 3-month supply (the prudence floor): {} can be given without going under it.",
            table::trim_num(qty),
            f.unit,
            f.name,
            table::trim_num(free + res)
        ));
    } else if qty > free + 1e-9 {
        w.push(format!("Giving {} {} of {} dips into the 10% giving reserve.", table::trim_num(qty), f.unit, f.name));
    }
    Ok(w)
}

/// Check one line before it goes on the table; fill in what the receiver should know.
pub fn place(conn: &Connection, input: &PutInput, today: &str) -> Result<(TableItem, Private), PutRefusal> {
    let e = |x: super::super::inventory::InvError| PutRefusal::Invalid { text: x.to_string() };
    let mut item = table::check_item(&input.item).map_err(|t| PutRefusal::Invalid { text: t })?;
    // A lesson is a skill, never goods, from whichever screen it came (hand-test 2026-11-30).
    if item.kind == "good" && input.product_id.is_none() && is_lesson(&item.what) {
        item.kind = "skill".into();
        item.quantity = None;
        item.unit = None;
    }
    let mut private = Private::default();
    // A request for something of theirs: only the words cross (the plant rules still apply).
    if item.requested {
        if let Some(l) = lock_of_name(conn, &item.what).map_err(e)? {
            return Err(PutRefusal::Locked { text: l });
        }
        return Ok((item, private));
    }
    // Teaching is offered only from a skill someone here holds, at least practiced (author, 2026-11-30).
    if item.kind == "skill" {
        let ours = share::skills(conn, true).map_err(|x| PutRefusal::Invalid { text: x.to_string() })?;
        let words = item.what.to_lowercase();
        if !ours.iter().any(|s| words.contains(&s.skill.to_lowercase())) {
            return Err(PutRefusal::Invalid {
                text: if ours.is_empty() {
                    "No one in this household has a skill recorded at \"practiced\" or better yet. Add it on the person's page (Household), then teach it here.".into()
                } else {
                    format!("Choose one of this household's skills to teach: {}.", ours.iter().map(|s| s.skill.as_str()).collect::<Vec<_>>().join(", "))
                },
            });
        }
    }
    match &input.product_id {
        Some(pid) => {
            let f = facts(conn, pid).map_err(e)?;
            if f.code == 5 && !firearms_allowed(conn).map_err(e)? {
                return Err(PutRefusal::Locked { text: "Firearms and ammunition are off at the Table. The heads of the household can turn them on in Settings.".into() });
            }
            if let Some(l) = lock_of(conn, &f, pid).map_err(e)? {
                return Err(PutRefusal::Locked { text: l });
            }
            if !matches!(item.kind.as_str(), "good" | "loan") {
                return Err(PutRefusal::Invalid { text: "An item from the inventory is given or lent.".into() });
            }
            let qty = item.quantity.unwrap_or(1.0);
            let warnings = floor_warnings(conn, pid, qty, &item.kind, today).map_err(e)?;
            let reason = input.reason.as_deref().map(str::trim).filter(|r| !r.is_empty());
            if warnings.iter().any(|w| w.starts_with("You have")) {
                return Err(PutRefusal::Invalid { text: warnings.join(" ") });
            }
            if !warnings.is_empty() && reason.is_none() {
                return Err(PutRefusal::Warning { warnings });
            }
            // What the receiver should know (never where it is kept or how much is left).
            let mut notes: Vec<String> = vec![];
            let expires: Option<String> = conn
                .query_row(
                    "SELECT MIN(expires_on) FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 1e-9 AND expires_on IS NOT NULL",
                    [pid],
                    |r| r.get(0),
                )
                .map_err(|x| e(x.into()))?;
            if let Some(x) = &expires {
                notes.push(format!("Good through {x}."));
            }
            if let Some(g) = safety::gates_for(conn, f.catalog_item_id.as_deref(), Some(pid), Some(&f.name)).map_err(|x| e(x.into()))? {
                if let Some(l) = g.look_alike {
                    notes.push(format!("Look-alike warning: {l}"));
                }
            }
            notes.extend(catalog_notes(conn, f.catalog_item_id.as_deref()).map_err(e)?);
            if f.code == 5 {
                notes.push(FIREARMS_NOTICE.into());
            }
            item.quantity = Some(qty);
            if item.unit.as_deref().unwrap_or("").is_empty() {
                item.unit = Some(f.unit.clone());
            }
            item.category_code = Some(f.code);
            item.subcategory = f.sub.clone();
            item.expires_on = expires;
            let typed = item.details.take().filter(|d| !d.trim().is_empty());
            notes.extend(typed);
            item.details = (!notes.is_empty()).then(|| notes.join(" "));
            private.product_id = Some(pid.clone());
            private.floor_reason = if warnings.is_empty() { None } else { reason.map(String::from) };
        }
        None => {
            if let Some(l) = lock_of_name(conn, &item.what).map_err(e)? {
                return Err(PutRefusal::Locked { text: l });
            }
        }
    }
    Ok((item, private))
}

// ------------------------------------------------------------------ impact preview

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLine {
    pub lifeline: String,
    /// Likely day it first fails (None: it holds past the end of the run).
    pub before: Option<i64>,
    pub after: Option<i64>,
    /// "ok", "low" or "out", as the status cues.
    pub cue: String,
    pub text: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub scenario: String,
    pub scenario_id: String,
    pub duration: String,
    pub days: i64,
    pub lines: Vec<PreviewLine>,
    /// One line for the emergency view.
    pub summary: String,
}

/// The scenario last run in Test Run, otherwise the most likely (the household's first).
pub fn preview_scenario(conn: &Connection) -> CResult<(String, String)> {
    if let Some(r) = crate::testrun::saved(conn)?.into_iter().next() {
        return Ok((r.scenario, r.duration));
    }
    let first = crate::testrun::scenario_list(conn)?.into_iter().next().ok_or_else(|| bad("No scenarios."))?;
    Ok((first.id, "likely".into()))
}

/// Before and after: our gifts and loans taken from stock in a savepoint that is then rolled back.
pub fn preview(conn: &Connection, take: &[(String, f64)], today: &str) -> CResult<Preview> {
    let (scenario, duration) = preview_scenario(conn)?;
    let before = crate::testrun::compute(conn, &scenario, &duration, today)?;
    let after = {
        let sp = db::Atomic::begin(conn)?;
        for (pid, q) in take {
            let on = inventory::on_hand(&sp, pid)?;
            let q = q.min(on);
            if q > 1e-9 {
                inventory::reduce(&sp, pid, q, "donated", today, None, Some("Table preview (never saved)"))?;
            }
        }
        let r = crate::testrun::compute(&sp, &scenario, &duration, today);
        drop(sp); // rolled back: nothing was saved
        r?
    };
    let days = before.duration_days;
    let mut lines = vec![];
    for b in &before.lifelines {
        let a = after.lifelines.iter().find(|a| a.id == b.id);
        let a_day = a.and_then(|a| a.fail_day);
        if !b.measured || a_day == b.fail_day {
            continue;
        }
        let say = |d: Option<i64>| d.map(|d| format!("day {d}")).unwrap_or_else(|| format!("holds all {days} days"));
        let cue = match a_day {
            None => "ok",
            Some(d) if d >= days => "ok",
            Some(d) if d * 2 >= days => "low",
            _ => "out",
        };
        let tail = match cue {
            "ok" => "Still holds for the whole run.",
            "low" => "Runs short before the end.",
            _ => "Fails early.",
        };
        lines.push(PreviewLine { lifeline: b.name.clone(), before: b.fail_day, after: a_day, cue: cue.into(), text: format!("{}: {} → {}. {tail}", b.name, say(b.fail_day), say(a_day)) });
    }
    let summary = if lines.is_empty() {
        format!("{} ({}): no change.", before.scenario.name, before.duration_label)
    } else {
        format!("{} ({}): {}", before.scenario.name, before.duration_label, lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join(" "))
    };
    Ok(Preview { scenario: before.scenario.name.clone(), scenario_id: scenario, duration: before.duration_label.clone(), days, lines, summary })
}

/// Our lines that would leave stock, from what is on the table now.
pub fn takes(view: &TableView, private: &HashMap<String, Private>) -> Vec<(String, f64)> {
    view.ours
        .iter()
        .filter(|p| p.handed_on.is_none())
        .filter_map(|p| private.get(&p.item.id).and_then(|x| x.product_id.clone()).map(|pid| (pid, p.item.quantity.unwrap_or(1.0))))
        .collect()
}

// ------------------------------------------------------------------ the record

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LineView {
    pub id: String,
    pub giver: String,
    pub kind: String,
    pub what: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub due: Option<String>,
    pub details: Option<String>,
    pub category_code: Option<i64>,
    pub subcategory: Option<String>,
    pub expires_on: Option<String>,
    pub product_id: Option<String>,
    pub floor_reason: Option<String>,
    pub handed_on: Option<String>,
    pub arrived_on: Option<String>,
    pub added_product_id: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeView {
    pub id: String,
    pub peer_id: String,
    pub peer: String,
    pub status: String,
    pub on_date: String,
    pub number: String,
    pub our_by: String,
    pub their_by: String,
    pub notes: Option<String>,
    pub review_note: Option<String>,
    pub cancel_reason: Option<String>,
    pub completed_on: Option<String>,
    pub lines: Vec<LineView>,
    pub history: Vec<String>,
}

fn aid_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "good" => Some("gift"),
        "loan" => Some("loan"),
        "service" => Some("help"),
        "skill" => Some("practice"),
        _ => None,
    }
}

fn words(i: &TableItem) -> String {
    match (i.quantity, i.unit.as_deref()) {
        (Some(q), Some(u)) if !u.is_empty() => format!("{} {u} {}", table::trim_num(q), i.what),
        (Some(q), _) => format!("{} {}", table::trim_num(q), i.what),
        _ => i.what.clone(),
    }
}

/// Save the exchange both households just agreed. The same id on both computers.
pub fn save_agreed(conn: &Connection, view: &TableView, private: &HashMap<String, Private>, their_seal: &str) -> CResult<String> {
    let a = view.agreed.as_ref().ok_or_else(|| bad("Nothing has been agreed yet."))?;
    let id = a.digest[..32].to_string();
    let exists: i64 = conn.query_row("SELECT COUNT(*) FROM exchange WHERE id = ?1", [&id], |r| r.get(0))?;
    if exists > 0 {
        return Ok(id);
    }
    let record = table::record_of(&view.me_id, &view.peer_id, &view.ours, &view.theirs);
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO exchange (id, peer_id, status, on_date, number, digest, our_by, their_by, their_seal, record, created_at, modified_at)
         VALUES (?1, ?2, 'agreed', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![id, view.peer_id, a.on, a.number, a.digest, a.our_by, a.their_by, their_seal, serde_json::to_string(&record).expect("json"), now],
    )?;
    let lines = view.ours.iter().map(|p| ("ours", p)).chain(view.theirs.iter().map(|p| ("theirs", p)));
    for (pos, (giver, p)) in lines.enumerate() {
        let i = &p.item;
        let x = if giver == "ours" { private.get(&i.id).cloned().unwrap_or_default() } else { Private::default() };
        tx.execute(
            "INSERT INTO exchange_line (id, exchange_id, giver, kind, what, quantity, unit, due, details, category_code, subcategory, expires_on,
                                        product_id, floor_reason, handed_on, position)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![i.id, id, giver, i.kind, i.what, i.quantity, i.unit, i.due, i.details, i.category_code, i.subcategory, i.expires_on, x.product_id, x.floor_reason, p.handed_on, pos as i64],
        )?;
    }
    for h in &view.history {
        let (at, text) = h.split_once(' ').unwrap_or((&now, h));
        tx.execute("INSERT INTO exchange_history (id, exchange_id, at, text) VALUES (?1, ?2, ?3, ?4)", params![new_id(), id, at, text])?;
    }
    // Gifts under the floor stay on the compassion budget's record, with the reason.
    for p in &view.ours {
        if let Some(r) = private.get(&p.item.id).and_then(|x| x.floor_reason.clone()) {
            db::log_change(&tx, "exchange", Some(&id), "floor", &format!("Gave {} to {} below the 3-month floor: {r}", words(&p.item), view.peer))?;
        }
    }
    tx.commit()?;
    db::log_change(conn, "exchange", Some(&id), "agreed", &format!("Exchange with {} agreed ({})", view.peer, a.number))?;
    Ok(id)
}

fn line(conn: &Connection, line_id: &str) -> CResult<(String, String, LineView)> {
    let all = |r: &rusqlite::Row| -> rusqlite::Result<(String, String, LineView)> {
        Ok((
            r.get(0)?,
            r.get(1)?,
            LineView {
                id: r.get(2)?,
                giver: r.get(3)?,
                kind: r.get(4)?,
                what: r.get(5)?,
                quantity: r.get(6)?,
                unit: r.get(7)?,
                due: r.get(8)?,
                details: r.get(9)?,
                category_code: r.get(10)?,
                subcategory: r.get(11)?,
                expires_on: r.get(12)?,
                product_id: r.get(13)?,
                floor_reason: r.get(14)?,
                handed_on: r.get(15)?,
                arrived_on: r.get(16)?,
                added_product_id: r.get(17)?,
            },
        ))
    };
    conn.query_row(
        "SELECT e.id, e.peer_id, l.id, l.giver, l.kind, l.what, l.quantity, l.unit, l.due, l.details, l.category_code, l.subcategory, l.expires_on,
                l.product_id, l.floor_reason, l.handed_on, l.arrived_on, l.added_product_id
         FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id WHERE l.id = ?1",
        [line_id],
        all,
    )
    .optional()?
    .ok_or_else(|| bad("That line of the exchange no longer exists."))
}

fn history(conn: &Connection, exchange_id: &str, text: &str) -> CResult<()> {
    conn.execute("INSERT INTO exchange_history (id, exchange_id, at, text) VALUES (?1, ?2, ?3, ?4)", params![new_id(), exchange_id, now_iso(), text])?;
    Ok(())
}

/// Completed when every line is handed over.
fn settle(conn: &Connection, exchange_id: &str, today: &str) -> CResult<()> {
    let left: i64 = conn.query_row("SELECT COUNT(*) FROM exchange_line WHERE exchange_id = ?1 AND handed_on IS NULL", [exchange_id], |r| r.get(0))?;
    if left == 0 {
        let n = conn.execute(
            "UPDATE exchange SET status = 'completed', completed_on = ?2, modified_at = ?3 WHERE id = ?1 AND status = 'agreed'",
            params![exchange_id, today, now_iso()],
        )?;
        if n > 0 {
            history(conn, exchange_id, "Completed: everything was handed over.")?;
        }
    }
    Ok(())
}

/// We hand over one of our lines: stock leaves now, and the ledger entry is written with the line's id.
pub fn hand_over(conn: &Connection, line_id: &str, on: &str, today: &str) -> CResult<()> {
    parse_date(on)?;
    let (ex, peer, l) = line(conn, line_id)?;
    if l.giver != "ours" {
        return Err(bad("The household that gives it marks it handed over."));
    }
    let status: String = conn.query_row("SELECT status FROM exchange WHERE id = ?1", [&ex], |r| r.get(0))?;
    if status == "cancelled" {
        return Err(bad("This exchange was cancelled."));
    }
    if l.handed_on.is_some() {
        return Ok(());
    }
    let tx = db::Atomic::begin(conn)?;
    if let Some(kind) = aid_kind(&l.kind) {
        let exists: i64 = tx.query_row("SELECT COUNT(*) FROM aid_entry WHERE id = ?1", [line_id], |r| r.get(0))?;
        if exists == 0 {
            let item = TableItem { id: l.id.clone(), kind: l.kind.clone(), what: l.what.clone(), quantity: l.quantity, unit: l.unit.clone(), ..Default::default() };
            ledger::add_with_id(
                &tx,
                &ledger::AidInput {
                    peer_id: peer.clone(),
                    direction: "given".into(),
                    kind: kind.into(),
                    what: words(&item),
                    for_whom: None,
                    on_date: on.into(),
                    return_due: if l.kind == "loan" { l.due.clone() } else { None },
                    product_id: l.product_id.clone(),
                    quantity: l.quantity,
                },
                line_id,
            )?;
        }
    }
    tx.execute("UPDATE exchange_line SET handed_on = ?2 WHERE id = ?1", params![line_id, on])?;
    history(&tx, &ex, &format!("You handed over {}.", l.what))?;
    settle(&tx, &ex, today)?;
    tx.commit()?;
    Ok(())
}

/// They handed one of their lines to us (at the table): the same ledger entry, written as theirs.
pub fn handed_by_them(conn: &Connection, line_id: &str, on: &str, today: &str) -> CResult<()> {
    parse_date(on)?;
    let (ex, peer, l) = line(conn, line_id)?;
    if l.giver != "theirs" || l.handed_on.is_some() {
        return Ok(());
    }
    let tx = db::Atomic::begin(conn)?;
    if let Some(kind) = aid_kind(&l.kind) {
        let item = TableItem { id: l.id.clone(), kind: l.kind.clone(), what: l.what.clone(), quantity: l.quantity, unit: l.unit.clone(), ..Default::default() };
        ledger::add_theirs(&tx, line_id, &peer, kind, &words(&item), on, if l.kind == "loan" { l.due.as_deref() } else { None }, l.quantity)?;
    }
    tx.execute("UPDATE exchange_line SET handed_on = ?2 WHERE id = ?1", params![line_id, on])?;
    let name: String = tx.query_row("SELECT name FROM community_peer WHERE id = ?1", [&peer], |r| r.get(0))?;
    history(&tx, &ex, &format!("{name} handed over {}.", l.what))?;
    settle(&tx, &ex, today)?;
    tx.commit()?;
    Ok(())
}

/// Lines of theirs handed over while apart arrive through the ledger (the next swap of news):
/// the ledger entry has the line's id.
fn catch_up(conn: &Connection, today: &str) -> CResult<()> {
    let open: Vec<(String, String, String)> = conn
        .prepare(
            "SELECT l.id, l.exchange_id, a.on_date FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id
             JOIN aid_entry a ON a.id = l.id AND a.deleted = 0
             WHERE l.handed_on IS NULL AND e.status = 'agreed'",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, ex, on) in open {
        conn.execute("UPDATE exchange_line SET handed_on = ?2 WHERE id = ?1", params![id, on])?;
        settle(conn, &ex, today)?;
    }
    Ok(())
}

/// The table was reopened before anything changed hands: the agreed record is withdrawn
/// (removed, not cancelled: nothing happened under it). Refused once anything was handed over.
pub fn withdraw(conn: &Connection, id: &str) -> CResult<()> {
    let handed: i64 = conn.query_row("SELECT COUNT(*) FROM exchange_line WHERE exchange_id = ?1 AND kind != 'info' AND handed_on IS NOT NULL", [id], |r| r.get(0))?;
    if handed > 0 {
        return Err(bad("Something was already handed over under this agreement: cancel it with a reason instead."));
    }
    let tx = db::Atomic::begin(conn)?;
    tx.execute("DELETE FROM aid_entry WHERE id IN (SELECT id FROM exchange_line WHERE exchange_id = ?1)", [id])?;
    tx.execute("DELETE FROM exchange WHERE id = ?1", [id])?;
    db::log_change(&tx, "exchange", Some(id), "withdrawn", "Agreement withdrawn: the table was reopened to change something before anything was handed over")?;
    tx.commit()?;
    Ok(())
}

/// Cancel before everything is handed over, with a reason. The record stays in history.
pub fn cancel(conn: &Connection, id: &str, reason: &str) -> CResult<()> {
    let r = reason.trim();
    if r.is_empty() {
        return Err(bad("Say why it is cancelled."));
    }
    let n = conn.execute(
        "UPDATE exchange SET status = 'cancelled', cancel_reason = ?2, modified_at = ?3 WHERE id = ?1 AND status = 'agreed'",
        params![id, r, now_iso()],
    )?;
    if n == 0 {
        return Err(bad("Only an agreed exchange that is not yet completed can be cancelled."));
    }
    history(conn, id, &format!("Cancelled: {r}"))?;
    Ok(())
}

pub fn set_notes(conn: &Connection, id: &str, notes: Option<&str>, review: Option<&str>) -> CResult<()> {
    let clean = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    conn.execute(
        "UPDATE exchange SET notes = COALESCE(?2, notes), review_note = COALESCE(?3, review_note), modified_at = ?4 WHERE id = ?1",
        params![id, clean(notes), clean(review), now_iso()],
    )?;
    Ok(())
}

/// The receiver: it arrived. The ledger's "arrived" too, so the giver sees it after the next swap.
pub fn arrived(conn: &Connection, line_id: &str, on: &str) -> CResult<()> {
    parse_date(on)?;
    let (ex, _, l) = line(conn, line_id)?;
    if l.giver != "theirs" {
        return Err(bad("The household that receives it marks it arrived."));
    }
    conn.execute("UPDATE exchange_line SET arrived_on = ?2 WHERE id = ?1", params![line_id, on])?;
    if conn.query_row("SELECT COUNT(*) FROM aid_entry WHERE id = ?1", [line_id], |r| r.get::<_, i64>(0))? > 0 {
        ledger::arrived(conn, line_id, on)?;
    }
    history(conn, &ex, &format!("{} arrived.", l.what))?;
    Ok(())
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AddInput {
    pub line_id: String,
    pub name: String,
    pub quantity: f64,
    pub unit: Option<String>,
    pub expires_on: Option<String>,
    /// Chosen at home: locations never cross.
    pub location_id: Option<String>,
    pub on: String,
}

/// "Add to our inventory?": a quick-saved item, finished later like any quick save.
pub fn add_to_inventory(conn: &Connection, a: &AddInput) -> CResult<String> {
    let (ex, peer, l) = line(conn, &a.line_id)?;
    if l.giver != "theirs" || !matches!(l.kind.as_str(), "good" | "loan") {
        return Err(bad("Only goods or loans that came to us can be added to the inventory."));
    }
    if let Some(p) = &l.added_product_id {
        return Ok(p.clone());
    }
    let code = l.category_code.unwrap_or(8);
    let (cat, sub): (String, Option<String>) = conn.query_row(
        "SELECT c.id, (SELECT s.id FROM subcategory s WHERE s.category_id = c.id AND s.name = ?2) FROM category c WHERE c.code = ?1",
        params![code, l.subcategory],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let name = if a.name.trim().is_empty() { l.what.clone() } else { a.name.trim().to_string() };
    let peer_name: String = conn.query_row("SELECT name FROM community_peer WHERE id = ?1", [&peer], |r| r.get(0))?;
    let product = inventory::ProductInput {
        name,
        category_id: cat,
        subcategory_id: sub,
        unit: a.unit.clone().or(l.unit.clone()),
        notes: Some(format!("From {peer_name} at the Table{}.", if l.kind == "loan" { " (on loan to us)" } else { "" })),
        incomplete: true,
        ..Default::default()
    };
    let lot = inventory::LotInput { quantity: a.quantity, acquired_on: a.on.clone(), expires_on: a.expires_on.clone().or(l.expires_on.clone()), ..Default::default() };
    let splits = vec![inventory::Split { location_id: a.location_id.clone(), quantity: a.quantity }];
    let pid = inventory::create_entry(conn, &product, Some(&lot), &splits)?;
    conn.execute("UPDATE exchange_line SET added_product_id = ?2, arrived_on = COALESCE(arrived_on, ?3) WHERE id = ?1", params![a.line_id, pid, a.on])?;
    history(conn, &ex, &format!("{} added to our inventory.", l.what))?;
    Ok(pid)
}

fn lines_of(conn: &Connection, exchange_id: &str) -> CResult<Vec<LineView>> {
    let ids: Vec<String> = conn.prepare("SELECT id FROM exchange_line WHERE exchange_id = ?1 ORDER BY position")?.query_map([exchange_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    ids.iter().map(|i| line(conn, i).map(|x| x.2)).collect()
}

pub fn list(conn: &Connection, peer: Option<&str>, today: &str) -> CResult<Vec<ExchangeView>> {
    catch_up(conn, today)?;
    let rows: Vec<String> = conn
        .prepare("SELECT id FROM exchange WHERE (?1 IS NULL OR peer_id = ?1) ORDER BY on_date DESC, created_at DESC")?
        .query_map(params![peer], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    rows.iter().map(|id| get_inner(conn, id)).collect()
}

pub fn get(conn: &Connection, id: &str, today: &str) -> CResult<ExchangeView> {
    catch_up(conn, today)?;
    get_inner(conn, id)
}

fn get_inner(conn: &Connection, id: &str) -> CResult<ExchangeView> {
    let mut v = conn
        .query_row(
            "SELECT e.id, e.peer_id, p.name, e.status, e.on_date, e.number, e.our_by, e.their_by, e.notes, e.review_note, e.cancel_reason, e.completed_on
             FROM exchange e JOIN community_peer p ON p.id = e.peer_id WHERE e.id = ?1",
            [id],
            |r| {
                Ok(ExchangeView {
                    id: r.get(0)?,
                    peer_id: r.get(1)?,
                    peer: r.get(2)?,
                    status: r.get(3)?,
                    on_date: r.get(4)?,
                    number: r.get(5)?,
                    our_by: r.get(6)?,
                    their_by: r.get(7)?,
                    notes: r.get(8)?,
                    review_note: r.get(9)?,
                    cancel_reason: r.get(10)?,
                    completed_on: r.get(11)?,
                    lines: vec![],
                    history: vec![],
                })
            },
        )
        .optional()?
        .ok_or_else(|| bad("That exchange no longer exists."))?;
    v.lines = lines_of(conn, id)?;
    v.history = conn
        .prepare("SELECT at, text FROM exchange_history WHERE exchange_id = ?1 ORDER BY at, rowid")?
        .query_map([id], |r| Ok(format!("{}  {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Reminders for lines still to happen: work or a lesson with a date, within a week or past.
pub fn due_lines(conn: &Connection, today: &str, within_days: i64) -> CResult<Vec<(String, String, String, String)>> {
    let t = parse_date(today)?;
    let until = (t + time::Duration::days(within_days)).to_string();
    let rows = conn
        .prepare(
            "SELECT l.id, p.name, l.what, l.due, l.giver FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id
             JOIN community_peer p ON p.id = e.peer_id
             WHERE e.status = 'agreed' AND l.handed_on IS NULL AND l.kind IN ('skill', 'service') AND l.due IS NOT NULL AND l.due <= ?1",
        )?
        .query_map([until], |r| {
            let (id, peer, what, due, giver): (String, String, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            let title = if giver == "ours" { format!("{what} for {peer}") } else { format!("{what} from {peer}") };
            Ok((id, title, due, giver))
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// "Save as draft": what we laid on the table goes onto our Prepare list, to resume next time.
pub fn save_draft(conn: &Connection, view: &TableView, private: &HashMap<String, Private>, today: &str) -> CResult<super::visit::Visit> {
    let v = super::visit::view(conn, &view.peer_id, today)?;
    let mut items = v.items.clone();
    let mut add = |kind: &str, p: &Placed| {
        if items.iter().any(|i| i.what == p.item.what && i.kind == kind) {
            return;
        }
        items.push(super::visit::VisitItem {
            id: None,
            kind: kind.into(),
            what: p.item.what.clone(),
            lifeline: None,
            product_id: private.get(&p.item.id).and_then(|x| x.product_id.clone()),
            quantity: p.item.quantity,
            // Saved with its kind, so it goes back on the table as the same kind of thing.
            table_kind: Some(p.item.kind.clone()),
            on_hand: None,
            unit: None,
        });
    };
    for p in view.ours.iter().filter(|p| p.placed_by == "ours") {
        add("bring", p);
    }
    for p in view.theirs.iter().filter(|p| p.placed_by == "ours") {
        add("ask", p);
    }
    super::visit::save_draft(conn, &view.peer_id, &items, &v.notes, today)
}

/// The Table opens only with a household paired in person (not revoked). Returns its name.
pub fn can_open(conn: &Connection, peer: &str) -> CResult<String> {
    conn.query_row("SELECT name FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [peer], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("The Table is only for a household you have met and paired with in person. Meet them first."))
}

// ------------------------------------------------------------ Seal and part (author, 2026-11-30)
//
//  Seal and part ─► seal_plan(): what is handed over TODAY and what is OWED LATER, shown to both
//                   households before the window closes ("the terms of the arrangement")
//               ─► seal(): today's lines handed over in one step: our stock leaves (a loan until it
//                   is returned), theirs arrive and go into the inventory at "Just received"
//  Inventory › Just received ─► received() / put_away(): each one checked, named, dated and put
//                   in its place; the "!" window reminds until it is done
//  Records › Exchanges ─► the receipt, and only what is owed later

/// Where goods from the Table wait until someone puts them away (created the first time).
pub const JUST_RECEIVED: &str = "Just received (to put away)";

/// Handed over at the table today, or owed later. A good with a later date waits for that day;
/// a loan is handed over now and comes back later; work and lessons are always done later.
pub fn is_today(l: &LineView, today: &str) -> bool {
    match l.kind.as_str() {
        "good" => l.due.as_deref().is_none_or(|d| d <= today),
        "loan" | "info" => true,
        _ => false,
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SealLine {
    pub id: String,
    /// "ours" (we give it) or "theirs" (we receive it).
    pub giver: String,
    pub kind: String,
    pub what: String,
    /// In words: "Pain reliever: 1 → 0 on hand", "comes back by 2026-12-13", "on 2026-12-05".
    pub note: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SealPlan {
    pub exchange_id: String,
    pub peer: String,
    pub number: String,
    pub today: Vec<SealLine>,
    pub later: Vec<SealLine>,
}

fn line_words(l: &LineView) -> String {
    words(&TableItem { id: l.id.clone(), kind: l.kind.clone(), what: l.what.clone(), quantity: l.quantity, unit: l.unit.clone(), ..Default::default() })
}

pub fn seal_plan(conn: &Connection, exchange_id: &str, today: &str) -> CResult<SealPlan> {
    let e = get_inner(conn, exchange_id)?;
    let (mut now, mut later) = (vec![], vec![]);
    for l in e.lines.iter().filter(|l| l.kind != "info") {
        let what = line_words(l);
        let mine = l.giver == "ours";
        if is_today(l, today) && l.handed_on.is_none() {
            let note = match (&l.product_id, l.quantity) {
                (Some(p), q) if mine => {
                    let have = inventory::on_hand(conn, p)?;
                    let after = (have - q.unwrap_or(1.0)).max(0.0);
                    format!("{} → {} on hand{}", table::trim_num(have), table::trim_num(after), if l.kind == "loan" { " while it is on loan" } else { "" })
                }
                _ if mine => "not from the inventory".into(),
                _ => format!("goes into your inventory at \"{JUST_RECEIVED}\" to be put away"),
            };
            now.push(SealLine { id: l.id.clone(), giver: l.giver.clone(), kind: l.kind.clone(), what: what.clone(), note });
        }
        let owed = match l.kind.as_str() {
            "loan" => l.due.as_ref().map(|d| if mine { format!("comes back to you by {d}") } else { format!("you return it by {d}") }),
            _ if l.handed_on.is_some() || is_today(l, today) => None,
            _ => {
                let when = match &l.due {
                    Some(d) => format!("on {d}"),
                    None => "date to agree".into(),
                };
                // Where it goes after sealing (author, 2026-11-30).
                Some(match (mine, l.kind.as_str()) {
                    (false, "skill") => format!("{when}; it goes on your Goals (choose who will learn there)"),
                    (true, "skill") => format!("{when}; it goes on your Goals as a lesson to give"),
                    (false, "service") => format!("{when}; it goes on your Tasks"),
                    _ => when,
                })
            }
        };
        if let Some(note) = owed {
            later.push(SealLine { id: l.id.clone(), giver: l.giver.clone(), kind: l.kind.clone(), what, note });
        }
    }
    Ok(SealPlan { exchange_id: e.id, peer: e.peer, number: e.number, today: now, later })
}

/// The place "Just received", made the first time something arrives.
fn just_received(conn: &Connection) -> CResult<String> {
    if let Some(id) = conn
        .query_row("SELECT id FROM location WHERE name = ?1 AND parent_id IS NULL AND deleted = 0", [JUST_RECEIVED], |r| r.get::<_, String>(0))
        .optional()?
    {
        return Ok(id);
    }
    Ok(inventory::create_location(conn, None, JUST_RECEIVED, "place")?)
}

/// Seal and part: every line for today handed over at once. Returns our lines handed over, so the
/// other computer can be told (it marks them on its own side as well when it seals).
pub fn seal(conn: &Connection, exchange_id: &str, today: &str, add_received: bool) -> CResult<Vec<String>> {
    let e = get_inner(conn, exchange_id)?;
    if e.status == "cancelled" {
        return Err(bad("This exchange was cancelled."));
    }
    let tx = db::Atomic::begin(conn)?;
    let mut ours = vec![];
    for l in e.lines.iter().filter(|l| is_today(l, today) && l.kind != "info") {
        if l.giver == "ours" {
            if l.handed_on.is_none() {
                hand_over(&tx, &l.id, today, today)?;
                ours.push(l.id.clone());
            }
        } else {
            handed_by_them(&tx, &l.id, today, today)?;
            if l.arrived_on.is_none() {
                arrived(&tx, &l.id, today)?;
            }
            if add_received && matches!(l.kind.as_str(), "good" | "loan") && l.added_product_id.is_none() {
                let place = just_received(&tx)?;
                add_to_inventory(
                    &tx,
                    &AddInput { line_id: l.id.clone(), name: l.what.clone(), quantity: l.quantity.unwrap_or(1.0), unit: l.unit.clone(), expires_on: None, location_id: Some(place), on: today.into() },
                )?;
            }
        }
    }
    // Lessons and work become Goals and Tasks (author, 2026-11-30).
    follow_up(&tx, &e, today)?;
    // What was on our Prepare list for them and is now agreed comes off the list, so it does not
    // come up again next visit (author, 2026-11-30). What is owed later is tracked in Records.
    for l in &e.lines {
        tx.execute("DELETE FROM community_visit_item WHERE peer_id = ?1 AND kind != 'talk' AND what = ?2", params![e.peer_id, l.what])?;
    }
    history(&tx, exchange_id, "Sealed and parted: today's lines handed over.")?;
    tx.commit()?;
    Ok(ours)
}

// ------------------------------------------------------------ Lessons and work after the Table
//
//  sealed ─► a lesson we receive ─► Goal "Have Tony Testy (Jones) teach you canning" (who learns: chosen
//                                    later on the goal) ─► marked done ─► the skill is added at Novice to
//                                    each person on the goal, and the lesson is marked received
//        ─► a lesson we give ───► Goal "Teach canning to Miller" (for the teacher, if named) ─► done ─►
//                                    handed over (the ledger entry is written)
//        ─► work done for us ───► Task "Tony Testy (Jones) helps with: split firewood" ─► done ─► received

/// Words that name a lesson: "Teach canning", "Teaching a skill".
pub fn is_lesson(what: &str) -> bool {
    let w = what.trim().to_lowercase();
    w.starts_with("teach ") || w.starts_with("teaching ") || w == "teaching" || w.starts_with("lesson")
}

/// "Teach canning" → "Canning".
pub fn skill_of(what: &str) -> String {
    let w = what.trim();
    let rest = ["teaching ", "teach "].iter().find_map(|p| w.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &w[p.len()..])).unwrap_or(w).trim();
    let mut c = rest.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// "Taught by Tony Testy." / "Done by Tony Testy." at the start of a line's details → "Tony Testy".
pub fn who_of(details: Option<&str>) -> Option<String> {
    let d = details?.trim();
    ["Taught by ", "Done by "].iter().find_map(|p| d.strip_prefix(p)).map(|r| r.split('.').next().unwrap_or("").trim().to_string()).filter(|n| !n.is_empty())
}

fn follow_up(conn: &Connection, e: &ExchangeView, today: &str) -> CResult<()> {
    let soon = (parse_date(today)? + time::Duration::days(30)).to_string();
    let to_inv = |x: crate::inventory::InvError| bad(&x.to_string());
    for l in &e.lines {
        let by = who_of(l.details.as_deref());
        let when = l.due.clone().unwrap_or_else(|| soon.clone());
        match (l.giver.as_str(), l.kind.as_str()) {
            ("theirs", "skill") => {
                let key = format!("table-learn:{}", l.id);
                let skill = skill_of(&l.what);
                let teacher = by.map(|b| format!("{b} ({})", e.peer)).unwrap_or_else(|| e.peer.clone());
                // Already working toward it? The lesson counts toward that goal (author, 2026-11-30).
                let existing: Option<(String, Option<String>)> = conn
                    .query_row(
                        "SELECT id, notes FROM goal WHERE deleted = 0 AND status = 'active' AND instr(lower(title), lower(?1)) > 0
                           AND lower(title) NOT LIKE 'teach %' AND COALESCE(source_key, '') != ?2 ORDER BY created_at LIMIT 1",
                        params![skill, key],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((gid, notes)) = existing {
                    let add = format!(
                        "{teacher} will teach {} ({}{}), agreed at the Table ({}). When it happens, press Lesson received (Village › Records › Exchanges): it counts toward this goal.",
                        skill.to_lowercase(),
                        e.on_date,
                        l.due.as_ref().map(|d| format!(", for {d}")).unwrap_or_default(),
                        e.number
                    );
                    if !notes.as_deref().unwrap_or("").contains(&add) {
                        let n = match notes.filter(|n| !n.trim().is_empty()) {
                            Some(n) => format!("{n}\n{add}"),
                            None => add,
                        };
                        conn.execute("UPDATE goal SET notes = ?2, modified_at = ?3 WHERE id = ?1", params![gid, n, now_iso()])?;
                    }
                    conn.execute("UPDATE exchange_line SET goal_id = ?2 WHERE id = ?1", params![l.id, gid])?;
                    continue;
                }
                let g = crate::planning::GoalInput {
                    title: format!("Have {teacher} teach you {}", skill.to_lowercase()),
                    kind: Some("learning".into()),
                    target_date: when,
                    notes: Some(format!(
                        "Agreed at the Table with {} ({}). Add who will learn to this goal; when it is marked done, {} is added to their skills at Novice.",
                        e.peer, e.number, skill.to_lowercase()
                    )),
                    source_key: Some(key.clone()),
                    ..Default::default()
                };
                let gid = match crate::planning::active_same(conn, &g.title, Some(&key)).map_err(to_inv)? {
                    Some(id) => id,
                    None => crate::planning::save_goal(conn, None, &g, today).map_err(to_inv)?,
                };
                conn.execute("UPDATE exchange_line SET goal_id = ?2 WHERE id = ?1", params![l.id, gid])?;
            }
            ("ours", "skill") => {
                let key = format!("table-teach:{}", l.id);
                let skill = skill_of(&l.what);
                let person: Option<String> = match &by {
                    Some(n) => conn
                        .query_row("SELECT id FROM person WHERE deleted = 0 AND circle_id = ?1 AND name = ?2 LIMIT 1", params![crate::household::relations::HOUSEHOLD, n], |r| r.get(0))
                        .optional()
                        .unwrap_or(None),
                    None => None,
                };
                let g = crate::planning::GoalInput {
                    title: format!("Teach {} to {}", skill.to_lowercase(), e.peer),
                    kind: Some("skill".into()),
                    person_ids: person.into_iter().collect(),
                    target_date: when,
                    notes: Some(format!("Agreed at the Table ({}). A second household that can do it is redundancy for both. Marking it done hands the lesson over.", e.number)),
                    source_key: Some(key.clone()),
                    ..Default::default()
                };
                if crate::planning::active_same(conn, &g.title, Some(&key)).map_err(to_inv)?.is_none() {
                    crate::planning::save_goal(conn, None, &g, today).map_err(to_inv)?;
                }
            }
            ("theirs", "service") => {
                let key = format!("table-work:{}", l.id);
                let exists: i64 = conn.query_row("SELECT COUNT(*) FROM task_template WHERE source_key = ?1 AND deleted = 0", [&key], |r| r.get(0))?;
                if exists == 0 {
                    let who = by.map(|b| format!("{b} ({})", e.peer)).unwrap_or_else(|| e.peer.clone());
                    let t = crate::rhythm::tasks::TaskInput {
                        name: format!("{who} helps with: {}", l.what),
                        kind: "project".into(),
                        notes: Some(format!("Agreed at the Table ({}){}. Mark it done when the work is done.", e.number, l.due.as_ref().map(|d| format!(" for {d}")).unwrap_or_default())),
                        next_due: l.due.clone(),
                        ..Default::default()
                    };
                    let id = crate::rhythm::tasks::save_task(conn, None, &t, today).map_err(to_inv)?;
                    conn.execute("UPDATE task_template SET source_key = ?2 WHERE id = ?1", params![id, key])?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// A goal from the Table was marked done. Learning: the skill goes onto each person's profile at
/// Novice (or its "last practiced" moves up if they had it), and the lesson is marked received.
/// Teaching: the lesson is handed over. Called by planning::save_goal inside its transaction.
pub fn goal_done(conn: &Connection, source_key: &str, person_ids: &[String], today: &str) -> CResult<()> {
    if let Some(line_id) = source_key.strip_prefix("table-learn:") {
        let (ex, peer, l) = line(conn, line_id)?;
        let skill = skill_of(&l.what);
        if person_ids.is_empty() {
            return Err(bad(&format!("Add who learned {} to this goal first, so it can go on their profile.", skill.to_lowercase())));
        }
        learned(conn, &peer, &l, person_ids, today)?;
        if l.handed_on.is_none() {
            handed_by_them(conn, line_id, today, today)?;
        }
        arrived(conn, line_id, today)?;
        history(conn, &ex, &format!("{skill} learned; added to the household's skills at Novice."))?;
    } else if let Some(line_id) = source_key.strip_prefix("table-teach:") {
        hand_over(conn, line_id, today, today)?;
    }
    Ok(())
}

/// The skill goes onto each learner's profile at Novice, or its "last practiced" date moves up.
fn learned(conn: &Connection, peer: &str, l: &LineView, person_ids: &[String], today: &str) -> CResult<()> {
    let skill = skill_of(&l.what);
    {
        let peer_name: String = conn.query_row("SELECT name FROM community_peer WHERE id = ?1", [peer], |r| r.get(0))?;
        let from = who_of(l.details.as_deref()).map(|b| format!("{b} ({peer_name})")).unwrap_or(peer_name);
        for pid in person_ids {
            let had: Option<(String, i64)> = conn
                .query_row(
                    "SELECT ps.id, ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id WHERE ps.person_id = ?1 AND s.name = ?2 AND ps.deleted = 0 AND s.deleted = 0",
                    params![pid, skill],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match had {
                Some((id, _)) => {
                    conn.execute("UPDATE person_skill SET last_practiced = ?2, modified_at = ?3 WHERE id = ?1", params![id, today, now_iso()])?;
                }
                None => {
                    crate::planning::save_person_skill(
                        conn,
                        &crate::planning::PersonSkillInput {
                            person_id: pid.clone(),
                            skill: skill.clone(),
                            level: 1,
                            last_practiced: Some(today.into()),
                            notes: Some(format!("Learned from {from} at the Table.")),
                            ..Default::default()
                        },
                    )
                    .map_err(|x| bad(&x.to_string()))?;
                }
            }
        }
    }
    Ok(())
}

/// How far a lesson received moves a goal that was already under way (stopping short of done:
/// finishing it stays the household's call).
pub const LESSON_PROGRESS: f64 = 25.0;

/// "Lesson received" (the learner's household, in Records › Still owed). On a goal made for this
/// lesson it finishes the goal (the learner must be named on it); on a goal already working toward
/// the skill it adds progress and puts the skill on the goal's people at Novice.
pub fn lesson_received(conn: &Connection, line_id: &str, on: &str) -> CResult<()> {
    parse_date(on)?;
    let (ex, peer, l) = line(conn, line_id)?;
    if l.giver != "theirs" || l.kind != "skill" {
        return Err(bad("Only a lesson that comes to us is marked received here."));
    }
    if l.arrived_on.is_some() {
        return Ok(());
    }
    let goal: Option<String> = conn.query_row("SELECT goal_id FROM exchange_line WHERE id = ?1", [line_id], |r| r.get(0))?;
    let tx = db::Atomic::begin(conn)?;
    let skill = skill_of(&l.what);
    match goal.and_then(|g| {
        tx.query_row("SELECT id, title, source_key, person_ids, progress_pct, status FROM goal WHERE id = ?1 AND deleted = 0", [&g], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?, r.get::<_, f64>(4)?, r.get::<_, String>(5)?))
        })
        .optional()
        .ok()
        .flatten()
    }) {
        Some((gid, title, key, people, progress, status)) => {
            let people: Vec<String> = serde_json::from_str(&people).unwrap_or_default();
            if key.as_deref() == Some(&format!("table-learn:{line_id}")) {
                // The goal made for this lesson: finishing the lesson finishes it.
                goal_done(&tx, &format!("table-learn:{line_id}"), &people, on)?;
                tx.execute("UPDATE goal SET status = 'done', progress_pct = 100, done_on = COALESCE(done_on, ?2), modified_at = ?3 WHERE id = ?1", params![gid, on, now_iso()])?;
            } else {
                if people.is_empty() {
                    return Err(bad(&format!("Add who is learning {} to the goal \"{title}\" first, so it can go on their profile.", skill.to_lowercase())));
                }
                learned(&tx, &peer, &l, &people, on)?;
                if status == "active" {
                    let p = (progress + LESSON_PROGRESS).min(95.0).max(progress);
                    tx.execute("UPDATE goal SET progress_pct = ?2, modified_at = ?3 WHERE id = ?1", params![gid, p, now_iso()])?;
                }
                if l.handed_on.is_none() {
                    handed_by_them(&tx, line_id, on, on)?;
                }
                arrived(&tx, line_id, on)?;
                history(&tx, &ex, &format!("{skill} lesson received; it counts toward the goal \"{title}\"."))?;
            }
        }
        None => {
            if l.handed_on.is_none() {
                handed_by_them(&tx, line_id, on, on)?;
            }
            arrived(&tx, line_id, on)?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// A task from the Table was done: the work was received.
pub fn task_done(conn: &Connection, source_key: &str, on: &str) -> CResult<()> {
    if let Some(line_id) = source_key.strip_prefix("table-work:") {
        if line(conn, line_id)?.2.handed_on.is_none() {
            handed_by_them(conn, line_id, on, on)?;
        }
        arrived(conn, line_id, on)?;
    }
    Ok(())
}

// ------------------------------------------------------------ Inventory › Just received

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub line_id: String,
    pub exchange_id: String,
    pub peer: String,
    pub on_date: String,
    pub kind: String,
    /// As it was put on the table, and what the giver said of it (expiry, cautions).
    pub what: String,
    pub details: Option<String>,
    pub product_id: Option<String>,
    pub name: String,
    pub category_id: Option<String>,
    pub subcategory_id: Option<String>,
    pub quantity: f64,
    pub unit: Option<String>,
    pub expires_on: Option<String>,
}

/// What came to us from the Table and is not yet put away: not added to the inventory, or added
/// and still waiting at "Just received" or still a quick save.
pub fn received(conn: &Connection) -> CResult<Vec<Received>> {
    let place: Option<String> = conn
        .query_row("SELECT id FROM location WHERE name = ?1 AND parent_id IS NULL AND deleted = 0", [JUST_RECEIVED], |r| r.get(0))
        .optional()?;
    let rows: Vec<(String, String, String, String, String, String, Option<String>, Option<f64>, Option<String>, Option<String>, Option<String>)> = conn
        .prepare(
            "SELECT l.id, e.id, p.name, e.on_date, l.kind, l.what, l.details, l.quantity, l.unit, l.expires_on, l.added_product_id
             FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id JOIN community_peer p ON p.id = e.peer_id
             WHERE l.giver = 'theirs' AND l.kind IN ('good', 'loan') AND l.handed_on IS NOT NULL AND e.status != 'cancelled' AND l.dismissed_on IS NULL
             ORDER BY e.on_date DESC, l.position",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (line_id, exchange_id, peer, on_date, kind, what, details, qty, unit, exp, added) in rows {
        let mut r = Received { line_id, exchange_id, peer, on_date, kind, what: what.clone(), details, product_id: added.clone(), name: what, category_id: None, subcategory_id: None, quantity: qty.unwrap_or(1.0), unit, expires_on: exp };
        if let Some(pid) = &added {
            let Some((name, cat, sub, unit, incomplete)) = conn
                .query_row("SELECT name, category_id, subcategory_id, unit, incomplete FROM product WHERE id = ?1 AND deleted = 0", [pid], |x| {
                    Ok((x.get::<_, String>(0)?, x.get::<_, String>(1)?, x.get::<_, Option<String>>(2)?, x.get::<_, String>(3)?, x.get::<_, i64>(4)?))
                })
                .optional()?
            else {
                continue; // deleted since: nothing left to put away
            };
            let waiting: f64 = match &place {
                Some(pl) => conn.query_row("SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2", params![pid, pl], |x| x.get(0))?,
                None => 0.0,
            };
            if incomplete == 0 && waiting <= 0.0 {
                continue; // put away
            }
            let exp: Option<String> = conn.query_row("SELECT MIN(expires_on) FROM lot_on_hand WHERE product_id = ?1 AND on_hand > 0", [pid], |x| x.get(0))?;
            r.name = name;
            r.category_id = Some(cat);
            r.subcategory_id = sub;
            r.unit = Some(unit);
            r.expires_on = exp.or(r.expires_on);
            if waiting > 0.0 {
                r.quantity = waiting;
            }
        }
        out.push(r);
    }
    Ok(out)
}

/// "Not something to keep": a received line that is not a thing for the inventory (a lesson laid
/// down as goods by mistake, say). The quick-saved item is removed if it is still waiting; the
/// exchange record is unchanged.
pub fn dismiss_received(conn: &Connection, line_id: &str, on: &str) -> CResult<()> {
    let (ex, _, l) = line(conn, line_id)?;
    if l.giver != "theirs" {
        return Err(bad("Only something that came to us can be set aside here."));
    }
    let tx = db::Atomic::begin(conn)?;
    if let Some(pid) = &l.added_product_id {
        inventory::views::delete_product(&tx, pid)?;
    }
    tx.execute("UPDATE exchange_line SET dismissed_on = ?2, added_product_id = NULL WHERE id = ?1", params![line_id, on])?;
    history(&tx, &ex, &format!("{} set aside: not something to keep in the inventory.", l.what))?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PutAway {
    pub line_id: String,
    pub name: String,
    pub category_id: String,
    pub subcategory_id: Option<String>,
    pub quantity: f64,
    pub unit: Option<String>,
    pub expires_on: Option<String>,
    pub location_id: Option<String>,
    pub on: String,
}

/// Checked and put in its place: the name, category and dates confirmed, the stock moved from
/// "Just received" to where it is kept, and the quick save finished.
pub fn put_away(conn: &Connection, a: &PutAway) -> CResult<String> {
    let name = a.name.trim();
    if name.is_empty() {
        return Err(bad("Give it a name."));
    }
    if a.category_id.trim().is_empty() {
        return Err(bad("Choose a category."));
    }
    if a.location_id.is_none() {
        return Err(bad("Choose where it is kept."));
    }
    if let Some(e) = &a.expires_on {
        parse_date(e)?;
    }
    let (ex, _, l) = line(conn, &a.line_id)?;
    let tx = db::Atomic::begin(conn)?;
    let pid = match &l.added_product_id {
        Some(p) => p.clone(),
        None => add_to_inventory(&tx, &AddInput { line_id: a.line_id.clone(), name: name.into(), quantity: a.quantity, unit: a.unit.clone(), expires_on: a.expires_on.clone(), location_id: a.location_id.clone(), on: a.on.clone() })?,
    };
    tx.execute(
        "UPDATE product SET name = ?2, category_id = ?3, subcategory_id = ?4, unit = COALESCE(?5, unit), incomplete = 0, modified_at = ?6 WHERE id = ?1",
        params![pid, name, a.category_id, a.subcategory_id, a.unit.as_deref().map(str::trim).filter(|u| !u.is_empty()), now_iso()],
    )?;
    if let Ok(place) = just_received(&tx) {
        let lots: Vec<(String, String, Option<String>, String)> = tx
            .prepare("SELECT id, acquired_on, expires_on, date_type FROM lot_on_hand WHERE product_id = ?1 AND location_id = ?2 AND on_hand > 0")?
            .query_map(params![pid, place], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        for (lot, acquired, exp, kind) in lots {
            if a.expires_on != exp {
                let dt = if kind == "none" { "best_by" } else { kind.as_str() };
                inventory::update_lot_dates(&tx, &lot, &acquired, a.expires_on.as_deref(), dt)?;
            }
            if a.location_id.as_deref() != Some(place.as_str()) {
                inventory::move_lot(&tx, &lot, a.location_id.as_deref(), None)?;
            }
        }
    }
    history(&tx, &ex, &format!("{name} put away."))?;
    tx.commit()?;
    Ok(pid)
}
