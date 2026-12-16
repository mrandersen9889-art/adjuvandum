//! Planning (Phase 2): goals and pacing, skills and certifications,
//! pathways per need, the outside-dependencies map, household settings, and
//! the dashboard's top actions ranked by leverage.

use crate::db::{self, now_iso, new_id};
use crate::inventory::{self, parse_date, InvError};
use crate::readiness::{self, Readiness, RUNGS};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn months_between(a: time::Date, b: time::Date) -> f64 {
    (b - a).whole_days() as f64 / 30.4375
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub purpose: Option<String>,
    pub target_rung_days: i64,
    /// Goal check-ins: every 14 days, or 30 meaning monthly (on the start date's day of the month).
    pub checkin_days: i64,
}

/// Check-in rhythms offered: every two weeks, or monthly.
pub const CHECKIN_CHOICES: [i64; 2] = [14, 30];
pub const DEFAULT_CHECKIN_DAYS: i64 = 14;

pub fn checkin_days(conn: &Connection) -> Result<i64, InvError> {
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'goal_checkin_days'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.parse().ok()).filter(|d| CHECKIN_CHOICES.contains(d)).unwrap_or(DEFAULT_CHECKIN_DAYS))
}

/// The same day k months on, or the month's last day when it is shorter (Jan 31 + 1 month = Feb 28).
fn add_months(d: time::Date, k: i32) -> time::Date {
    let m0 = d.month() as i32 - 1 + k;
    let (y, m) = (d.year() + m0.div_euclid(12), (m0.rem_euclid(12) + 1) as u8);
    let month = time::Month::try_from(m).unwrap();
    let day = d.day().min(month.length(y));
    time::Date::from_calendar_date(y, month, day).unwrap()
}

/// Check-in k (k = 1, 2, ...) after the start: every 14 days, or monthly.
fn checkin_n(start: time::Date, every: i64, k: i32) -> time::Date {
    if every == 30 { add_months(start, k) } else { start + time::Duration::days(every * k as i64) }
}

/// The latest check-in date on or before today (None before the first), and the next one after today.
pub fn checkin_schedule(start: time::Date, today: time::Date, every: i64) -> (Option<time::Date>, time::Date) {
    let mut k = 1;
    let mut latest = None;
    while checkin_n(start, every, k) <= today {
        latest = Some(checkin_n(start, every, k));
        k += 1;
    }
    (latest, checkin_n(start, every, k))
}

pub fn settings(conn: &Connection) -> Result<Settings, InvError> {
    let purpose: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = 'purpose'", [], |r| r.get(0)).optional()?;
    Ok(Settings { purpose: purpose.filter(|p| !p.trim().is_empty()), target_rung_days: readiness::target_days(conn)?, checkin_days: checkin_days(conn)? })
}

pub fn save_settings(conn: &Connection, s: &Settings) -> Result<(), InvError> {
    if !RUNGS.iter().any(|(d, _)| *d == s.target_rung_days) {
        return Err(bad("Choose one of the milestone rungs: 72 hours, 2 weeks, 3 months, 1 year or 5 years."));
    }
    // 0 means the screen didn't send it: keep what is saved.
    let checkin = if s.checkin_days == 0 { checkin_days(conn)? } else { s.checkin_days };
    if !CHECKIN_CHOICES.contains(&checkin) {
        return Err(bad("Check in on goals every two weeks or monthly."));
    }
    let now = now_iso();
    let old = readiness::target_days(conn)?;
    let tx = db::Atomic::begin(conn)?;
    // Drift to low performance: a lowered target is recorded and shown in reports.
    if s.target_rung_days < old {
        let name = |d: i64| RUNGS.iter().find(|(x, _)| *x == d).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("{d} days"));
        db::log_change(&tx, "household_setting", None, "target_lowered", &format!("Target lowered from {} to {}", name(old), name(s.target_rung_days)))?;
    }
    for (k, v) in [("purpose", s.purpose.clone().unwrap_or_default()), ("target_rung_days", s.target_rung_days.to_string()), ("goal_checkin_days", checkin.to_string())] {
        tx.execute(
            "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
            params![k, v, now],
        )?;
    }
    db::log_change(&tx, "household_setting", None, "updated", "Purpose statement and target rung saved")?;
    tx.commit()?;
    Ok(())
}

// ------------------------------------------------------------------- goals

pub const RESOURCES: &[&str] = &["money", "labor", "learning", "materials", "land", "fuel", "goodwill"];

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub resource: String,
    pub amount: f64,
    pub unit: String,
    /// Used so far, beside what was planned (author, 2026-11-30): money spent, or hours put in; optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent: Option<f64>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GoalInput {
    pub title: String,
    pub kind: Option<String>,
    pub lifeline: Option<String>,
    pub maslow_tier: Option<i64>,
    pub rung_days: Option<i64>,
    /// The household members the goal belongs to; empty means the whole household.
    pub person_ids: Vec<String>,
    pub start_date: Option<String>,
    pub target_date: String,
    pub progress_pct: Option<f64>,
    pub plan_tag: Option<String>,
    pub resources: Vec<Resource>,
    pub status: Option<String>,
    pub notes: Option<String>,
    /// Skill families it draws on (data/reference/skills.json), for what to read.
    pub families: Vec<String>,
    /// Purpose: the open "why" beside the Maslow need tier.
    pub why: Option<String>,
    /// What failure looks like if the goal is not met.
    pub anti_vision: Option<String>,
    /// Measurable: how much, in what unit (e.g. 56 gal).
    pub target_amount: Option<f64>,
    pub target_unit: Option<String>,
    /// Stock goals: where progress is counted from, live ("product:<id>" or "target:<name>").
    pub measure: Option<String>,
    /// Where an app-suggested goal came from ("testrun:<action key>"), so it is not added twice.
    pub source_key: Option<String>,
}

/// One letter of S.M.A.R.T. (advisory only: a goal saves whatever these say).
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmartCheck {
    /// S, M, A, R or T.
    pub letter: String,
    pub name: String,
    pub ok: bool,
    /// What it found, or what would satisfy it.
    pub note: String,
}

/// The household's monthly capacity for goals, and what the active goals ask of it.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Capacity {
    /// Dollars a month the household can put toward goals (None: not set).
    pub money: Option<f64>,
    /// Hours a month (work plus study).
    pub hours: Option<f64>,
    /// What all active goals ask each month.
    pub ask_money: f64,
    pub ask_hours: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyShare {
    pub resource: String,
    pub unit: String,
    /// What's left of this resource, spread evenly over the months to the target date.
    pub per_month: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub lifeline: Option<String>,
    pub maslow_tier: i64,
    pub rung_days: Option<i64>,
    pub person_ids: Vec<String>,
    /// Their names, in the order given; empty means the whole household.
    pub people: Vec<String>,
    pub start_date: String,
    pub target_date: String,
    pub progress_pct: f64,
    pub plan_tag: String,
    pub resources: Vec<Resource>,
    pub status: String,
    pub notes: Option<String>,
    /// Where progress should be by now if it moved evenly, 0-100.
    pub expected_pct: f64,
    /// More than 10 points behind the even pace.
    pub behind: bool,
    pub overdue: bool,
    pub monthly: Vec<MonthlyShare>,
    /// The last time the household checked in on it.
    pub last_checkin: Option<String>,
    /// The next check-in date (active goals only).
    pub next_checkin: Option<String>,
    /// A check-in date has passed with no check-in since.
    pub checkin_due: bool,
    /// Skill families it draws on; the Library's guides and manuals for them are its "Read" list.
    pub families: Vec<String>,
    pub why: Option<String>,
    pub anti_vision: Option<String>,
    pub target_amount: Option<f64>,
    pub target_unit: Option<String>,
    pub measure: Option<String>,
    /// What the measure finds on hand now (stock goals with a measure), in `measure_unit`.
    pub on_hand: Option<f64>,
    pub measure_unit: Option<String>,
    /// What the measure names, in words ("Water target", "Aquafina 1 gal").
    pub measure_name: Option<String>,
    /// Progress is counted from Inventory, not entered by hand.
    pub auto_progress: bool,
    /// All active goals together ask more each month than the household's capacity.
    pub stretch: bool,
    pub smart: Vec<SmartCheck>,
}

