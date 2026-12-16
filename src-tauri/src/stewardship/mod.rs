//! Stewardship (author, 2026-11-30; docs/proposals/stewards-ledger.md, decided in section 9): what
//! the household holds, what flowed in and out, whether the records match the shelves, and the
//! steward's report, closed monthly or quarterly by both heads together.
//!
//! ```text
//!  position ──── stores by category (held, replacement value where costs are known), water, days by
//!                lifeline, skills (points, critical skills held by two or more, ladder steps), ties,
//!                money spent on preparedness
//!  flows ─────── per item, in a period: opening + in − out = closing; in by origin (bought, received,
//!                found in a count, added), out by reason (used, given, lent, spoiled, expired, lost…);
//!                anything that does not add up was changed outside the flows: shown, to be explained
//!  count ─────── a place (or the vital things only): expected from the records, counted on the shelf,
//!                each difference given a reason (or left open), posted by both heads
//!  drill-down ── group › place › item › its movements › the likely reasons, most likely first
//!  close ─────── the period's figures fixed, with the heads' own words; waits during an emergency
//! ```

pub mod budget;
use crate::db::{new_id, now_iso};
use crate::inventory::{self, parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

/// An amount in US dollars (kept for the tests; the reports write the household's currency).
pub fn money_words(cents: i64) -> String {
    crate::money::fmt(cents, None, "USD")
}

// ------------------------------------------------------------------ the period

pub fn period_kind(conn: &Connection) -> Result<String, InvError> {
    Ok(conn
        .query_row("SELECT value FROM household_setting WHERE key = 'steward_period'", [], |r| r.get::<_, String>(0))
        .optional()?
        .filter(|k| k == "monthly" || k == "quarterly")
        .unwrap_or_else(|| "monthly".into()))
}

pub fn set_period_kind(conn: &Connection, kind: &str) -> Result<(), InvError> {
    if kind != "monthly" && kind != "quarterly" {
        return Err(bad("Choose monthly or quarterly."));
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('steward_period', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![kind, now_iso()],
    )?;
    Ok(())
}

/// The period that `today` falls in: (first day, last day).
pub fn period_of(kind: &str, today: &str) -> Result<(String, String), InvError> {
    let d = parse_date(today)?;
    let m0 = if kind == "quarterly" { ((d.month() as u8 - 1) / 3) * 3 + 1 } else { d.month() as u8 };
    let months = if kind == "quarterly" { 3 } else { 1 };
    let start = time::Date::from_calendar_date(d.year(), time::Month::try_from(m0).map_err(|_| bad("month"))?, 1).map_err(|_| bad("date"))?;
    let (ny, nm) = if m0 + months > 12 { (d.year() + 1, m0 + months - 12) } else { (d.year(), m0 + months) };
    let next = time::Date::from_calendar_date(ny, time::Month::try_from(nm).map_err(|_| bad("month"))?, 1).map_err(|_| bad("date"))?;
    Ok((start.to_string(), (next - time::Duration::days(1)).to_string()))
}

// ------------------------------------------------------------------ flows, item by item

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ItemFlow {
    pub product_id: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub opening: f64,
    /// In, by origin: bought, received, found, added.
    pub ins: BTreeMap<String, f64>,
    /// Out, by reason: used, donated, lent, spoiled, expired, broken, lost, stolen.
    pub outs: BTreeMap<String, f64>,
    pub closing: f64,
    /// Opening + in − out − closing: anything changed outside the flows (an edited or deleted lot).
    pub unexplained: f64,
    /// Money spent on it in the period (lots bought with a known cost).
    pub spent_cents: i64,
}

/// Every item's movements over the period [from, to].
pub fn flows(conn: &Connection, from: &str, to: &str) -> Result<Vec<ItemFlow>, InvError> {
    let mut items: BTreeMap<String, ItemFlow> = BTreeMap::new();
    let products: Vec<(String, String, String, String)> = conn
        .prepare("SELECT p.id, p.name, c.name, p.unit FROM product p JOIN category c ON c.id = p.category_id WHERE p.deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    for (id, name, category, unit) in products {
        items.insert(id.clone(), ItemFlow { product_id: id, name, category, unit, ..Default::default() });
    }
    // Lots: opening counts those received before the period; in, those received during it.
    let received_at_table: std::collections::HashSet<String> = conn
        .prepare("SELECT added_product_id FROM exchange_line WHERE added_product_id IS NOT NULL")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let lots: Vec<(String, f64, String, Option<i64>, Option<String>, Option<String>, i64)> = conn
        .prepare("SELECT product_id, quantity, acquired_on, cost_cents, trip_id, notes, deleted FROM lot")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    for (pid, q, on, cost, trip, notes, deleted) in lots {
        let Some(it) = items.get_mut(&pid) else { continue };
        if deleted == 1 {
            continue;
        }
        if on.as_str() < from {
            it.opening += q;
        } else if on.as_str() <= to {
            let origin = if notes.as_deref().is_some_and(|n| n.starts_with("Found in a count")) {
                "found"
            } else if received_at_table.contains(&pid) || notes.as_deref().is_some_and(|n| n.contains("at the Table")) {
                "received"
            } else if trip.is_some() || cost.is_some() {
                "bought"
            } else {
                "added"
            };
            *it.ins.entry(origin.into()).or_default() += q;
            it.spent_cents += cost.unwrap_or(0);
        }
    }
    let reductions: Vec<(String, f64, String, String)> = conn
        .prepare("SELECT l.product_id, r.quantity, r.reason, r.occurred_on FROM stock_reduction r JOIN lot l ON l.id = r.lot_id WHERE r.deleted = 0 AND l.deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    for (pid, q, reason, on) in reductions {
        let Some(it) = items.get_mut(&pid) else { continue };
        if on.as_str() < from {
            it.opening -= q;
        } else if on.as_str() <= to {
            *it.outs.entry(reason).or_default() += q;
        }
    }
    let on_hand: Vec<(String, f64)> = conn
        .prepare("SELECT product_id, SUM(on_hand) FROM lot_on_hand GROUP BY product_id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (pid, q) in on_hand {
        if let Some(it) = items.get_mut(&pid) {
            it.closing = q;
        }
    }
    let mut out: Vec<ItemFlow> = items
        .into_values()
        .map(|mut it| {
            let inn: f64 = it.ins.values().sum();
            let outn: f64 = it.outs.values().sum();
            let u = it.opening + inn - outn - it.closing;
            it.unexplained = if u.abs() < 1e-6 { 0.0 } else { u };
            it
        })
        .filter(|it| it.opening.abs() > 1e-9 || !it.ins.is_empty() || !it.outs.is_empty() || it.closing.abs() > 1e-9)
        .collect();
    out.sort_by(|a, b| a.category.cmp(&b.category).then(a.name.cmp(&b.name)));
    Ok(out)
}

// ------------------------------------------------------------------ position

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Figures {
    pub products_held: usize,
    /// On hand × the last known cost of each item; items with no cost recorded are counted apart.
    pub replacement_cents: i64,
    pub uncosted_items: usize,
    pub water_gal: f64,
    pub water_days: Option<f64>,
    /// Lifeline name → days.
    pub lifelines: BTreeMap<String, Option<f64>>,
    pub skill_points: i64,
    /// Skills that serve a vital need (water, heat, light, food, medicine, communication) held at
    /// Practiced or better by two or more people, out of those held by anyone.
    pub vital_skills_redundant: usize,
    pub vital_skills_held: usize,
    pub ladder_steps: usize,
    pub households_paired: usize,
    pub fellowship: usize,
    pub trust_current: usize,
    pub owed_to_us: usize,
    pub owed_by_us: usize,
}

pub fn figures(conn: &Connection, today: &str) -> Result<Figures, InvError> {
    let mut f = Figures::default();
    let home = crate::money::household(conn)?;
    // Stores and their replacement value: each item's last known unit cost.
    let held: Vec<(String, f64)> = conn
        .prepare("SELECT l.product_id, SUM(l.on_hand) FROM lot_on_hand l JOIN product p ON p.id = l.product_id AND p.deleted = 0 GROUP BY l.product_id HAVING SUM(l.on_hand) > 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    f.products_held = held.len();
    for (pid, q) in &held {
        let unit: Option<f64> = conn
            .query_row(
                "SELECT CAST(cost_cents AS REAL) / quantity FROM lot WHERE product_id = ?1 AND deleted = 0 AND cost_cents IS NOT NULL AND quantity > 0
                   AND (currency IS NULL OR currency = ?2) ORDER BY acquired_on DESC LIMIT 1",
                params![pid, home],
                |r| r.get(0),
            )
            .optional()?;
        match unit {
            Some(u) => f.replacement_cents += (u * q).round() as i64,
            None => f.uncosted_items += 1,
        }
    }
    let w = inventory::water::view(conn, today)?;
    f.water_gal = w.stored_gal;
    let r = crate::readiness::compute(conn, today)?;
    f.water_days = r.water.days;
    for l in &r.lifelines {
        f.lifelines.insert(l.name.clone(), l.days);
    }
    // Skills: levels summed; vital skills held by two or more at Practiced or better.
    let hh = crate::household::relations::HOUSEHOLD;
    f.skill_points = conn.query_row(
        "SELECT COALESCE(SUM(ps.level), 0) FROM person_skill ps JOIN person p ON p.id = ps.person_id WHERE ps.deleted = 0 AND p.deleted = 0 AND p.circle_id = ?1 AND p.missing_since IS NULL",
        [hh],
        |r| r.get(0),
    )?;
    let vital: Vec<i64> = conn
        .prepare(
            "SELECT COUNT(DISTINCT ps.person_id) FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
             WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 AND p.circle_id = ?1 AND p.missing_since IS NULL AND ps.level >= 2 AND s.need IS NOT NULL
             GROUP BY s.id",
        )?
        .query_map([hh], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    f.vital_skills_held = vital.len();
    f.vital_skills_redundant = vital.iter().filter(|n| **n >= 2).count();
    f.ladder_steps = crate::careers::pages::pages(conn)?.iter().map(|p| p.steps.iter().filter(|s| !s.reached_by.is_empty()).count()).sum();
    // Ties.
    let year_ago = (parse_date(today)? - time::Duration::days(365)).to_string();
    f.households_paired = conn.query_row("SELECT COUNT(*) FROM community_peer WHERE revoked_on IS NULL", [], |r| r.get::<_, i64>(0))? as usize;
    f.fellowship = conn.query_row("SELECT COUNT(*) FROM community_peer WHERE revoked_on IS NULL AND level = 'cooperation'", [], |r| r.get::<_, i64>(0))? as usize;
    f.trust_current = conn.query_row("SELECT COUNT(*) FROM community_peer WHERE revoked_on IS NULL AND trust_confirmed_on >= ?1", [year_ago], |r| r.get::<_, i64>(0))? as usize;
    f.owed_to_us = conn.query_row(
        "SELECT COUNT(*) FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id WHERE e.status = 'agreed' AND l.giver = 'theirs' AND l.handed_on IS NULL AND l.kind != 'info'",
        [],
        |r| r.get::<_, i64>(0),
    )? as usize;
    f.owed_by_us = conn.query_row(
        "SELECT COUNT(*) FROM exchange_line l JOIN exchange e ON e.id = l.exchange_id WHERE e.status = 'agreed' AND l.giver = 'ours' AND l.handed_on IS NULL AND l.kind != 'info'",
        [],
        |r| r.get::<_, i64>(0),
    )? as usize;
    Ok(f)
}

/// Money spent on preparedness in [from, to]: stock bought (all its kinds: food, water, medicine, tools),
/// task runs with a cost, and goals' money estimated from their progress.
#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Spending {
    pub stock_cents: i64,
    /// By category name.
    pub by_category: BTreeMap<String, i64>,
    pub tasks_cents: i64,
    /// Repairs' costs (parts bought, bills), fixed in the period.
    pub repairs_cents: i64,
    /// Goals' money: what was spent where recorded, else money planned × progress (an estimate, said so).
    pub goals_cents: i64,
    /// Goals whose money spent was recorded (the rest are estimates).
    pub goals_spent_recorded: usize,
    pub all_time_cents: i64,
    /// Costs in other currencies than the household's, in the period: kept apart, never added in.
    pub other_currencies: Option<String>,
}

pub fn spending(conn: &Connection, from: &str, to: &str) -> Result<Spending, InvError> {
    let mut s = Spending::default();
    let home = crate::money::household(conn)?;
    let rows: Vec<(String, i64)> = conn
        .prepare(
            "SELECT c.name, SUM(l.cost_cents) FROM lot l JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
             WHERE l.deleted = 0 AND l.cost_cents IS NOT NULL AND l.acquired_on >= ?1 AND l.acquired_on <= ?2
               AND (l.currency IS NULL OR l.currency = ?3) GROUP BY c.name",
        )?
        .query_map(params![from, to, home], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (c, v) in rows {
        s.stock_cents += v;
        s.by_category.insert(c, v);
    }
    s.tasks_cents = conn.query_row(
        "SELECT COALESCE(SUM(cost_cents), 0) FROM task_run WHERE deleted = 0 AND run_on >= ?1 AND run_on <= ?2 AND (currency IS NULL OR currency = ?3)",
        params![from, to, home],
        |r| r.get(0),
    )?;
    s.repairs_cents = conn.query_row(
        "SELECT COALESCE(SUM(cost_cents), 0) FROM repair WHERE deleted = 0 AND fixed_on >= ?1 AND fixed_on <= ?2 AND (currency IS NULL OR currency = ?3)",
        params![from, to, home],
        |r| r.get(0),
    )?;
    // Other currencies in the period: listed apart (a purchase across a border), never added in.
    let mut other = crate::money::Totals::default();
    for sql in [
        "SELECT currency, SUM(cost_cents) FROM lot WHERE deleted = 0 AND cost_cents IS NOT NULL AND acquired_on >= ?1 AND acquired_on <= ?2 AND currency IS NOT NULL AND currency != ?3 GROUP BY currency",
        "SELECT currency, SUM(cost_cents) FROM task_run WHERE deleted = 0 AND cost_cents IS NOT NULL AND run_on >= ?1 AND run_on <= ?2 AND currency IS NOT NULL AND currency != ?3 GROUP BY currency",
        "SELECT currency, SUM(cost_cents) FROM repair WHERE deleted = 0 AND cost_cents IS NOT NULL AND fixed_on >= ?1 AND fixed_on <= ?2 AND currency IS NOT NULL AND currency != ?3 GROUP BY currency",
    ] {
        let rows: Vec<(String, i64)> = conn.prepare(sql)?.query_map(params![from, to, home], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for (code, cents) in rows {
            other.add(cents, Some(&code), &home);
        }
    }
    if !other.0.is_empty() {
        s.other_currencies = Some(other.0.iter().map(|(c, v)| crate::money::fmt(*v, Some(c), &home)).collect::<Vec<_>>().join(", "));
    }
    let goals: Vec<(String, f64)> = conn
        .prepare("SELECT resources, progress_pct FROM goal WHERE deleted = 0 AND status != 'dropped'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (res, pct) in goals {
        let list: Vec<crate::planning::Resource> = serde_json::from_str(&res).unwrap_or_default();
        for r in list.iter().filter(|r| r.resource == "money") {
            // Money actually spent, where recorded (author, 2026-11-30); else planned × progress.
            match r.spent {
                Some(sp) => {
                    s.goals_cents += (sp * 100.0).round() as i64;
                    s.goals_spent_recorded += 1;
                }
                None => s.goals_cents += (r.amount * pct / 100.0 * 100.0).round() as i64,
            }
        }
    }
    let all = |sql: &str| -> Result<i64, InvError> { Ok(conn.query_row(sql, [&home], |r| r.get::<_, i64>(0))?) };
    s.all_time_cents = all("SELECT COALESCE(SUM(cost_cents), 0) FROM lot WHERE deleted = 0 AND (currency IS NULL OR currency = ?1)")?
        + all("SELECT COALESCE(SUM(cost_cents), 0) FROM task_run WHERE deleted = 0 AND (currency IS NULL OR currency = ?1)")?
        + all("SELECT COALESCE(SUM(cost_cents), 0) FROM repair WHERE deleted = 0 AND (currency IS NULL OR currency = ?1)")?;
    Ok(s)
}

// ------------------------------------------------------------------ the count

pub const COUNT_REASONS: &[(&str, &str)] = &[
    ("used", "Used and not recorded"),
    ("moved", "Moved to another place and not recorded"),
    ("miscounted", "Miscounted before"),
    ("spoiled", "Spoiled"),
    ("expired", "Past its date"),
    ("lent", "Lent and not recorded"),
    ("lost", "Missing"),
    ("stolen", "Stolen"),
    ("found", "Found (more than recorded)"),
    ("open", "Leave open: not sure yet"),
];

/// The vital things, for the quick check: water, food, medicine, fuel and batteries.
const VITAL: &str = "(c.code IN (1, 2) OR s.name IN ('Fuel', 'Batteries', 'Fuel and lubricants'))";

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CountLine {
    pub id: String,
    pub lot_id: String,
    pub product_id: String,
    pub name: String,
    pub unit: String,
    pub place: Option<String>,
    pub expected: f64,
    pub counted: Option<f64>,
    pub reason: Option<String>,
    /// What the data suggests, most likely first.
    pub likely: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub id: String,
    pub place: String,
    pub vital_only: bool,
    pub started_on: String,
    pub status: String,
    pub posted_on: Option<String>,
    pub posted_by: Option<String>,
    pub lines: Vec<CountLine>,
}

pub fn start_count(conn: &Connection, location_id: Option<&str>, vital_only: bool, today: &str) -> Result<String, InvError> {
    parse_date(today)?;
    let open: Option<String> = conn.query_row("SELECT id FROM steward_count WHERE status = 'open'", [], |r| r.get(0)).optional()?;
    if let Some(o) = open {
        return Ok(o); // one count at a time: carry on with it
    }
    let id = new_id();
    let now = now_iso();
    let tx = crate::db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO steward_count (id, location_id, vital_only, started_on, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?5)",
        params![id, location_id, vital_only, today, now],
    )?;
    // Everything on hand at that place (and the places inside it), or everywhere.
    let places: Option<Vec<String>> = match location_id {
        Some(l) => Some(inside(&tx, l)?),
        None => None,
    };
    let sql = format!(
        "SELECT l.id, l.product_id, l.location_id, l.on_hand FROM lot_on_hand l JOIN product p ON p.id = l.product_id AND p.deleted = 0
         JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE l.on_hand > 0 {} ORDER BY l.location_id, p.name",
        if vital_only { format!("AND {VITAL}") } else { String::new() }
    );
    let rows: Vec<(String, String, Option<String>, f64)> = tx.prepare(&sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut pos = 0;
    for (lot, pid, loc, q) in rows {
        if let Some(ps) = &places {
            if !loc.as_ref().is_some_and(|l| ps.contains(l)) {
                continue;
            }
        }
        tx.execute(
            "INSERT INTO steward_count_line (id, count_id, lot_id, product_id, location_id, expected, position) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![new_id(), id, lot, pid, loc, q, pos],
        )?;
        pos += 1;
    }
    tx.commit()?;
    Ok(id)
}

/// A place and every place inside it.
fn inside(conn: &Connection, id: &str) -> Result<Vec<String>, InvError> {
    let mut out = vec![id.to_string()];
    let mut i = 0;
    while i < out.len() {
        let kids: Vec<String> = conn.prepare("SELECT id FROM location WHERE parent_id = ?1 AND deleted = 0")?.query_map([&out[i]], |r| r.get(0))?.collect::<Result<_, _>>()?;
        out.extend(kids);
        i += 1;
    }
    Ok(out)
}

pub fn set_counted(conn: &Connection, line_id: &str, counted: Option<f64>, reason: Option<&str>) -> Result<(), InvError> {
    if counted.is_some_and(|c| !(c >= 0.0)) {
        return Err(bad("A count is zero or more."));
    }
    if let Some(r) = reason {
        if !COUNT_REASONS.iter().any(|(k, _)| *k == r) {
            return Err(bad("Choose a reason from the list."));
        }
    }
    let n = conn.execute(
        "UPDATE steward_count_line SET counted = ?2, reason = ?3 WHERE id = ?1 AND count_id IN (SELECT id FROM steward_count WHERE status = 'open')",
        params![line_id, counted, reason],
    )?;
    if n == 0 {
        return Err(bad("That count is no longer open."));
    }
    Ok(())
}

/// Likely reasons for a difference, from what the records show, most likely first.
fn likely(conn: &Connection, lot_id: &str, product_id: &str, location: Option<&str>, diff: f64, today: &str) -> Result<Vec<String>, InvError> {
    let mut out = vec![];
    if diff < 0.0 {
        let exp: Option<String> = conn.query_row("SELECT expires_on FROM lot WHERE id = ?1", [lot_id], |r| r.get(0)).optional()?.flatten();
        if exp.as_deref().is_some_and(|e| e < today) {
            out.push(format!("Past its date ({}): spoiled or thrown out?", exp.unwrap_or_default()));
        }
        let elsewhere: f64 = conn.query_row(
            "SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand WHERE product_id = ?1 AND COALESCE(location_id, '') != COALESCE(?2, '')",
            params![product_id, location],
            |r| r.get(0),
        )?;
        if elsewhere > 0.0 {
            out.push(format!("{} more recorded at another place: moved?", crate::community::table::trim_num(elsewhere)));
        }
        let lent: i64 = conn.query_row(
            "SELECT COUNT(*) FROM aid_entry WHERE product_id = ?1 AND kind = 'loan' AND direction = 'given' AND returned_on IS NULL AND deleted = 0",
            [product_id],
            |r| r.get(0),
        )?;
        if lent > 0 {
            out.push("On loan to another household: lent?".into());
        }
        let used: i64 = conn.query_row(
            "SELECT COUNT(*) FROM stock_reduction r JOIN lot l ON l.id = r.lot_id WHERE l.product_id = ?1 AND r.reason = 'used' AND r.deleted = 0",
            [product_id],
            |r| r.get(0),
        )?;
        if used > 0 {
            out.push("Used before: used and not recorded?".into());
        }
    }
    let before: i64 = conn.query_row(
        "SELECT COUNT(*) FROM steward_count_line cl JOIN steward_count c ON c.id = cl.count_id
         WHERE c.status = 'posted' AND COALESCE(cl.location_id, '') = COALESCE(?1, '') AND cl.counted IS NOT NULL AND abs(cl.counted - cl.expected) > 1e-9",
        [location],
        |r| r.get(0),
    )?;
    if before > 0 {
        out.push(format!("This place has differed before ({before} time{}): miscounted?", if before == 1 { "" } else { "s" }));
    }
    if diff > 0.0 {
        out.push("More than recorded: received and not recorded, or miscounted before?".into());
    }
    Ok(out)
}

pub fn count(conn: &Connection, id: &str, today: &str) -> Result<Count, InvError> {
    let (loc, vital, started, status, posted_on, posted_by): (Option<String>, bool, String, String, Option<String>, Option<String>) = conn.query_row(
        "SELECT location_id, vital_only, started_on, status, posted_on, posted_by FROM steward_count WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    let rows: Vec<(String, String, String, String, String, Option<String>, f64, Option<f64>, Option<String>)> = conn
        .prepare(
            "SELECT cl.id, cl.lot_id, cl.product_id, p.name, p.unit, cl.location_id, cl.expected, cl.counted, cl.reason
             FROM steward_count_line cl JOIN product p ON p.id = cl.product_id WHERE cl.count_id = ?1 ORDER BY cl.position",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))?
        .collect::<Result<_, _>>()?;
    let mut lines = vec![];
    for (lid, lot, pid, name, unit, l, expected, counted, reason) in rows {
        let place = match &l {
            Some(x) => Some(inventory::path_of(conn, x)?.join(" › ")),
            None => None,
        };
        let likely = match counted {
            Some(c) if (c - expected).abs() > 1e-9 => likely(conn, &lot, &pid, l.as_deref(), c - expected, today)?,
            _ => vec![],
        };
        lines.push(CountLine { id: lid, lot_id: lot, product_id: pid, name, unit, place, expected, counted, reason, likely });
    }
    let place = match &loc {
        Some(l) => inventory::path_of(conn, l)?.join(" › "),
        None => if vital { "The vital things (quick check)".into() } else { "Every place".into() },
    };
    Ok(Count { id: id.into(), place, vital_only: vital, started_on: started, status, posted_on, posted_by, lines })
}

pub fn open_count(conn: &Connection) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT id FROM steward_count WHERE status = 'open'", [], |r| r.get(0)).optional()?)
}

pub fn cancel_count(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE steward_count SET status = 'cancelled', modified_at = ?2 WHERE id = ?1 AND status = 'open'", params![id, now_iso()])?;
    Ok(())
}

/// Post a count: both heads together (one is enough for the quick check during an emergency). Each
/// difference with a reason changes the stock: less becomes a reduction with that reason, more becomes
/// a lot "Found in a count"; differences left open change nothing and are carried forward.
pub fn post_count(conn: &Connection, id: &str, agreed: &[String], today: &str) -> Result<String, InvError> {
    let c = count(conn, id, today)?;
    if c.status != "open" {
        return Err(bad("That count is no longer open."));
    }
    if c.lines.iter().any(|l| l.counted.is_none()) {
        return Err(bad("Count every line first (zero if none are there)."));
    }
    if let Some(l) = c.lines.iter().find(|l| (l.counted.unwrap_or(0.0) - l.expected).abs() > 1e-9 && l.reason.is_none()) {
        return Err(bad(&format!("{} differs: choose why, or leave it open.", l.name)));
    }
    let emergency = crate::emergency::is_active(conn);
    let by = if c.vital_only && emergency && !agreed.is_empty() {
        let d = crate::community::decide::deciders(conn, today).map_err(|e| bad(&e.to_string()))?;
        d.people.iter().filter(|p| agreed.contains(&p.id)).map(|p| p.name.clone()).collect::<Vec<_>>().join(" and ")
    } else {
        crate::community::decide::check(conn, today, agreed).map_err(|e| bad(&e.to_string()))?
    };
    if by.is_empty() {
        return Err(bad("Tick the name of who is posting it."));
    }
    let tx = crate::db::Atomic::begin(conn)?;
    for l in &c.lines {
        let diff = l.counted.unwrap_or(0.0) - l.expected;
        // Open, or moved: nothing changes here; carried forward (a move settles when the other place
        // is counted and the item turns up there as found).
        if diff.abs() < 1e-9 || matches!(l.reason.as_deref(), Some("open") | Some("moved")) {
            continue;
        }
        adjust(&tx, l, diff, l.reason.as_deref().unwrap_or("lost"), today)?;
    }
    tx.execute("UPDATE steward_count SET status = 'posted', posted_on = ?2, posted_by = ?3, modified_at = ?4 WHERE id = ?1", params![id, today, by, now_iso()])?;
    crate::db::log_change(&tx, "stewardship", Some(id), "count", &format!("Count posted ({}), agreed by {by}", c.place))?;
    tx.commit()?;
    Ok(by)
}

/// Make the records match the shelf, with the reason: less is a reduction, more is found stock.
fn adjust(tx: &Connection, l: &CountLine, diff: f64, why_key: &str, today: &str) -> Result<(), InvError> {
    if diff < 0.0 {
        // The stock's own reasons; "missing" is written off as lost, with the words kept.
        let reason = match why_key {
            "used" | "spoiled" | "expired" | "lent" | "stolen" => why_key,
            // Agreed 2026-12-10: a miscount is a count correction, not a loss.
            "miscounted" => "count_correction",
            _ => "lost",
        };
        let why = COUNT_REASONS.iter().find(|(k, _)| *k == why_key).map(|(_, w)| *w).unwrap_or("Missing");
        tx.execute(
            "INSERT INTO stock_reduction (id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
            params![new_id(), l.lot_id, -diff, reason, today, format!("Count: {why}"), now_iso()],
        )?;
    } else {
        let loc: Option<String> = tx.query_row("SELECT location_id FROM lot WHERE id = ?1", [&l.lot_id], |r| r.get(0))?;
        let lot = inventory::LotInput { quantity: diff, acquired_on: today.into(), notes: Some("Found in a count".into()), ..Default::default() };
        inventory::add_lots(tx, &l.product_id, &lot, &[inventory::Split { location_id: loc, quantity: diff }])?;
    }
    Ok(())
}

/// Settle a difference that was left open (or a move that never turned up), later: with a reason,
/// both heads together. The records change then, as they would have at the count.
pub fn settle(conn: &Connection, line_id: &str, reason: &str, agreed: &[String], today: &str) -> Result<String, InvError> {
    if matches!(reason, "open" | "moved") || !COUNT_REASONS.iter().any(|(k, _)| *k == reason) {
        return Err(bad("Choose what happened."));
    }
    let (count_id, status, old): (String, String, Option<String>) = conn.query_row(
        "SELECT c.id, c.status, cl.reason FROM steward_count_line cl JOIN steward_count c ON c.id = cl.count_id WHERE cl.id = ?1",
        [line_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if status != "posted" || !matches!(old.as_deref(), Some("open") | Some("moved")) {
        return Err(bad("Only a difference left open can be settled."));
    }
    let by = crate::community::decide::check(conn, today, agreed).map_err(|e| bad(&e.to_string()))?;
    let c = count(conn, &count_id, today)?;
    let l = c.lines.iter().find(|l| l.id == line_id).ok_or_else(|| bad("That line is gone."))?;
    let diff = l.counted.unwrap_or(0.0) - l.expected;
    let tx = crate::db::Atomic::begin(conn)?;
    adjust(&tx, l, diff, reason, today)?;
    tx.execute("UPDATE steward_count_line SET reason = ?2 WHERE id = ?1", params![line_id, reason])?;
    crate::db::log_change(&tx, "stewardship", Some(line_id), "settled", &format!("{} settled: {reason}, agreed by {by}", l.name))?;
    tx.commit()?;
    Ok(by)
}

/// Differences left open in posted counts, carried forward until a later count settles them.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenDifference {
    pub line_id: String,
    pub name: String,
    pub place: Option<String>,
    pub difference: f64,
    pub counted_on: String,
    /// "open" or "moved".
    pub reason: String,
}

pub fn open_differences(conn: &Connection) -> Result<Vec<OpenDifference>, InvError> {
    let rows: Vec<(String, String, Option<String>, f64, String, String)> = conn
        .prepare(
            "SELECT cl.id, p.name, cl.location_id, cl.counted - cl.expected, c.posted_on, cl.reason FROM steward_count_line cl JOIN steward_count c ON c.id = cl.count_id
             JOIN product p ON p.id = cl.product_id WHERE c.status = 'posted' AND cl.reason IN ('open', 'moved') AND abs(cl.counted - cl.expected) > 1e-9
             AND NOT EXISTS (SELECT 1 FROM steward_count_line l2 JOIN steward_count c2 ON c2.id = l2.count_id
                             WHERE c2.status = 'posted' AND l2.product_id = cl.product_id AND c2.posted_on > c.posted_on)
             ORDER BY c.posted_on DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, n, l, d, on, reason) in rows {
        let place = match &l {
            Some(x) => Some(inventory::path_of(conn, x)?.join(" › ")),
            None => None,
        };
        out.push(OpenDifference { line_id: id, name: n, place, difference: d, counted_on: on, reason });
    }
    Ok(out)
}

/// Where records and shelves drift most: (place, times counted, times it differed).
pub fn variance_by_place(conn: &Connection) -> Result<Vec<(String, i64, i64)>, InvError> {
    let rows: Vec<(Option<String>, i64, i64)> = conn
        .prepare(
            "SELECT cl.location_id, COUNT(*), SUM(CASE WHEN abs(cl.counted - cl.expected) > 1e-9 THEN 1 ELSE 0 END)
             FROM steward_count_line cl JOIN steward_count c ON c.id = cl.count_id WHERE c.status = 'posted' GROUP BY cl.location_id ORDER BY 3 DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (l, n, d) in rows {
        let place = match &l {
            Some(x) => inventory::path_of(conn, x)?.join(" › "),
            None => "Place not recorded".into(),
        };
        out.push((place, n, d));
    }
    Ok(out)
}

// ------------------------------------------------------------------ close

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Close {
    pub id: String,
    pub period_kind: String,
    pub period_from: String,
    pub period_to: String,
    pub closed_on: String,
    pub closed_by: String,
    pub note: Option<String>,
    pub snapshot: Figures,
}

pub fn closes(conn: &Connection) -> Result<Vec<Close>, InvError> {
    let rows: Vec<(String, String, String, String, String, String, Option<String>, String)> = conn
        .prepare("SELECT id, period_kind, period_from, period_to, closed_on, closed_by, note, snapshot FROM steward_close ORDER BY period_to DESC")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, k, f, t, on, by, note, snap)| Close { id, period_kind: k, period_from: f, period_to: t, closed_on: on, closed_by: by, note, snapshot: serde_json::from_str(&snap).unwrap_or_default() })
        .collect())
}

/// The period to close next: the one after the last close, or the current one if none.
pub fn next_period(conn: &Connection, today: &str) -> Result<(String, String, String), InvError> {
    let kind = period_kind(conn)?;
    let last: Option<String> = conn.query_row("SELECT MAX(period_to) FROM steward_close", [], |r| r.get(0))?;
    let anchor = match last {
        Some(t) => (parse_date(&t)? + time::Duration::days(1)).to_string(),
        None => today.to_string(),
    };
    let (from, to) = period_of(&kind, &anchor)?;
    Ok((kind, from, to))
}

/// Close the period: both heads together; waits while an emergency is declared; no open count.
pub fn close(conn: &Connection, agreed: &[String], note: Option<&str>, today: &str) -> Result<String, InvError> {
    if crate::emergency::is_active(conn) {
        return Err(bad("The close waits until the emergency is over. The statements keep themselves meanwhile; use the quick check for the vital things."));
    }
    if open_count(conn)?.is_some() {
        return Err(bad("Finish or cancel the count that is open first."));
    }
    let (kind, from, to) = next_period(conn, today)?;
    if today < to.as_str() && today < from.as_str() {
        return Err(bad("That period has not begun."));
    }
    let by = crate::community::decide::check(conn, today, agreed).map_err(|e| bad(&e.to_string()))?;
    let snap = figures(conn, today)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO steward_close (id, period_kind, period_from, period_to, closed_on, closed_by, note, snapshot, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, kind, from, to, today, by, note.map(str::trim).filter(|n| !n.is_empty()), serde_json::to_string(&snap).expect("json"), now_iso()],
    )?;
    crate::db::log_change(conn, "stewardship", Some(&id), "close", &format!("Period {from} to {to} closed, agreed by {by}"))?;
    Ok(by)
}

#[cfg(test)]
mod tests;
