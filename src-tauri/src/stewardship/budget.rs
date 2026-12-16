//! Budgets in every resource (author, 2026-11-17: "a budget means all resources, since money may not
//! function"; 2026-11-30: the Stewardship period, and labor hours, stores, goodwill and money).
//!
//! ```text
//!  Goals › Monthly capacity (money, hours) × months in the period ──► the budget
//!  active goals' monthly asks × months ────────────────────────────► what the plan asks
//!  task runs (hours, costs), help given, repairs, stock bought ────► what happened
//!  each item's expected use × weeks, against what was used ────────► stores
//!  help given and received, gifts, and what can be given now ──────► goodwill (never a debt)
//! ```
//!
//! Nothing new to set up: the budget is the monthly capacity the household already gives on Goals.

use super::{flows, next_period, spending};
use crate::inventory::{self, parse_date, InvError};
use rusqlite::{params, Connection};
use serde::Serialize;

/// Used more than this share over the plan, and an item is flagged.
pub const OVER_SHARE: f64 = 0.25;

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Set from the monthly capacity (None: not set).
    pub budget: Option<f64>,
    /// What the active goals ask over the period.
    pub asked: f64,
    /// What was recorded.
    pub used: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoreLine {
    pub name: String,
    pub unit: String,
    pub planned: f64,
    pub used: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub kind: String,
    pub from: String,
    pub to: String,
    pub months: f64,
    pub weeks: f64,
    /// Hours: task runs where the hours were recorded, and help given (to anyone).
    pub hours: Line,
    pub hours_tasks: f64,
    pub hours_help: f64,
    /// Money in cents, in the household's currency.
    pub money: Line,
    /// Other currencies spent in the period, listed apart (never added in).
    pub money_other: Option<String>,
    /// Items with an expected use, planned against used.
    pub stores: Vec<StoreLine>,
    /// Items used in the period with no expected use set: not budgeted.
    pub stores_unplanned: Vec<String>,
    /// Lifelines below the household's target, now.
    pub below_target: Vec<String>,
    /// Goodwill: help given and received (entries), gifts given, and what can be given now.
    pub help_given: usize,
    pub help_received: usize,
    pub gifts: usize,
    pub givable_now: usize,
}

pub fn budget(conn: &Connection, today: &str) -> Result<Budget, InvError> {
    let (kind, from, to) = next_period(conn, today)?;
    let (a, b) = (parse_date(&from)?, parse_date(&to)?);
    let days = ((b - a).whole_days() + 1) as f64;
    let months = if kind == "quarterly" { 3.0 } else { 1.0 };
    let weeks = days / 7.0;
    let mut out = Budget { kind, from: from.clone(), to: to.clone(), months, weeks, ..Default::default() };

    // Time and labor, and money: the monthly capacity is the budget; the goals' asks are the plan.
    let cap = crate::planning::capacity(conn, today)?;
    out.hours.budget = cap.hours.map(|h| h * months);
    out.hours.asked = cap.ask_hours * months;
    out.money.budget = cap.money.map(|m| (m * months * 100.0).round());
    out.money.asked = (cap.ask_money * months * 100.0).round();
    let sum = |sql: &str| -> Result<f64, InvError> { Ok(conn.query_row(sql, params![from, to], |r| r.get::<_, f64>(0))?) };
    out.hours_tasks = sum("SELECT COALESCE(SUM(hours), 0.0) FROM task_run WHERE deleted = 0 AND run_on >= ?1 AND run_on <= ?2")?;
    out.hours_help = sum("SELECT COALESCE(SUM(hours), 0.0) FROM help_log WHERE deleted = 0 AND direction = 'given' AND on_date >= ?1 AND on_date <= ?2")?;
    out.hours.used = out.hours_tasks + out.hours_help;
    let s = spending(conn, &from, &to)?;
    out.money.used = (s.stock_cents + s.tasks_cents + s.repairs_cents) as f64;
    out.money_other = s.other_currencies;

    // Stores: each item's expected use over the period, against what was used.
    let items = flows(conn, &from, &to)?;
    let planned: Vec<(String, Option<f64>, Option<f64>)> = conn
        .prepare("SELECT id, burn_rate_estimate, attributes FROM product WHERE deleted = 0")?
        .query_map([], |r| {
            let attrs: Option<String> = r.get(2)?;
            let v = attrs.and_then(|a| serde_json::from_str::<serde_json::Value>(&a).ok()).unwrap_or_default();
            Ok((r.get(0)?, r.get(1)?, inventory::inner_units(&v).0))
        })?
        .collect::<Result<_, _>>()?;
    for it in &items {
        let used = it.outs.get("used").copied().unwrap_or(0.0);
        let rate = planned.iter().find(|p| p.0 == it.product_id).and_then(|p| p.1.map(|r| r / p.2.filter(|u| *u > 0.0).unwrap_or(1.0)));
        match rate.filter(|r| *r > 0.0) {
            Some(r) => out.stores.push(StoreLine { name: it.name.clone(), unit: it.unit.clone(), planned: r * weeks, used }),
            None if used > 0.0 => out.stores_unplanned.push(it.name.clone()),
            None => {}
        }
    }
    out.stores.sort_by(|x, y| (y.used - y.planned).total_cmp(&(x.used - x.planned)));
    let r = crate::readiness::compute(conn, today)?;
    out.below_target = r.lifelines.iter().filter(|l| matches!(l.status.as_str(), "low" | "out")).map(|l| l.name.clone()).collect();

    // Goodwill: counted to see that it is used, never as a debt.
    let count = |sql: &str| -> Result<usize, InvError> { Ok(conn.query_row(sql, params![from, to], |r| r.get::<_, i64>(0))? as usize) };
    out.help_given = count("SELECT COUNT(*) FROM help_log WHERE deleted = 0 AND direction = 'given' AND on_date >= ?1 AND on_date <= ?2")?;
    out.help_received = count("SELECT COUNT(*) FROM help_log WHERE deleted = 0 AND direction = 'received' AND on_date >= ?1 AND on_date <= ?2")?;
    out.gifts = count("SELECT COUNT(*) FROM gift WHERE deleted = 0 AND status = 'given' AND given_on >= ?1 AND given_on <= ?2")?;
    let g = crate::rhythm::giving::giving(conn, today)?;
    out.givable_now = g.reserve.len() + g.near_expiry.len() + g.surplus.len();
    Ok(out)
}

/// "Within budget", "over budget by 12", "not set": a line in words.
pub fn verdict(l: &Line) -> &'static str {
    match l.budget {
        None => "No budget set (Goals › Monthly capacity)",
        Some(b) if l.used > b + 1e-9 => "Over budget",
        Some(b) if l.asked > b + 1e-9 => "The goals ask more than the budget",
        Some(_) => "Within budget",
    }
}