/// Where a stock goal can count its progress from: one item, or a Readiness stock target.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeasureChoice {
    pub key: String,
    pub name: String,
    pub unit: String,
    pub on_hand: f64,
    /// For a Readiness target: what the target rung needs (a sensible target amount).
    pub suggested: Option<f64>,
}

fn check_goal(g: &GoalInput) -> Result<(), InvError> {
    if g.title.trim().is_empty() {
        return Err(bad("A goal needs a title."));
    }
    parse_date(&g.target_date).map_err(|_| bad("A goal needs a target date."))?;
    for r in &g.resources {
        if !RESOURCES.contains(&r.resource.as_str()) {
            return Err(bad(&format!("Unknown resource \"{}\".", r.resource)));
        }
        if !(r.amount >= 0.0) {
            return Err(bad("Resource amounts can't be negative."));
        }
    }
    if g.target_amount.is_some_and(|a| !(a >= 0.0)) {
        return Err(bad("The target amount can't be negative."));
    }
    if let Some(m) = g.measure.as_deref().filter(|m| !m.is_empty()) {
        if !(m.starts_with("product:") || m.starts_with("target:") || m.starts_with("share:")) {
            return Err(bad("Progress can be counted from one item, a stock target, or a shared specialty."));
        }
    }
    Ok(())
}

fn blank_none(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// The active goal with this title (same words, any case), or from the same suggestion, if there is one.
pub fn active_titled(conn: &Connection, title: &str) -> Result<Option<String>, InvError> {
    active_same(conn, title, None)
}

pub fn active_same(conn: &Connection, title: &str, source_key: Option<&str>) -> Result<Option<String>, InvError> {
    Ok(conn
        .query_row(
            "SELECT id FROM goal WHERE deleted = 0 AND status = 'active'
               AND (lower(trim(title)) = lower(trim(?1)) OR (?2 IS NOT NULL AND source_key = ?2)) ORDER BY created_at LIMIT 1",
            params![title, source_key],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn save_goal(conn: &Connection, id: Option<&str>, g: &GoalInput, today: &str) -> Result<String, InvError> {
    check_goal(g)?;
    // One active goal per aim (user request 2026-11-24: the radio goal was listed twice).
    if g.status.as_deref().unwrap_or("active") == "active" {
        if let Some(other) = active_same(conn, &g.title, blank_none(&g.source_key).as_deref())? {
            if Some(other.as_str()) != id {
                return Err(bad(&format!("\"{}\" is already an active goal. Update that one on Goals.", g.title.trim())));
            }
        }
    }
    for pid in &g.person_ids {
        let n: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [pid], |r| r.get(0))?;
        if n == 0 {
            return Err(bad("One of the chosen people is no longer in the household."));
        }
    }
    let people = serde_json::to_string(&g.person_ids).unwrap();
    let families = serde_json::to_string(&crate::library::clean_families(&g.families)?).unwrap();
    let now = now_iso();
    let status = g.status.clone().unwrap_or_else(|| "active".into());
    let progress = g.progress_pct.unwrap_or(0.0).clamp(0.0, 100.0);
    let done_on = (status == "done" || progress >= 100.0).then(|| today.to_string());
    let resources = serde_json::to_string(&g.resources).unwrap();
    let start = g.start_date.clone().unwrap_or_else(|| today.to_string());
    let (why, anti, unit) = (blank_none(&g.why), blank_none(&g.anti_vision), blank_none(&g.target_unit));
    let amount = g.target_amount.filter(|a| *a > 0.0);
    let measure = blank_none(&g.measure);
    let tx = db::Atomic::begin(conn)?;
    // A goal from the Table finishing now (author, 2026-11-30): the skill learned, or the lesson given.
    let was: Option<(String, Option<String>)> = match id {
        Some(id) => tx.query_row("SELECT status, source_key FROM goal WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?,
        None => None,
    };
    let finishing = (status == "done" || progress >= 100.0) && was.as_ref().is_none_or(|(s, _)| s != "done");
    let key = was.and_then(|(_, k)| k).or_else(|| blank_none(&g.source_key));
    if finishing {
        if let Some(k) = key.as_deref().filter(|k| k.starts_with("table-")) {
            crate::community::exchange::goal_done(&tx, k, &g.person_ids, today).map_err(|e| bad(&e.to_string()))?;
        }
    }
    let id = match id {
        Some(id) => {
            tx.execute(
                "UPDATE goal SET title=?2, kind=?3, lifeline=?4, maslow_tier=?5, rung_days=?6, person_ids=?7, start_date=?8, target_date=?9,
                   progress_pct=?10, plan_tag=?11, resources=?12, status=?13, done_on=COALESCE(done_on, ?14), notes=?15, modified_at=?16,
                   families=?17, why=?18, anti_vision=?19, target_amount=?20, target_unit=?21, measure=?22
                 WHERE id=?1 AND deleted=0",
                params![id, g.title.trim(), g.kind.as_deref().unwrap_or("other"), g.lifeline, g.maslow_tier.unwrap_or(1), g.rung_days, people,
                        start, g.target_date, progress, g.plan_tag.as_deref().unwrap_or("staple"), resources, status, done_on, g.notes, now, families,
                        why, anti, amount, unit, measure],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO goal (id, title, kind, lifeline, maslow_tier, rung_days, person_ids, start_date, target_date, progress_pct, plan_tag,
                   resources, status, done_on, notes, created_at, modified_at, families, why, anti_vision, target_amount, target_unit, measure)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?16,?17,?18,?19,?20,?21,?22)",
                params![id, g.title.trim(), g.kind.as_deref().unwrap_or("other"), g.lifeline, g.maslow_tier.unwrap_or(1), g.rung_days, people,
                        start, g.target_date, progress, g.plan_tag.as_deref().unwrap_or("staple"), resources, status, done_on, g.notes, now, families,
                        why, anti, amount, unit, measure],
            )?;
            if let Some(k) = blank_none(&g.source_key) {
                tx.execute("UPDATE goal SET source_key = ?2 WHERE id = ?1", params![id, k])?;
            }
            id
        }
    };
    db::log_change(&tx, "goal", Some(&id), "saved", &format!("Goal: {}", g.title.trim()))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_goal(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE goal SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "goal", Some(id), "deleted", "Goal removed")?;
    Ok(())
}

/// Pacing: progress against an even pace from start to target, and what's
/// left of each resource spread over the months remaining.
pub fn pace(start: time::Date, target: time::Date, today: time::Date, progress: f64, resources: &[Resource]) -> (f64, bool, bool, Vec<MonthlyShare>) {
    let span = (target - start).whole_days().max(1) as f64;
    let elapsed = ((today - start).whole_days() as f64 / span).clamp(0.0, 1.0);
    let expected = elapsed * 100.0;
    let behind = progress + 10.0 < expected;
    let overdue = today > target && progress < 100.0;
    let months_left = months_between(today, target).max(1.0);
    let monthly = resources
        .iter()
        .map(|r| MonthlyShare { resource: r.resource.clone(), unit: r.unit.clone(), per_month: r.amount * (1.0 - progress / 100.0) / months_left })
        .collect();
    (expected, behind, overdue, monthly)
}

/// Goals, lower Maslow tiers first (spec: funded and listed first; higher tiers never locked), then by target date.
pub fn goals(conn: &Connection, today: &str) -> Result<Vec<Goal>, InvError> {
    let t = parse_date(today)?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, g.kind, g.lifeline, g.maslow_tier, g.rung_days, g.person_ids, g.measure, g.start_date, g.target_date,
                g.progress_pct, g.plan_tag, g.resources, g.status, g.notes, g.last_checkin, g.families
         FROM goal g
         WHERE g.deleted = 0 ORDER BY g.status != 'active', substr(g.created_at, 1, 10) DESC, g.title COLLATE NOCASE",
    )?;
    // Readiness is computed only when some goal counts from a stock target.
    let any_target: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM goal WHERE deleted = 0 AND measure LIKE 'target:%')", [], |r| r.get(0))?;
    let targets = if any_target { Some(readiness::compute(conn, today)?.targets) } else { None };
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, i64>(4)?,
            r.get::<_, Option<i64>>(5)?, r.get::<_, String>(6)?, r.get::<_, Option<String>>(7)?, r.get::<_, String>(8)?,
            r.get::<_, String>(9)?, r.get::<_, f64>(10)?, r.get::<_, String>(11)?, r.get::<_, String>(12)?, r.get::<_, String>(13)?,
            r.get::<_, Option<String>>(14)?, r.get::<_, Option<String>>(15)?, r.get::<_, String>(16)?,
        ))
    })?;
    let every = checkin_days(conn)?;
    let mut out = vec![];
    for row in rows {
        let (id, title, kind, lifeline, tier, rung, person_ids, measure, start, target, progress, tag, res, status, notes, last_checkin, families) = row?;
        let (why, anti_vision, target_amount, target_unit): (Option<String>, Option<String>, Option<f64>, Option<String>) = conn
            .query_row("SELECT why, anti_vision, target_amount, target_unit FROM goal WHERE id = ?1", [&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        // Stock goals with a target amount and a measure count their progress from Inventory, live.
        let found = match measure.as_deref() {
            Some(m) => measure_now(conn, m, targets.as_deref())?,
            None => None,
        };
        let shared = measure.as_deref().is_some_and(|m| m.starts_with("share:"));
        let auto = (kind == "stock" || shared) && target_amount.is_some_and(|a| a > 0.0) && found.is_some();
        let progress = match (&found, target_amount) {
            (Some((_, _, have)), Some(a)) if auto => (have / a * 100.0).clamp(0.0, 100.0),
            _ => progress,
        };
        let (measure_name, measure_unit, on_hand) = match found {
            Some((n, u, h)) => (Some(n), Some(u), Some(h)),
            None => (None, None, None),
        };
        let families: Vec<String> = serde_json::from_str(&families).unwrap_or_default();
        let person_ids: Vec<String> = serde_json::from_str(&person_ids).unwrap_or_default();
        let mut people = vec![];
        for pid in &person_ids {
            if let Some(n) = conn.query_row("SELECT name FROM person WHERE id = ?1 AND deleted = 0", [pid], |r| r.get::<_, String>(0)).optional()? {
                people.push(n);
            }
        }
        let resources: Vec<Resource> = serde_json::from_str(&res).unwrap_or_default();
        let (expected, behind, overdue, monthly) = pace(parse_date(&start)?, parse_date(&target)?, t, progress, &resources);
        let active = status == "active";
        let (latest, next) = checkin_schedule(parse_date(&start)?, t, every);
        let checkin_due = active && latest.is_some_and(|l| last_checkin.as_deref().and_then(|c| parse_date(c).ok()).is_none_or(|c| c < l));
        let next_checkin = active.then(|| next.to_string());
        out.push(Goal {
            families,
            last_checkin,
            next_checkin,
            checkin_due,
            id, title, kind, lifeline, maslow_tier: tier, rung_days: rung, person_ids, people, start_date: start, target_date: target,
            progress_pct: progress, plan_tag: tag, resources, notes, expected_pct: expected, behind: active && behind,
            overdue: active && overdue, monthly: if active { monthly } else { vec![] }, status,
            why, anti_vision, target_amount, target_unit, measure, on_hand, measure_unit, measure_name, auto_progress: auto,
            stretch: false,
            smart: vec![],
        });
    }
    // Stretch: when all active goals together ask more a month than the household can give,
    // every active goal that draws on the short resource is flagged.
    let cap = capacity_of(conn, &out)?;
    let money_short = cap.money.is_some_and(|m| cap.ask_money > m + 0.005);
    let hours_short = cap.hours.is_some_and(|h| cap.ask_hours > h + 0.005);
    for g in out.iter_mut() {
        if g.status == "active" {
            let (m, h) = monthly_ask(g);
            g.stretch = (money_short && m > 0.0) || (hours_short && h > 0.0);
        }
        g.smart = smart(g, &cap);
    }
    Ok(out)
}

/// What one goal asks each month: dollars, and hours (work plus study).
fn monthly_ask(g: &Goal) -> (f64, f64) {
    let m = g.monthly.iter().filter(|x| x.resource == "money").map(|x| x.per_month).sum();
    let h = g.monthly.iter().filter(|x| x.resource == "labor" || x.resource == "learning").map(|x| x.per_month).sum();
    (m, h)
}

fn setting_f64(conn: &Connection, key: &str) -> Result<Option<f64>, InvError> {
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.parse::<f64>().ok()).filter(|v| *v >= 0.0))
}

