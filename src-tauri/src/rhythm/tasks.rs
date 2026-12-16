//! Task Building (spec, decided): a task is a reusable template, like a recipe
//! or bill of materials, listing what an activity draws down.
//!
//! ```text
//! task_template ─< task_line (product, consume or wear, planned amount)
//!       │
//!       └─< task_run ─< task_run_line (planned, actual)
//!                          ├─ consume ─► stock_reduction (reason: used), oldest lot first
//!                          └─ wear ────► wear_log (hours or uses on a durable item)
//! ```
//!
//! Running a task prefills the planned amounts; the household corrects them
//! to what was actually used. Each line's planned amount then becomes the
//! average of its last 5 actual runs, so the template learns from use.
//! A recurring task (every N days) is due on `next_due`, appears in the
//! opening digest, and moves on when it's run.
//!
//! Amounts to consume are in the product's use unit: inner units (pills) when
//! the product sets units per container, otherwise whole containers.

use crate::db::{self, new_id, now_iso};
use crate::inventory::{self, parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

/// "meal" is gone (audit E1, 2026-12-11): meals live in Inventory › Meals; old meal tasks became saved meals (migration 0072).
pub const KINDS: &[&str] = &["maintenance", "project", "drill", "routine"];
/// How many recent runs a line's planned amount is averaged over.
pub const LEARN_FROM_RUNS: usize = 5;

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LineInput {
    /// Keep an existing line's history by passing its id.
    pub id: Option<String>,
    pub product_id: String,
    /// "consume" or "wear".
    pub mode: String,
    pub planned: f64,
    /// "hours" or "uses", for wear lines.
    pub wear_unit: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskInput {
    pub name: String,
    pub kind: String,
    pub notes: Option<String>,
    /// Repeat every N days; None for a one-off or as-needed task.
    pub every_days: Option<i64>,
    /// When a recurring task is next due.
    pub next_due: Option<String>,
    pub lines: Vec<LineInput>,
    /// Skill families it draws on (data/reference/skills.json), for what to read.
    pub families: Vec<String>,
    /// What failure looks like if it isn't done.
    pub anti_vision: Option<String>,
    /// Whose chore it is (household member ids): it shows on their kids' page.
    pub person_ids: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub id: String,
    pub product_id: String,
    pub product: String,
    pub mode: String,
    pub planned: f64,
    pub wear_unit: Option<String>,
    /// What the amount counts: "pills", "bottles", "hours"...
    pub unit_label: String,
    /// On hand in the same unit (consume lines).
    pub on_hand: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub notes: Option<String>,
    pub every_days: Option<i64>,
    pub next_due: Option<String>,
    pub due: bool,
    pub overdue: bool,
    pub last_run: Option<String>,
    pub runs: i64,
    pub lines: Vec<Line>,
    /// Skill families it draws on; the Library's guides and manuals for them are its "Read" list.
    pub families: Vec<String>,
    /// What failure looks like if it isn't done (shown beside an overdue task).
    pub anti_vision: Option<String>,
    /// Whose chore it is.
    pub person_ids: Vec<String>,
}

fn plural(w: &str) -> String {
    let w = w.trim();
    if w.ends_with('s') || w.ends_with('x') || w.ends_with("ch") || w.ends_with("sh") {
        format!("{w}es")
    } else if w.ends_with('y') && !w.ends_with("ay") && !w.ends_with("ey") && !w.ends_with("oy") {
        format!("{}ies", &w[..w.len() - 1])
    } else {
        format!("{w}s")
    }
}

fn container_word(unit: &str) -> String {
    let u = unit.trim();
    if u.is_empty() || ["each", "ea", "unit", "units"].contains(&u.to_lowercase().as_str()) { "container".into() } else { u.into() }
}

/// The unit a product's consumption is counted in, and how many fit in a container.
fn use_unit(conn: &Connection, product_id: &str) -> Result<(String, f64), InvError> {
    let (unit, attrs): (String, String) =
        conn.query_row("SELECT unit, attributes FROM product WHERE id = ?1", [product_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
    let (upp, name) = inventory::inner_units(&attrs);
    Ok(match upp {
        Some(u) => (plural(name.as_deref().unwrap_or("unit")), u),
        None => (plural(&container_word(&unit)), 1.0),
    })
}

fn check(t: &TaskInput) -> Result<(), InvError> {
    if t.name.trim().is_empty() {
        return Err(bad("A task needs a name."));
    }
    if !KINDS.contains(&t.kind.as_str()) {
        return Err(bad("Choose a kind: maintenance, project, drill, or routine. (Meals are made in Inventory › Meals.)"));
    }
    if let Some(n) = t.every_days {
        if n < 1 {
            return Err(bad("Repeat every 1 day or more."));
        }
    }
    if let Some(d) = &t.next_due {
        parse_date(d)?;
    }
    for l in &t.lines {
        if !["consume", "wear"].contains(&l.mode.as_str()) {
            return Err(bad("Each line either uses up stock or logs wear."));
        }
        if !(l.planned >= 0.0) {
            return Err(bad("Planned amounts can't be negative."));
        }
        if l.mode == "wear" && !matches!(l.wear_unit.as_deref(), Some("hours") | Some("uses")) {
            return Err(bad("Wear is logged in hours or uses."));
        }
    }
    Ok(())
}

/// Food leaves stock only through Inventory › Meals and the agreed reasons (audit E1, 2026-12-11), so a task
/// can't use up food. Water and filters are not food here.
fn refuse_food(conn: &Connection, t: &TaskInput) -> Result<(), InvError> {
    for l in t.lines.iter().filter(|l| l.mode == "consume") {
        let food: Option<String> = conn
            .query_row(
                "SELECT p.name FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
                 WHERE p.id = ?1 AND c.code = 1 AND COALESCE(s.name, '') NOT IN ('Water', 'Filters')",
                [&l.product_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(name) = food {
            return Err(bad(&format!("{name} is food: food is eaten through Inventory › Meals, not a task. Make it a saved meal there.")));
        }
    }
    Ok(())
}

pub fn save_task(conn: &Connection, id: Option<&str>, t: &TaskInput, today: &str) -> Result<String, InvError> {
    check(t)?;
    refuse_food(conn, t)?;
    let now = now_iso();
    let next_due = match (t.every_days, &t.next_due) {
        (Some(_), Some(d)) => Some(d.clone()),
        (Some(_), None) => Some(today.to_string()),
        (None, _) => None,
    };
    let families = serde_json::to_string(&crate::library::clean_families(&t.families)?).unwrap();
    let anti = t.anti_vision.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let tx = db::Atomic::begin(conn)?;
    for p in &t.person_ids {
        if !crate::links::exists(&tx, "person", p)? {
            return Err(bad("A chore names someone who is no longer in the household."));
        }
    }
    let people = serde_json::to_string(&t.person_ids).unwrap();
    let id = match id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE task_template SET name=?2, kind=?3, notes=?4, every_days=?5, next_due=?6, modified_at=?7, families=?8, anti_vision=?9, person_ids=?10 WHERE id=?1 AND deleted=0",
                params![id, t.name.trim(), t.kind, t.notes, t.every_days, next_due, now, families, anti, people],
            )?;
            if n == 0 {
                return Err(bad("That task no longer exists."));
            }
            id.to_string()
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO task_template (id, name, kind, notes, every_days, next_due, created_at, modified_at, families, anti_vision, person_ids) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,?9,?10)",
                params![id, t.name.trim(), t.kind, t.notes, t.every_days, next_due, now, families, anti, people],
            )?;
            id
        }
    };
    // Lines not in the input are removed (marked deleted); the rest are updated or added.
    let keep: Vec<&str> = t.lines.iter().filter_map(|l| l.id.as_deref()).collect();
    let existing: Vec<String> =
        tx.prepare("SELECT id FROM task_line WHERE task_id = ?1 AND deleted = 0")?.query_map([&id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for e in existing.iter().filter(|e| !keep.contains(&e.as_str())) {
        tx.execute("UPDATE task_line SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![e, now])?;
    }
    for (i, l) in t.lines.iter().enumerate() {
        if !crate::links::exists(&tx, "product", &l.product_id)? {
            return Err(bad("A line names a product that no longer exists."));
        }
        let wear = if l.mode == "wear" { l.wear_unit.clone() } else { None };
        match l.id.as_deref().filter(|x| existing.iter().any(|e| e == x)) {
            Some(lid) => {
                tx.execute(
                    "UPDATE task_line SET product_id=?2, mode=?3, planned=?4, wear_unit=?5, position=?6, modified_at=?7 WHERE id=?1",
                    params![lid, l.product_id, l.mode, l.planned, wear, i as i64, now],
                )?;
            }
            None => {
                tx.execute(
                    "INSERT INTO task_line (id, task_id, product_id, mode, planned, wear_unit, position, created_at, modified_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                    params![new_id(), id, l.product_id, l.mode, l.planned, wear, i as i64, now],
                )?;
            }
        }
    }
    db::log_change(&tx, "task", Some(&id), "saved", &format!("Task: {}", t.name.trim()))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_task(conn: &Connection, id: &str) -> Result<(), InvError> {
    let now = now_iso();
    conn.execute("UPDATE task_template SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    conn.execute("UPDATE task_line SET deleted = 1, modified_at = ?2 WHERE task_id = ?1", params![id, now])?;
    db::log_change(conn, "task", Some(id), "deleted", "Task removed")?;
    Ok(())
}

fn lines(conn: &Connection, task_id: &str) -> Result<Vec<Line>, InvError> {
    let rows: Vec<(String, String, String, String, f64, Option<String>)> = conn
        .prepare(
            "SELECT t.id, t.product_id, COALESCE(p.brand || ' ', '') || p.name, t.mode, t.planned, t.wear_unit
             FROM task_line t JOIN product p ON p.id = t.product_id WHERE t.task_id = ?1 AND t.deleted = 0 ORDER BY t.position",
        )?
        .query_map([task_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, product_id, product, mode, planned, wear_unit) in rows {
        let (unit_label, on_hand) = if mode == "consume" {
            let (u, per) = use_unit(conn, &product_id)?;
            (u, Some(inventory::on_hand(conn, &product_id)? * per))
        } else {
            (wear_unit.clone().unwrap_or_else(|| "uses".into()), None)
        };
        out.push(Line { id, product_id, product, mode, planned, wear_unit, unit_label, on_hand });
    }
    Ok(out)
}

pub fn tasks(conn: &Connection, today: &str) -> Result<Vec<Task>, InvError> {
    let t = parse_date(today)?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, Option<String>, Option<i64>, Option<String>, String, Option<String>, String)> = conn
        .prepare("SELECT id, name, kind, notes, every_days, next_due, families, anti_vision, person_ids FROM task_template WHERE deleted = 0 ORDER BY next_due IS NULL, next_due, name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, name, kind, notes, every_days, next_due, families, anti_vision, person_ids) in rows {
        let due_on = next_due.as_deref().and_then(|d| parse_date(d).ok());
        let (last_run, runs): (Option<String>, i64) =
            conn.query_row("SELECT max(run_on), count(*) FROM task_run WHERE task_id = ?1 AND deleted = 0", [&id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        out.push(Task {
            families: serde_json::from_str(&families).unwrap_or_default(),
            person_ids: serde_json::from_str(&person_ids).unwrap_or_default(),
            anti_vision,
            lines: lines(conn, &id)?,
            due: every_days.is_some() && due_on.is_some_and(|d| d <= t),
            overdue: every_days.is_some() && due_on.is_some_and(|d| d < t),
            id,
            name,
            kind,
            notes,
            every_days,
            next_due,
            last_run,
            runs,
        });
    }
    Ok(out)
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RunLine {
    pub line_id: String,
    pub actual: f64,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RunInput {
    pub run_on: String,
    pub notes: Option<String>,
    /// Money spent this time beyond the stock it used (fuel bought, a fee, a part), for Stewardship.
    pub cost_cents: Option<i64>,
    /// Paid in another currency than the household's (ISO code); None for the household's.
    pub currency: Option<String>,
    /// Hours it took, for the time-and-labor budget (optional).
    #[serde(default)]
    pub hours: Option<f64>,
    pub lines: Vec<RunLine>,
}

/// Run a task: post every outflow at once, record planned against actual,
/// let the template learn, and move a recurring task to its next date.
pub fn run_task(conn: &Connection, task_id: &str, run: &RunInput) -> Result<String, InvError> {
    let on = parse_date(&run.run_on)?;
    let (name, every, source): (String, Option<i64>, Option<String>) = conn
        .query_row("SELECT name, every_days, source_key FROM task_template WHERE id = ?1 AND deleted = 0", [task_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| bad("That task no longer exists."))?;
    let lines = lines(conn, task_id)?;
    // Check every consume line first, so a run posts all of its outflows or none.
    for l in lines.iter().filter(|l| l.mode == "consume") {
        let actual = run.lines.iter().find(|r| r.line_id == l.id).map(|r| r.actual).unwrap_or(l.planned);
        if !(actual >= 0.0) {
            return Err(bad("Actual amounts can't be negative."));
        }
        if actual > l.on_hand.unwrap_or(0.0) + 1e-9 {
            return Err(bad(&format!("Only {} {} of {} on hand.", fmt(l.on_hand.unwrap_or(0.0)), l.unit_label, l.product)));
        }
    }
    let cost = run.cost_cents.filter(|c| *c >= 0);
    let currency = if cost.is_some() { crate::money::check(run.currency.as_deref())? } else { None };
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    let run_id = new_id();
    tx.execute(
        "INSERT INTO task_run (id, task_id, run_on, notes, created_at, modified_at, cost_cents, currency, hours) VALUES (?1,?2,?3,?4,?5,?5,?6,?7,?8)",
        params![run_id, task_id, run.run_on, run.notes, now, cost, currency, run.hours.filter(|h| *h > 0.0)],
    )?;
    for l in &lines {
        let actual = run.lines.iter().find(|r| r.line_id == l.id).map(|r| r.actual).unwrap_or(l.planned);
        tx.execute(
            "INSERT INTO task_run_line (id, run_id, line_id, planned, actual, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
            params![new_id(), run_id, l.id, l.planned, actual, now],
        )?;
        if actual > 0.0 {
            if l.mode == "consume" {
                let (_, per) = use_unit(&tx, &l.product_id)?;
                inventory::reduce(&tx, &l.product_id, actual / per, "used", &run.run_on, None, Some(&format!("Task: {name}")))?;
            } else {
                tx.execute(
                    "INSERT INTO wear_log (id, product_id, amount, unit, on_date, run_id, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                    params![new_id(), l.product_id, actual, l.wear_unit.as_deref().unwrap_or("uses"), run.run_on, run_id, now],
                )?;
            }
        }
        // Learn: the planned amount becomes the average of the last few actual runs.
        let recent: Vec<f64> = tx
            .prepare(
                "SELECT rl.actual FROM task_run_line rl JOIN task_run r ON r.id = rl.run_id
                 WHERE rl.line_id = ?1 AND rl.deleted = 0 AND r.deleted = 0 ORDER BY r.run_on DESC, r.created_at DESC LIMIT ?2",
            )?
            .query_map(params![l.id, LEARN_FROM_RUNS as i64], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if !recent.is_empty() {
            let avg = recent.iter().sum::<f64>() / recent.len() as f64;
            tx.execute("UPDATE task_line SET planned = ?2, modified_at = ?3 WHERE id = ?1", params![l.id, (avg * 1000.0).round() / 1000.0, now])?;
        }
    }
    if let Some(n) = every {
        let next = on + time::Duration::days(n);
        tx.execute("UPDATE task_template SET next_due = ?2, modified_at = ?3 WHERE id = ?1", params![task_id, next.to_string(), now])?;
    }
    db::log_change(&tx, "task", Some(task_id), "run", &format!("Ran: {name}"))?;
    // Work agreed at the Table: done, so it was received (author, 2026-11-30).
    if let Some(k) = source.as_deref().filter(|k| k.starts_with("table-")) {
        crate::community::exchange::task_done(&tx, k, &run.run_on).map_err(|e| bad(&e.to_string()))?;
    }
    tx.commit()?;
    Ok(run_id)
}

fn fmt(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}") }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub id: String,
    pub run_on: String,
    pub recorded_at: String,
    pub notes: Option<String>,
    /// (product, unit, planned, actual) per line.
    pub lines: Vec<RunRecordLine>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunRecordLine {
    pub product: String,
    pub planned: f64,
    pub actual: f64,
    /// actual − planned.
    pub variance: f64,
}

pub fn task_runs(conn: &Connection, task_id: &str) -> Result<Vec<RunRecord>, InvError> {
    let runs: Vec<(String, String, Option<String>, String)> = conn
        .prepare("SELECT id, run_on, notes, created_at FROM task_run WHERE task_id = ?1 AND deleted = 0 ORDER BY run_on DESC, created_at DESC")?
        .query_map([task_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, run_on, notes, recorded_at) in runs {
        let lines = conn
            .prepare(
                "SELECT COALESCE(p.brand || ' ', '') || p.name, rl.planned, rl.actual FROM task_run_line rl
                 JOIN task_line l ON l.id = rl.line_id JOIN product p ON p.id = l.product_id WHERE rl.run_id = ?1 ORDER BY l.position",
            )?
            .query_map([&id], |r| {
                let (planned, actual): (f64, f64) = (r.get(1)?, r.get(2)?);
                Ok(RunRecordLine { product: r.get(0)?, planned, actual, variance: actual - planned })
            })?
            .collect::<Result<_, _>>()?;
        out.push(RunRecord { id, run_on, recorded_at, notes, lines });
    }
    Ok(out)
}

/// Hours and uses logged against a durable item, toward wear and maintenance.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Wear {
    pub hours: f64,
    pub uses: f64,
    pub last_on: Option<String>,
}

pub fn wear(conn: &Connection, product_id: &str) -> Result<Wear, InvError> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN unit = 'hours' THEN amount END), 0), COALESCE(SUM(CASE WHEN unit = 'uses' THEN amount END), 0), max(on_date)
         FROM wear_log WHERE product_id = ?1 AND deleted = 0",
        [product_id],
        |r| Ok(Wear { hours: r.get(0)?, uses: r.get(1)?, last_on: r.get(2)? }),
    )?)
}