fn capacity_of(conn: &Connection, goals: &[Goal]) -> Result<Capacity, InvError> {
    let (mut ask_money, mut ask_hours) = (0.0, 0.0);
    for g in goals.iter().filter(|g| g.status == "active") {
        let (m, h) = monthly_ask(g);
        ask_money += m;
        ask_hours += h;
    }
    Ok(Capacity { money: setting_f64(conn, "goal_capacity_money")?, hours: setting_f64(conn, "goal_capacity_hours")?, ask_money, ask_hours })
}

/// An active goal already pursuing something (user decisions 2026-11-24). It is shown as
/// "Goal underway" in place of a second suggestion, and assessment counts it: supply figures
/// never change (a radio planned is not a radio on hand), but a gap with a goal on pace scores
/// as partly covered, by how much of the goal is done. A goal behind pace or overdue earns nothing.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Underway {
    pub goal_id: String,
    pub title: String,
    pub source_key: Option<String>,
    pub lifeline: Option<String>,
    pub progress_pct: f64,
    pub entered_on: String,
    pub target_date: String,
    /// "on_pace", "behind" or "overdue".
    pub state: String,
    pub label: String,
    /// 0 to 1: the share of the gap counted as covered (progress when on pace, else 0).
    pub credit: f64,
}

pub fn underway(conn: &Connection, today: &str) -> Result<Vec<Underway>, InvError> {
    let extra: std::collections::HashMap<String, (Option<String>, String)> = conn
        .prepare("SELECT id, source_key, substr(created_at, 1, 10) FROM goal WHERE deleted = 0 AND status = 'active'")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<Result<_, _>>()?;
    Ok(goals(conn, today)?
        .into_iter()
        .filter(|g| g.status == "active")
        .map(|g| {
            let (source_key, entered_on) = extra.get(&g.id).cloned().unwrap_or((None, g.start_date.clone()));
            let state = if g.overdue { "overdue" } else if g.behind { "behind" } else { "on_pace" };
            let label = format!(
                "Goal underway: {:.0}% done, entered {entered_on}, due {}, {}.",
                g.progress_pct,
                g.target_date,
                match state { "overdue" => "overdue", "behind" => "behind pace", _ => "on pace" }
            );
            Underway {
                credit: if state == "on_pace" { (g.progress_pct / 100.0).clamp(0.0, 1.0) } else { 0.0 },
                goal_id: g.id,
                title: g.title,
                source_key,
                lifeline: g.lifeline,
                progress_pct: g.progress_pct,
                entered_on,
                target_date: g.target_date,
                state: state.into(),
                label,
            }
        })
        .collect())
}

/// The underway goal for a suggestion: same title (any case) or the same source.
pub fn find_underway<'a>(list: &'a [Underway], title: &str, source_key: Option<&str>) -> Option<&'a Underway> {
    let t = title.trim().to_lowercase();
    list.iter().find(|u| u.title.trim().to_lowercase() == t || (source_key.is_some() && u.source_key.as_deref() == source_key))
}

/// The household's monthly capacity for goals, and what the active goals ask of it.
pub fn capacity(conn: &Connection, today: &str) -> Result<Capacity, InvError> {
    capacity_of(conn, &goals(conn, today)?)
}

/// Save the monthly capacity; None (or a blank) clears that line.
pub fn save_capacity(conn: &Connection, money: Option<f64>, hours: Option<f64>) -> Result<(), InvError> {
    if money.is_some_and(|m| !(m >= 0.0)) || hours.is_some_and(|h| !(h >= 0.0)) {
        return Err(bad("Capacity can't be negative."));
    }
    let tx = db::Atomic::begin(conn)?;
    for (k, v) in [("goal_capacity_money", money), ("goal_capacity_hours", hours)] {
        match v {
            Some(v) => tx.execute(
                "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
                params![k, v.to_string(), now_iso()],
            )?,
            None => tx.execute("DELETE FROM household_setting WHERE key = ?1", [k])?,
        };
    }
    db::log_change(&tx, "household_setting", None, "updated", "Monthly capacity for goals saved")?;
    tx.commit()?;
    Ok(())
}

/// What a measure finds now: its name, unit and amount on hand.
fn measure_now(conn: &Connection, m: &str, targets: Option<&[readiness::StockTarget]>) -> Result<Option<(String, String, f64)>, InvError> {
    if let Some(pid) = m.strip_prefix("product:") {
        let p: Option<(String, String)> = conn
            .query_row("SELECT COALESCE(brand || ' ', '') || name, unit FROM product WHERE id = ?1 AND deleted = 0", [pid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        return Ok(match p {
            Some((name, unit)) => Some((name, unit, inventory::on_hand(conn, pid)?)),
            None => None,
        });
    }
    if let Some(name) = m.strip_prefix("target:") {
        return Ok(targets.and_then(|ts| ts.iter().find(|t| t.name == name)).map(|t| (format!("{} (stock target)", t.name), t.unit.clone(), t.have + t.reserve_have)));
    }
    // "Share your specialty": others in the inner network with a working knowledge (Practiced+).
    if let Some((skill, person)) = m.strip_prefix("share:").and_then(|x| x.split_once('|')) {
        let n = crate::careers::knowers(conn, skill, person)?.len();
        return Ok(Some((format!("People with a working knowledge of {}", skill.to_lowercase()), "people".into(), n as f64)));
    }
    Ok(None)
}

/// Where a stock goal can count from: the Readiness stock targets first, then every item.
pub fn measure_choices(conn: &Connection, today: &str) -> Result<Vec<MeasureChoice>, InvError> {
    let mut out: Vec<MeasureChoice> = readiness::compute(conn, today)?
        .targets
        .into_iter()
        .map(|t| MeasureChoice { key: format!("target:{}", t.name), name: format!("{} (stock target)", t.name), unit: t.unit, on_hand: t.have + t.reserve_have, suggested: Some(t.need + t.reserve) })
        .collect();
    let rows: Vec<(String, String, String)> = conn
        .prepare("SELECT id, COALESCE(brand || ' ', '') || name, unit FROM product WHERE deleted = 0 ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, name, unit) in rows {
        let on_hand = inventory::on_hand(conn, &id)?;
        out.push(MeasureChoice { key: format!("product:{id}"), name, unit, on_hand, suggested: None });
    }
    Ok(out)
}

/// S.M.A.R.T., advisory: what each letter finds, and what would satisfy it.
pub fn smart(g: &Goal, cap: &Capacity) -> Vec<SmartCheck> {
    let c = |letter: &str, name: &str, ok: bool, note: String| SmartCheck { letter: letter.into(), name: name.into(), ok, note };
    let who = if g.people.is_empty() { "the whole household".to_string() } else { g.people.join(", ") };
    let words = g.title.split_whitespace().count();
    let unit = g.target_unit.clone().or_else(|| g.measure_unit.clone()).unwrap_or_default();
    let has_resources = g.resources.iter().any(|r| r.amount > 0.0);
    let (a_ok, a_note) = if !has_resources {
        (false, "Enter what it takes (step 4) to check it against the household's monthly capacity.".to_string())
    } else if cap.money.is_none() && cap.hours.is_none() {
        (false, "Can't be checked yet: enter the household's monthly capacity on the Goals screen (the money and hours a month it can give all its goals).".to_string())
    } else if g.stretch {
        (false, "Stretch: all active goals together ask more each month than the household's capacity.".to_string())
    } else {
        (true, "Fits the household's monthly capacity.".to_string())
    };
    let mut links = vec![];
    if g.lifeline.is_some() {
        links.push("a lifeline");
    }
    if g.rung_days.is_some() {
        links.push("a milestone");
    }
    if !g.families.is_empty() {
        links.push("a skill family");
    }
    vec![
        c("S", "Specific", words >= 3,
          if words >= 3 { format!("What: {}. For: {who}.", g.title) } else { "Say plainly what will be done, in a few words, such as \"Two weeks of water for everyone\".".into() }),
        match g.target_amount {
            Some(a) if a > 0.0 && !unit.is_empty() => c("M", "Measurable", true, format!("Target: {} {unit}.", trim_num(a))),
            Some(a) if a > 0.0 => c("M", "Measurable", false, "Add the unit the target is counted in.".into()),
            _ => c("M", "Measurable", false, "Add a target amount and unit, such as 56 gal or 4 people trained.".into()),
        },
        c("A", "Achievable", a_ok, a_note),
        c("R", "Relevant", !links.is_empty(),
          if links.is_empty() { "Link it to a lifeline, a milestone or a skill family.".into() } else { format!("Linked to {}.", links.join(", ")) }),
        c("T", "Time-bound", g.target_date > g.start_date,
          if g.target_date > g.start_date { format!("By {}.", g.target_date) } else { "The target date should come after the start date.".into() }),
    ]
}

fn trim_num(a: f64) -> String {
    let s = format!("{a:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Record a check-in on a goal today (progress is updated the usual way).
pub fn check_in(conn: &Connection, id: &str, today: &str) -> Result<(), InvError> {
    parse_date(today)?;
    let title: String = conn
        .query_row("SELECT title FROM goal WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("That goal is no longer saved."))?;
    conn.execute("UPDATE goal SET last_checkin = ?2, modified_at = ?3 WHERE id = ?1", params![id, today, now_iso()])?;
    db::log_change(conn, "goal", Some(id), "checked_in", &format!("Checked in on goal: {title}"))?;
    Ok(())
}

// ------------------------------------------------------------------ skills

pub const LEVELS: &[&str] = &["Novice", "Practiced", "Proficient", "Can teach"];

/// A level's name; 0 means a skill added from a profile whose level hasn't been chosen yet.
pub fn level_name(level: i64) -> &'static str {
    if level < 1 {
        "Level not set"
    } else {
        LEVELS[(level.min(4) - 1) as usize]
    }
}

/// Starting suggestions: the trades the spec names, plus skills that are a
/// pathway for a need. (name, Maslow tier, need it provides).
pub const SKILL_SUGGESTIONS: &[(&str, i64, Option<&str>)] = &[
    ("Water purification", 1, Some("water")),
    ("Rainwater collection", 1, Some("water")),
    ("Fire starting", 1, Some("heat")),
    ("Wood stove and fireplace use", 1, Some("heat")),
    ("Solar and battery systems", 1, Some("light")),
    ("Gardening", 1, Some("food")),
    ("Seed saving", 1, Some("food")),
    ("Food preservation and canning", 1, Some("food")),
    ("Cooking from storage", 1, Some("food")),
    ("Hunting and fishing", 1, Some("food")),
    ("Foraging (with expert identification)", 1, Some("food")),
    ("Butchery", 1, Some("food")),
    ("Milling and baking", 1, Some("food")),
    ("Farming and animal care", 1, Some("food")),
    ("First aid", 2, Some("medicine")),
    ("Nursing care", 2, Some("medicine")),
    ("Herbal medicine", 2, Some("medicine")),
    ("Ham radio operation", 2, Some("communication")),
    ("GMRS radio", 2, Some("communication")),
    ("Navigation and map reading", 2, None),
    ("Self-defense", 2, None),
    ("Firearm safety", 2, None),
    ("Carpentry", 4, None),
    ("Plumbing", 4, None),
    ("Electrical", 4, None),
    ("Small engine repair", 4, None),
    ("Metalworking", 4, None),
    ("Blacksmithing", 4, None),
    ("Masonry", 4, None),
    ("Sewing and mending", 4, None),
    ("Leatherworking", 4, None),
    ("Textiles", 4, None),
    ("Pottery", 4, None),
    ("Barrel-making", 4, None),
    ("Brewing", 4, None),
    ("Candle and soap making", 4, None),
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonSkill {
    pub id: String,
    pub person_id: String,
    pub person: String,
    pub skill_id: String,
    pub skill: String,
    pub level: i64,
    pub level_name: String,
    pub need: Option<String>,
    pub maslow_tier: i64,
    pub last_practiced: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonSkillInput {
    pub person_id: String,
    pub skill: String,
    pub level: i64,
    pub need: Option<String>,
    pub maslow_tier: Option<i64>,
    pub last_practiced: Option<String>,
    pub notes: Option<String>,
}

pub(crate) fn skill_id(conn: &Connection, name: &str, tier: Option<i64>, need: Option<&str>) -> Result<String, InvError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(bad("Name the skill."));
    }
    if let Some(id) = conn.query_row("SELECT id FROM skill WHERE name = ?1 AND deleted = 0", [name], |r| r.get::<_, String>(0)).optional()? {
        if need.is_some() || tier.is_some() {
            conn.execute(
                "UPDATE skill SET need = COALESCE(?2, need), maslow_tier = COALESCE(?3, maslow_tier), modified_at = ?4 WHERE id = ?1",
                params![id, need, tier, now_iso()],
            )?;
        }
        return Ok(id);
    }
    let sug = SKILL_SUGGESTIONS.iter().find(|s| s.0.eq_ignore_ascii_case(name));
    // Otherwise the skills library gives the tier and the need it serves.
    let lib = crate::library::find(name);
    // A known skill keeps its own spelling ("first aid" is saved as "First aid").
    let name = sug.map(|s| s.0.to_string()).or(lib.as_ref().map(|e| e.name.clone())).unwrap_or_else(|| name.to_string());
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO skill (id, name, maslow_tier, need, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![
            id, name,
            tier.or(sug.map(|s| s.1)).or(lib.as_ref().map(|e| e.maslow_tier)).unwrap_or(4),
            need.or(sug.and_then(|s| s.2)).or(lib.as_ref().and_then(|e| e.need.as_deref())),
            now
        ],
    )?;
    Ok(id)
}

pub fn save_person_skill(conn: &Connection, s: &PersonSkillInput) -> Result<String, InvError> {
    if !(1..=4).contains(&s.level) {
        return Err(bad("Choose a level: Novice, Practiced, Proficient or Can teach."));
    }
    let tx = db::Atomic::begin(conn)?;
    let sid = skill_id(&tx, &s.skill, s.maslow_tier, s.need.as_deref())?;
    let now = now_iso();
    let existing: Option<String> =
        tx.query_row("SELECT id FROM person_skill WHERE person_id = ?1 AND skill_id = ?2", params![s.person_id, sid], |r| r.get(0)).optional()?;
    let id = match existing {
        Some(id) => {
            tx.execute(
                "UPDATE person_skill SET level=?2, last_practiced=?3, notes=?4, deleted=0, modified_at=?5 WHERE id=?1",
                params![id, s.level, s.last_practiced, s.notes, now],
            )?;
            id
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO person_skill (id, person_id, skill_id, level, last_practiced, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![id, s.person_id, sid, s.level, s.last_practiced, s.notes, now],
            )?;
            id
        }
    };
    db::log_change(&tx, "person_skill", Some(&id), "saved", &format!("Skill: {} ({})", s.skill.trim(), LEVELS[(s.level - 1) as usize]))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_person_skill(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE person_skill SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

pub fn person_skills(conn: &Connection) -> Result<Vec<PersonSkill>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT ps.id, ps.person_id, p.name, s.id, s.name, ps.level, s.need, s.maslow_tier, ps.last_practiced, ps.notes
         FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 AND p.circle_id = 'c0000000-0000-4000-8000-000000000001' ORDER BY s.name, ps.level DESC, p.name",
    )?;
    let rows = stmt.query_map([], |r| {
        let level: i64 = r.get(5)?;
        Ok(PersonSkill {
            id: r.get(0)?, person_id: r.get(1)?, person: r.get(2)?, skill_id: r.get(3)?, skill: r.get(4)?, level,
            level_name: level_name(level).into(), need: r.get(6)?, maslow_tier: r.get(7)?,
            last_practiced: r.get(8)?, notes: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub name: String,
    pub maslow_tier: i64,
    pub need: Option<String>,
}

pub fn skill_suggestions(conn: &Connection) -> Result<Vec<Suggestion>, InvError> {
    let mut out: Vec<Suggestion> = SKILL_SUGGESTIONS.iter().map(|(n, t, need)| Suggestion { name: n.to_string(), maslow_tier: *t, need: need.map(String::from) }).collect();
    for e in crate::library::library().entries.into_iter().filter(|e| e.kind != "hobby") {
        if !out.iter().any(|o| o.name.eq_ignore_ascii_case(&e.name)) {
            out.push(Suggestion { name: e.name, maslow_tier: e.maslow_tier, need: e.need });
        }
    }
    let mut stmt = conn.prepare("SELECT name, maslow_tier, need FROM skill WHERE deleted = 0")?;
    for row in stmt.query_map([], |r| Ok(Suggestion { name: r.get(0)?, maslow_tier: r.get(1)?, need: r.get(2)? }))? {
        let s = row?;
        if !out.iter().any(|o| o.name.eq_ignore_ascii_case(&s.name)) {
            out.push(s);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

// ----------------------------------------------------------- certifications

pub const CERT_KINDS: &[(&str, &str)] = &[
    ("first_aid", "First aid"),
    ("cpr", "CPR"),
    ("stop_the_bleed", "Stop the Bleed"),
    ("ham", "Ham radio license"),
    ("gmrs", "GMRS license"),
    ("firearm_safety", "Firearm safety"),
    ("hunter_education", "Hunter education"),
    ("concealed_carry", "Concealed carry"),
    ("trade", "Trade certificate"),
    ("other", "Other"),
];
/// Expiry reminders start this many days ahead.
pub const CERT_WARN_DAYS: i64 = 60;

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CertInput {
    pub person_id: String,
    pub kind: String,
    pub name: Option<String>,
    pub issued_on: Option<String>,
    pub expires_on: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Certification {
    pub id: String,
    pub person_id: String,
    pub person: String,
    pub kind: String,
    pub name: String,
    pub issued_on: Option<String>,
    pub expires_on: Option<String>,
    pub notes: Option<String>,
    /// "current", "expiring" (within 60 days), "expired", or "no_expiry".
    pub state: String,
    pub days_left: Option<i64>,
}

pub fn save_cert(conn: &Connection, id: Option<&str>, c: &CertInput) -> Result<String, InvError> {
    let kind_name = CERT_KINDS.iter().find(|k| k.0 == c.kind).ok_or_else(|| bad("Choose a certification type."))?.1;
    for d in [&c.issued_on, &c.expires_on].into_iter().flatten() {
        parse_date(d)?;
    }
    let name = c.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| kind_name.to_string());
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE certification SET person_id=?2, kind=?3, name=?4, issued_on=?5, expires_on=?6, notes=?7, modified_at=?8 WHERE id=?1",
                params![id, c.person_id, c.kind, name, c.issued_on, c.expires_on, c.notes, now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO certification (id, person_id, kind, name, issued_on, expires_on, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                params![id, c.person_id, c.kind, name, c.issued_on, c.expires_on, c.notes, now],
            )?;
            id
        }
    };
    db::log_change(conn, "certification", Some(&id), "saved", &format!("Certification: {name}"))?;
    Ok(id)
}

pub fn delete_cert(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE certification SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

pub fn certifications(conn: &Connection, today: &str) -> Result<Vec<Certification>, InvError> {
    let t = parse_date(today)?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.person_id, p.name, c.kind, c.name, c.issued_on, c.expires_on, c.notes
         FROM certification c JOIN person p ON p.id = c.person_id WHERE c.deleted = 0 AND p.deleted = 0 AND p.circle_id = 'c0000000-0000-4000-8000-000000000001'
         ORDER BY c.expires_on IS NULL, c.expires_on, p.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?, r.get::<_, Option<String>>(6)?, r.get::<_, Option<String>>(7)?))
    })?;
    let mut out = vec![];
    for row in rows {
        let (id, person_id, person, kind, name, issued_on, expires_on, notes) = row?;
        let days_left = expires_on.as_deref().and_then(|e| parse_date(e).ok()).map(|e| (e - t).whole_days());
        let state = match days_left {
            None => "no_expiry",
            Some(d) if d < 0 => "expired",
            Some(d) if d <= CERT_WARN_DAYS => "expiring",
            Some(_) => "current",
        };
        out.push(Certification { id, person_id, person, kind, name, issued_on, expires_on, notes, state: state.into(), days_left });
    }
    Ok(out)
}

// ---------------------------------------------------------------- pathways

pub const NEEDS: &[(&str, &str)] =
    &[("water", "Water"), ("heat", "Heat"), ("light", "Light"), ("food", "Food"), ("medicine", "Medicine"), ("communication", "Communication")];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pathway {
    /// None for pathways found from inventory or skills (not editable here).
    pub id: Option<String>,
    pub kind: String,
    pub name: String,
    pub notes: Option<String>,
    /// "inventory", "skill" or "household".
    pub source: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NeedPathways {
    pub need: String,
    pub name: String,
    pub pathways: Vec<Pathway>,
    /// Independent pathways that don't hang on the grid.
    pub independent: usize,
    pub grid: bool,
    /// 0-100: a third for each independent pathway, up to three.
    pub score: i64,
    /// "none", "grid_only", "single", "two" or "strong".
    pub state: String,
    /// The spec's flag: a need on a single pathway, or on the grid alone.
    pub flagged: bool,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PathwayInput {
    pub need: String,
    pub kind: String,
    pub name: String,
    pub notes: Option<String>,
}

pub fn save_pathway(conn: &Connection, id: Option<&str>, p: &PathwayInput) -> Result<String, InvError> {
    if !NEEDS.iter().any(|n| n.0 == p.need) {
        return Err(bad("Choose a need."));
    }
    if !["stored", "produced", "skill", "community", "grid"].contains(&p.kind.as_str()) {
        return Err(bad("Choose how it's met: stored, produced, skill, community or grid."));
    }
    if p.name.trim().is_empty() {
        return Err(bad("Describe the pathway."));
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute("UPDATE pathway SET need=?2, kind=?3, name=?4, notes=?5, modified_at=?6 WHERE id=?1", params![id, p.need, p.kind, p.name.trim(), p.notes, now])?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO pathway (id, need, kind, name, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
                params![id, p.need, p.kind, p.name.trim(), p.notes, now],
            )?;
            id
        }
    };
    db::log_change(conn, "pathway", Some(&id), "saved", &format!("Pathway for {}: {}", p.need, p.name.trim()))?;
    Ok(id)
}

pub fn delete_pathway(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE pathway SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

/// Score a need from its pathways.
pub fn score_need(need: &str, name: &str, pathways: Vec<Pathway>) -> NeedPathways {
    let independent = pathways.iter().filter(|p| p.kind != "grid").count();
    let grid = pathways.iter().any(|p| p.kind == "grid");
    let state = match (independent, grid) {
        (0, false) => "none",
        (0, true) => "grid_only",
        (1, _) => "single",
        (2, _) => "two",
        _ => "strong",
    };
    NeedPathways {
        need: need.into(),
        name: name.into(),
        independent,
        grid,
        score: (independent.min(3) as f64 / 3.0 * 100.0).round() as i64,
        flagged: independent <= 1,
        state: state.into(),
        pathways,
    }
}

/// Every need with its pathways: stock found in inventory, skills held at
/// Practiced or better, and the household's own entries.
pub fn pathways(conn: &Connection, r: &Readiness) -> Result<Vec<NeedPathways>, InvError> {
    let count = |sql: &str| -> Result<i64, InvError> { Ok(conn.query_row(sql, [], |r| r.get(0))?) };
    let stocked = |cond: &str| format!(
        "SELECT COUNT(DISTINCT p.id) FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         JOIN lot_on_hand l ON l.product_id = p.id WHERE p.deleted = 0 AND p.active = 1 AND l.on_hand > 0 AND ({cond})"
    );
    let mut out = vec![];
    for (need, name) in NEEDS {
        let mut list = vec![];
        let auto = |kind: &str, name: String| Pathway { id: None, kind: kind.into(), name, notes: None, source: "inventory".into() };
        match *need {
            "water" => {
                if r.water.stored_gal > 0.0 {
                    list.push(auto("stored", format!("Stored water: {:.0} gal", r.water.stored_gal)));
                }
                if r.water.filter_gal > 0.0 {
                    list.push(auto("produced", format!("Water filters: {:.0} gal of capacity", r.water.filter_gal)));
                }
            }
            "food" => {
                if r.shelf_stable.calories_and_macros.days.is_some_and(|d| d > 0.0) {
                    list.push(auto("stored", "Stored food".into()));
                }
            }
            _ => {
                let cond = match *need {
                    "heat" => "c.code = 3 AND s.name IN ('Heating and cooling', 'Firewood')",
                    "light" => "c.code = 3 AND s.name = 'Lighting'",
                    "medicine" => "c.code = 2",
                    _ => "c.code = 6",
                };
                let n = count(&stocked(cond))?;
                if n > 0 {
                    list.push(auto("stored", format!("{n} item{} in inventory", if n == 1 { "" } else { "s" })));
                }
            }
        }
        // Skills that serve this need, held at Practiced or better.
        let mut stmt = conn.prepare(
            "SELECT s.name, GROUP_CONCAT(p.name, ', ') FROM person_skill ps JOIN skill s ON s.id = ps.skill_id JOIN person p ON p.id = ps.person_id
             WHERE ps.deleted = 0 AND s.deleted = 0 AND p.deleted = 0 AND p.circle_id = 'c0000000-0000-4000-8000-000000000001' AND ps.level >= 2 AND s.need = ?1 GROUP BY s.id ORDER BY s.name",
        )?;
        for row in stmt.query_map([need], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (skill, who) = row?;
            list.push(Pathway { id: None, kind: "skill".into(), name: format!("{skill} ({who})"), notes: None, source: "skill".into() });
        }
        let mut stmt = conn.prepare("SELECT id, kind, name, notes FROM pathway WHERE deleted = 0 AND need = ?1 ORDER BY kind, name")?;
        for row in stmt.query_map([need], |r| {
            Ok(Pathway { id: Some(r.get(0)?), kind: r.get(1)?, name: r.get(2)?, notes: r.get(3)?, source: "household".into() })
        })? {
            list.push(row?);
        }
        out.push(score_need(need, name, list));
    }
    Ok(out)
}

// ------------------------------------------------------- outside dependencies

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub id: String,
    pub name: String,
    pub risk: String,
    pub backup: Option<String>,
    pub removed_on: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DependencyInput {
    pub name: String,
    pub risk: Option<String>,
    pub backup: Option<String>,
    pub removed_on: Option<String>,
    pub notes: Option<String>,
}

pub fn dependencies(conn: &Connection) -> Result<Vec<Dependency>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, risk, backup, removed_on, notes FROM dependency WHERE deleted = 0 ORDER BY removed_on IS NOT NULL, sort, name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Dependency { id: r.get(0)?, name: r.get(1)?, risk: r.get(2)?, backup: r.get(3)?, removed_on: r.get(4)?, notes: r.get(5)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_dependency(conn: &Connection, id: Option<&str>, d: &DependencyInput) -> Result<String, InvError> {
    if d.name.trim().is_empty() {
        return Err(bad("Name the dependency."));
    }
    let risk = d.risk.clone().unwrap_or_else(|| "unknown".into());
    if !["low", "medium", "high", "unknown"].contains(&risk.as_str()) {
        return Err(bad("Risk is low, medium, high or unknown."));
    }
    if let Some(r) = &d.removed_on {
        parse_date(r)?;
    }
    let backup = d.backup.clone().filter(|b| !b.trim().is_empty());
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE dependency SET name=?2, risk=?3, backup=?4, removed_on=?5, notes=?6, modified_at=?7 WHERE id=?1",
                params![id, d.name.trim(), risk, backup, d.removed_on, d.notes, now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            let sort: i64 = conn.query_row("SELECT COALESCE(MAX(sort), 0) + 1 FROM dependency", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO dependency (id, name, risk, backup, removed_on, notes, sort, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
                params![id, d.name.trim(), risk, backup, d.removed_on, d.notes, sort, now],
            )?;
            id
        }
    };
    let what = if d.removed_on.is_some() { "Dependency removed (progress)" } else { "Dependency saved" };
    db::log_change(conn, "dependency", Some(&id), "saved", &format!("{what}: {}", d.name.trim()))?;
    Ok(id)
}

pub fn delete_dependency(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE dependency SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

// ----------------------------------------------------------------- actions

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    /// Higher is more leverage (Meadows: information, rules and structure before quantities).
    pub leverage: i64,
    pub maslow_tier: i64,
    /// "out", "low" or "info": the status cue.
    pub cue: String,
    pub title: String,
    pub detail: String,
    /// Screen to open: "household", "inventory", "goals", "skills" or "readiness".
    pub screen: String,
    /// The products the action names, each opened directly from the dashboard.
    pub products: Vec<ActionTarget>,
    /// What to bring forward on the product: "use_rate", "critical", or None.
    pub focus: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActionTarget {
    pub id: String,
    pub name: String,
}

impl Action {
    fn on(mut self, products: Vec<(String, String)>, focus: Option<&str>) -> Self {
        self.products = products.into_iter().map(|(id, name)| ActionTarget { id, name }).collect();
        self.focus = focus.map(String::from);
        self
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub purpose: Option<String>,
    pub readiness: Readiness,
    pub needs: Vec<NeedPathways>,
    /// The week's top actions, high leverage first.
    pub actions: Vec<Action>,
    /// How many more actions there are beyond the top 7.
    pub more_actions: usize,
    /// Those further actions, in the same order, shown on request.
    pub later: Vec<Action>,
}

fn act(leverage: i64, tier: i64, cue: &str, title: String, detail: String, screen: &str) -> Action {
    Action { leverage, maslow_tier: tier, cue: cue.into(), title, detail, screen: screen.into(), products: vec![], focus: None }
}

fn fmt_days(d: f64) -> String {
    if d < 10.0 { format!("{d:.1}") } else { format!("{d:.0}") }
}

/// Every action the household could take now, highest leverage first, lower
/// Maslow tiers first among equals.
pub fn actions(conn: &Connection, r: &Readiness, needs: &[NeedPathways], today: &str) -> Result<Vec<Action>, InvError> {
    let mut out = vec![];

    if !r.incomplete_profiles.is_empty() {
        out.push(act(92, 1, "info", "Finish household profiles".into(),
            format!("Every score depends on them. Missing details for: {}.", r.incomplete_profiles.join(", ")), "household"));
    } else if r.members == 0 {
        out.push(act(92, 1, "info", "Add the household's members".into(), "Days of supply are measured against each person's needs.".into(), "household"));
    }
    for l in &r.lifelines {
        match (l.status.as_str(), l.days) {
            ("out", Some(d)) => out.push(act(95, l.maslow_tier, "out", format!("{}: under 72 hours", l.name),
                format!("{} days covered, limited by {}.", fmt_days(d), l.limiting.clone().unwrap_or_default()), "readiness")),
            ("low", Some(d)) => out.push(act(70, l.maslow_tier, "low", format!("{}: below the {}-day target", l.name, r.target_days),
                format!("{} days covered, limited by {}.", fmt_days(d), l.limiting.clone().unwrap_or_default()), "readiness")),
            _ => {}
        }
        if !l.critical_unrated.is_empty() {
            let unrated = l.items.iter().filter(|i| i.critical && i.days.is_none()).map(|i| (i.product_id.clone(), i.name.clone())).collect();
            out.push(
                act(78, l.maslow_tier, "info", format!("{}: set use per week for critical items", l.name),
                    format!("Can't count days for: {}.", l.critical_unrated.join(", ")), "inventory")
                .on(unrated, Some("use_rate")),
            );
        } else if l.days.is_none() && l.items.iter().any(|i| !i.critical) {
            let candidates = l.items.iter().filter(|i| !i.critical).map(|i| (i.product_id.clone(), i.name.clone())).collect();
            out.push(
                act(74, l.maslow_tier, "info", format!("{}: mark what's critical", l.name),
                    "Mark the items this lifeline can't do without as critical, with a use rate, so its days can be counted.".into(), "inventory")
                .on(candidates, Some("critical")),
            );
        }
    }
    for n in needs {
        match n.state.as_str() {
            "none" => out.push(act(90, 1, "out", format!("{}: no pathway", n.name), "Nothing meets this need yet: no stock, skill, production or community source.".into(), "readiness")),
            "grid_only" => out.push(act(90, 1, "out", format!("{}: grid only", n.name), "This need hangs on the grid alone. Add an independent pathway.".into(), "readiness")),
            "single" => out.push(act(85, 1, "low", format!("{}: a single pathway", n.name),
                format!("Only one independent way to meet it ({}). A second, independent pathway is the stronger lever than more of the same.", n.pathways.iter().find(|p| p.kind != "grid").map(|p| p.name.clone()).unwrap_or_default()), "readiness")),
            _ => {}
        }
    }
    for d in dependencies(conn)?.iter().filter(|d| d.removed_on.is_none()) {
        if d.risk == "high" && d.backup.is_none() {
            out.push(act(80, 2, "low", format!("{}: high risk, no backup", d.name), "Plan a backup, or work to remove the dependency.".into(), "readiness"));
        }
    }
    if r.shelf_stable.calories_and_macros.no_data > 0 || !r.unknown_servings.is_empty() {
        let mut parts = vec![];
        if !r.unknown_servings.is_empty() {
            parts.push(format!("servings per container missing for {}", r.unknown_servings.join(", ")));
        }
        let h = &r.shelf_stable.calories_and_macros;
        if h.no_data > 0 {
            parts.push(format!("{} of {} foods have no data for {}", h.no_data, h.of, h.limiting.clone().unwrap_or_default().to_lowercase()));
        }
        out.push(act(50, 1, "info", "Fill in food nutrition".into(), format!("Food days undercount: {}.", parts.join("; ")), "inventory"));
    }
    for c in certifications(conn, today)? {
        match c.state.as_str() {
            "expired" => out.push(act(65, 4, "out", format!("{}'s {} has expired", c.person, c.name), format!("Expired {}.", c.expires_on.unwrap_or_default()), "skills")),
            "expiring" => out.push(act(62, 4, "low", format!("Renew {}'s {}", c.person, c.name),
                format!("Expires {} ({} days).", c.expires_on.unwrap_or_default(), c.days_left.unwrap_or(0)), "skills")),
            _ => {}
        }
    }
    for g in goals(conn, today)?.iter().filter(|g| g.status == "active") {
        if g.overdue {
            out.push(act(63, g.maslow_tier, "out", format!("Goal overdue: {}", g.title), format!("Target date {}; {:.0}% done.", g.target_date, g.progress_pct), "goals"));
        } else if g.behind {
            out.push(act(60, g.maslow_tier, "low", format!("Goal behind pace: {}", g.title),
                format!("{:.0}% done; {:.0}% expected by now.", g.progress_pct, g.expected_pct), "goals"));
        }
    }
    // Item-level cues: robustness first, then reorders.
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, c.code FROM product p JOIN category c ON c.id = p.category_id
         WHERE p.deleted = 0 AND p.active = 1 ORDER BY p.name",
    )?;
    let products = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    let lifeline_tier = |code: i64| match code {
        1 | 3 => 1,
        9 => 5,
        4 => 4,
        _ => 2,
    };
    let (mut reorder, mut incomplete) = (vec![], 0);
    for (id, name, code) in products {
        let f = inventory::flow(conn, &id, today)?;
        if f.has_spare == Some(false) {
            out.push(act(55, lifeline_tier(code), "low", format!("No spare: {name}"), "Two is one, one is none. Hold at least one spare.".into(), "inventory")
                .on(vec![(id.clone(), name.clone())], None));
        }
        if f.critical && inventory::dispersal(conn, &id)?.at_risk {
            out.push(act(54, lifeline_tier(code), "low", format!("All in one place: {name}"), "Keep some in a second location so one fire, flood or theft can't take it all.".into(), "inventory")
                .on(vec![(id.clone(), name.clone())], None));
        }
        if f.below_reorder_point {
            reorder.push((id.clone(), name.clone()));
        }
        let inc: i64 = conn.query_row("SELECT incomplete FROM product WHERE id = ?1", [&id], |r| r.get(0))?;
        incomplete += inc;
    }
    if !reorder.is_empty() {
        let names: Vec<&str> = reorder.iter().map(|(_, n)| n.as_str()).collect();
        out.push(
            act(35, 1, "low", format!("Restock {} item{}", reorder.len(), if reorder.len() == 1 { "" } else { "s" }),
                format!("Below reorder point: {}.", names.join(", ")), "inventory")
            .on(reorder.clone(), None),
        );
    }
    if incomplete > 0 {
        out.push(act(30, 1, "info", format!("Finish {incomplete} quick-saved entr{}", if incomplete == 1 { "y" } else { "ies" }),
            "Quick saves have only the essentials until finished.".into(), "inventory"));
    }
    out.sort_by(|a, b| b.leverage.cmp(&a.leverage).then(a.maslow_tier.cmp(&b.maslow_tier)).then(a.title.cmp(&b.title)));
    Ok(out)
}

pub fn dashboard(conn: &Connection, today: &str) -> Result<Dashboard, InvError> {
    let r = readiness::compute(conn, today)?;
    let needs = pathways(conn, &r)?;
    let mut top = actions(conn, &r, &needs, today)?;
    let later = top.split_off(top.len().min(7));
    Ok(Dashboard { purpose: settings(conn)?.purpose, actions: top, more_actions: later.len(), later, needs, readiness: r })
}

#[cfg(test)]
mod tests;

/// For each lifeline, the active goal doing the most for it (highest credit, then progress).
pub fn underway_by_lifeline(list: &[Underway]) -> std::collections::HashMap<String, &Underway> {
    let mut out: std::collections::HashMap<String, &Underway> = std::collections::HashMap::new();
    for u in list {
        let Some(l) = &u.lifeline else { continue };
        let better = out.get(l).is_none_or(|b| (u.credit, u.progress_pct) > (b.credit, b.progress_pct));
        if better {
            out.insert(l.clone(), u);
        }
    }
    out
}

// ----------------------------------------------------------------- who goes?

/// Readiness › Who goes? (author, 2026-12-01): an errand that serves every household on the street,
/// with who goes and a backup named beforehand. This answers the volunteer's dilemma (Nordstrom,
/// *Introduction to Game Theory*, §4.5-4.6), where each household waits for another to go.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Errand {
    pub id: String,
    pub name: String,
    pub goer: Option<String>,
    pub backup: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ErrandInput {
    pub name: String,
    pub goer: Option<String>,
    pub backup: Option<String>,
    pub notes: Option<String>,
}

pub fn errands(conn: &Connection) -> Result<Vec<Errand>, InvError> {
    let mut stmt = conn.prepare("SELECT id, name, goer, backup, notes FROM errand WHERE deleted = 0 ORDER BY sort, name")?;
    let rows = stmt.query_map([], |r| Ok(Errand { id: r.get(0)?, name: r.get(1)?, goer: r.get(2)?, backup: r.get(3)?, notes: r.get(4)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_errand(conn: &Connection, id: Option<&str>, e: &ErrandInput) -> Result<String, InvError> {
    let name = e.name.trim();
    if name.is_empty() {
        return Err(bad("Say what the errand is."));
    }
    let clean = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let (goer, backup, notes) = (clean(&e.goer), clean(&e.backup), clean(&e.notes));
    if goer.is_some() && goer.as_deref().map(str::to_lowercase) == backup.as_deref().map(str::to_lowercase) {
        return Err(bad("The backup is someone else: if the one who goes cannot, who goes then?"));
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE errand SET name=?2, goer=?3, backup=?4, notes=?5, modified_at=?6 WHERE id=?1",
                params![id, name, goer, backup, notes, now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            let sort: i64 = conn.query_row("SELECT COALESCE(MAX(sort), 0) + 1 FROM errand", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO errand (id, name, goer, backup, notes, sort, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![id, name, goer, backup, notes, sort, now],
            )?;
            id
        }
    };
    let who = goer.as_deref().unwrap_or("no one yet");
    db::log_change(conn, "errand", Some(&id), "saved", &format!("Who goes: {name}: {who}"))?;
    Ok(id)
}

pub fn delete_errand(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE errand SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}
