//! Rhythm (Phase 3): the opening digest, the weekly category rotation,
//! seasonal reviews, snoozing, tasks (`tasks`) and the compassion budget
//! (`giving`).
//!
//! The app never runs in the background (spec: Reminder cadence). Every
//! reminder is worked out fresh when the digest is asked for, from inventory,
//! profiles, goals, certifications, tasks and the calendar, the same way
//! readiness is. Only the household's decisions are stored: a reminder marked
//! done, or snoozed until a date with a reason (`reminder_ack`). Because a
//! reminder's key names the thing and, where it recurs, the period
//! ("seasonal:fall:2026"), marking it done never hides next year's.
//!
//! ```text
//! inventory, readiness, goals, certs, tasks, calendar ──► reminders ──┐
//! reminder_ack (done, snoozed) ───────────────────────────────────────┼─► digest: top 7, more, snoozed
//! last opened ────────────────────────────────────────────────────────┘    (critical, warning, rotation, info)
//! ```

pub mod giving;
pub mod tasks;
#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso};
use crate::inventory::{self, parse_date, InvError};
use crate::{planning, readiness};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month, Weekday};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

/// How many items the digest shows before "more" (spec: top 7).
pub const DIGEST_TOP: usize = 7;
/// Snoozes: up to 2 weeks; critical items no more than 3 days (spec).
pub const MAX_SNOOZE_DAYS: i64 = 14;
pub const MAX_SNOOZE_CRITICAL_DAYS: i64 = 3;
/// Days away that turn on the "while you were away" catch-up.
pub const AWAY_DAYS: i64 = 7;
/// Lots expiring this soon are a warning.
pub const EXPIRING_WITHIN_DAYS: i64 = 30;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    /// Stable identity: what the reminder is about and, if it recurs, which period.
    pub key: String,
    /// "critical" (stays until resolved), "warning" or "info".
    pub tier: String,
    /// "rotation", "seasonal", "birthday", "expired", "expiring", "water", "out",
    /// "unsecured", "weapon_check", "reorder", "spare", "cert", "goal", "task",
    /// "incomplete" or "gift".
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// Things to check, for reviews.
    pub checklist: Vec<String>,
    /// The day it became due, when known.
    pub since: Option<String>,
    /// Became due after the household last opened the app.
    pub new_since_last: bool,
    /// Screen to open, and a product to open on it.
    pub screen: String,
    pub product_id: Option<String>,
    /// Reviews can be marked done; conditions (expired, out) clear when fixed.
    pub can_done: bool,
    pub max_snooze_days: i64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snoozed {
    pub key: String,
    pub title: String,
    pub tier: String,
    pub until: String,
    pub reason: String,
    /// How many times this reminder has been snoozed in all.
    pub times: i64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Digest {
    pub today: String,
    /// The last day the app was opened before today.
    pub last_opened: Option<String>,
    pub away_days: Option<i64>,
    /// Away long enough for "while you were away": critical first, then everything new in one list.
    pub catch_up: bool,
    /// The first 7, in order.
    pub top: Vec<Reminder>,
    /// The rest, one tap away.
    pub more: Vec<Reminder>,
    /// Snoozed now: hidden from the digest, never from reports.
    pub snoozed: Vec<Snoozed>,
    pub rotation: Rotation,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rotation {
    /// The category up for review (1-9), and its name.
    pub code: i64,
    pub name: String,
    /// Reviews still owed, this week's included (0 = up to date).
    pub owed: i64,
    /// When the next week's review opens.
    pub next_on: String,
}

// ------------------------------------------------------------- settings

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), InvError> {
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![key, value, now_iso()],
    )?;
    Ok(())
}

/// Record that the app was opened today. Returns the last day it was opened
/// before today, which the digest uses for "while you were away". Opening
/// twice in one day keeps the earlier answer.
pub fn record_open(conn: &Connection, today: &str) -> Result<Option<String>, InvError> {
    let last = setting(conn, "last_opened")?;
    if last.as_deref() == Some(today) {
        return setting(conn, "previous_opened");
    }
    match &last {
        Some(l) => set_setting(conn, "previous_opened", l)?,
        None => {
            conn.execute("DELETE FROM household_setting WHERE key = 'previous_opened'", [])?;
        }
    }
    set_setting(conn, "last_opened", today)?;
    Ok(last)
}

// ------------------------------------------------------------- calendar

fn monday_of(d: Date) -> Date {
    d - Duration::days(d.weekday().number_days_from_monday() as i64)
}

fn md(year: i32, s: &str) -> Option<Date> {
    let (m, d) = s.split_once('-')?;
    let month = Month::try_from(m.parse::<u8>().ok()?).ok()?;
    let day: u8 = d.parse().ok()?;
    // Feb 29 in a common year falls on Mar 1.
    Date::from_calendar_date(year, month, day).ok().or_else(|| Date::from_calendar_date(year, Month::March, 1).ok().filter(|_| month == Month::February))
}

/// The nth (1-based) given weekday of a month.
fn nth_weekday(year: i32, month: Month, weekday: Weekday, n: u8) -> Date {
    let first = Date::from_calendar_date(year, month, 1).unwrap();
    let offset = (weekday.number_days_from_monday() as i64 - first.weekday().number_days_from_monday() as i64).rem_euclid(7);
    first + Duration::days(offset + 7 * (n as i64 - 1))
}

#[derive(Deserialize)]
struct SeasonalFile {
    overdue_days: i64,
    reviews: Vec<SeasonalSpec>,
    birthday: BirthdaySpec,
}

#[derive(Deserialize)]
struct SeasonalSpec {
    id: String,
    title: String,
    start: Option<String>,
    end: Option<String>,
    rule: Option<String>,
    #[serde(default)]
    before_days: i64,
    #[serde(default)]
    after_days: i64,
    checklist: Vec<String>,
}

#[derive(Deserialize)]
struct BirthdaySpec {
    after_days: i64,
    checklist: Vec<String>,
}

fn seasonal_file() -> SeasonalFile {
    static JSON: &str = include_str!("../../../data/reference/seasonal.json");
    serde_json::from_str(JSON).expect("data/reference/seasonal.json")
}

/// A review's window in a given year: (opens, ends).
fn window(s: &SeasonalSpec, year: i32) -> Option<(Date, Date)> {
    match s.rule.as_deref() {
        Some("second_sunday_march") => {
            let d = nth_weekday(year, Month::March, Weekday::Sunday, 2);
            Some((d - Duration::days(s.before_days), d + Duration::days(s.after_days)))
        }
        Some("first_sunday_november") => {
            let d = nth_weekday(year, Month::November, Weekday::Sunday, 1);
            Some((d - Duration::days(s.before_days), d + Duration::days(s.after_days)))
        }
        _ => Some((md(year, s.start.as_deref()?)?, md(year, s.end.as_deref()?)?)),
    }
}

// ------------------------------------------------------------ reminders

fn reminder(key: String, tier: &str, kind: &str, title: String, detail: String, screen: &str) -> Reminder {
    let max = if tier == "critical" { MAX_SNOOZE_CRITICAL_DAYS } else { MAX_SNOOZE_DAYS };
    Reminder {
        key,
        tier: tier.into(),
        kind: kind.into(),
        title,
        detail,
        checklist: vec![],
        since: None,
        new_since_last: false,
        screen: screen.into(),
        product_id: None,
        can_done: false,
        max_snooze_days: max,
    }
}

impl Reminder {
    fn since(mut self, d: Date) -> Self {
        self.since = Some(d.to_string());
        self
    }
    fn product(mut self, id: &str) -> Self {
        self.product_id = Some(id.into());
        self
    }
    fn review(mut self, checklist: Vec<String>) -> Self {
        self.checklist = checklist;
        self.can_done = true;
        self
    }
}

/// Rotation state: categories in order, the anchor week, and reviews done.
fn rotation(conn: &Connection, today: Date, save_anchor: bool) -> Result<(Rotation, Option<Reminder>), InvError> {
    let cats: Vec<(i64, String)> =
        conn.prepare("SELECT code, name FROM category ORDER BY code")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let anchor = match setting(conn, "rotation_anchor")? {
        Some(a) => parse_date(&a)?,
        None => {
            let a = monday_of(today);
            if save_anchor {
                set_setting(conn, "rotation_anchor", &a.to_string())?;
            }
            a
        }
    };
    let due = ((today - anchor).whole_days().max(0) / 7) + 1;
    let done: i64 = conn.query_row(
        "SELECT count(DISTINCT reminder_key) FROM reminder_ack WHERE reminder_key LIKE 'rotation:%' AND action = 'done' AND deleted = 0",
        [],
        |r| r.get(0),
    )?;
    let owed = (due - done).max(0);
    let (code, name) = cats[(done as usize) % cats.len().max(1)].clone();
    let next_on = anchor + Duration::weeks(due);
    let status = Rotation { code, name: name.clone(), owed, next_on: next_on.to_string() };
    if owed == 0 {
        return Ok((status, None));
    }
    let opened = anchor + Duration::weeks(done);
    let mut detail = format!("About 15 minutes: check counts, dates and condition for {name}, and fix anything that's off.");
    if owed > 1 {
        detail.push_str(&format!(" Rolled forward: {} more category review{} to catch up after this one.", owed - 1, if owed == 2 { "" } else { "s" }));
    }
    let r = reminder(format!("rotation:{done}"), "info", "rotation", format!("This week's category: {code}. {name}"), detail, "inventory")
        .since(opened)
        .review(vec![
            "Count what's on hand and correct any wrong quantities".into(),
            "Check dates; move what expires soon to the front, or give it".into(),
            "Check condition: leaks, rust, pests, dead batteries".into(),
            "Finish any quick-saved entries in this category".into(),
        ]);
    Ok((status, Some(r)))
}

fn seasonal(conn: &Connection, today: Date) -> Result<Vec<Reminder>, InvError> {
    let f = seasonal_file();
    let mut out = vec![];
    for s in &f.reviews {
        // This year's window, or last year's if it can still be overdue (a window across New Year).
        for year in [today.year() - 1, today.year()] {
            let Some((open, end)) = window(s, year) else { continue };
            if today < open || today > end + Duration::days(f.overdue_days) {
                continue;
            }
            let overdue = today > end;
            let detail = if overdue { format!("Overdue: the window closed {end}.") } else { format!("Due by {end}.") };
            out.push(
                reminder(format!("seasonal:{}:{year}", s.id), if overdue { "warning" } else { "info" }, "seasonal", s.title.clone(), detail, "dashboard")
                    .since(open)
                    .review(s.checklist.clone()),
            );
        }
    }
    // Birthdays: recalculate needs, sizes and skills.
    let mut stmt = conn.prepare(
        "SELECT id, name, birth_date FROM person WHERE deleted = 0 AND birth_date IS NOT NULL AND circle_id = 'c0000000-0000-4000-8000-000000000001'",
    )?;
    let people: Vec<(String, String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (id, name, birth) in people {
        let Ok(b) = parse_date(&birth) else { continue };
        let mmdd = format!("{:02}-{:02}", b.month() as u8, b.day());
        for year in [today.year() - 1, today.year()] {
            let Some(day) = md(year, &mmdd) else { continue };
            if day <= b || today < day || today > day + Duration::days(f.birthday.after_days + f.overdue_days) {
                continue;
            }
            let overdue = today > day + Duration::days(f.birthday.after_days);
            out.push(
                reminder(format!("birthday:{id}:{year}"), if overdue { "warning" } else { "info" }, "birthday", format!("{name}'s birthday review"),
                    format!("{name} turned {} on {day}.", year - b.year()), "household")
                .since(day)
                .review(f.birthday.checklist.clone()),
            );
        }
    }
    Ok(out)
}

/// The last usable day of a lot: use-by is the date; best-by adds the product's grace days.
pub(crate) fn last_good(expires: &str, date_type: &str, grace: i64) -> Option<Date> {
    let e = parse_date(expires).ok()?;
    match date_type {
        "use_by" => Some(e),
        "best_by" => Some(e + Duration::days(grace)),
        _ => None,
    }
}

fn stock_reminders(conn: &Connection, today: Date, today_s: &str) -> Result<Vec<Reminder>, InvError> {
    let mut out = vec![];
    // Expired and expiring lots.
    let mut stmt = conn.prepare(
        "SELECT l.id, p.id, COALESCE(p.brand || ' ', '') || p.name, c.code, l.on_hand, l.expires_on, l.date_type, p.attributes, p.unit
         FROM lot_on_hand l JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
         WHERE p.deleted = 0 AND l.on_hand > 1e-9 AND l.expires_on IS NOT NULL AND l.date_type != 'none'
         ORDER BY l.expires_on",
    )?;
    #[allow(clippy::type_complexity)]
    let lots: Vec<(String, String, String, i64, f64, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))?
        .collect::<Result<_, _>>()?;
    for (lot, pid, name, code, qty, exp, dtype, attrs, unit) in lots {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let grace = attrs.get("grace_days").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
        let Some(last) = last_good(&exp, &dtype, grace) else { continue };
        let qty = crate_fmt(qty);
        if last < today {
            // Medicine past its date, and anything past use-by, is a safety matter.
            let tier = if code == 2 || dtype == "use_by" { "critical" } else { "warning" };
            out.push(
                reminder(format!("expired:{lot}"), tier, "expired", format!("Expired: {name}"),
                    format!("{qty} {unit} past {} {exp}. Remove it, or record it under Take from stock › Expired.", if dtype == "use_by" { "use-by" } else { "best-by" }),
                    "inventory")
                .since(last + Duration::days(1))
                .product(&pid),
            );
        } else if last <= today + Duration::days(EXPIRING_WITHIN_DAYS) {
            out.push(
                reminder(format!("expiring:{lot}"), "warning", "expiring", format!("Use or give soon: {name}"),
                    format!("{qty} {unit} good through {last}. Eat it first, or give it (Giving › Near expiry)."), "inventory")
                .since(last - Duration::days(EXPIRING_WITHIN_DAYS))
                .product(&pid),
            );
        }
    }

    // Product-level: out, unsecured, below reorder point, no spare, incomplete.
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, c.code, p.critical, p.attributes, p.incomplete
         FROM product p JOIN category c ON c.id = p.category_id WHERE p.deleted = 0 AND p.active = 1 ORDER BY p.name",
    )?;
    let products: Vec<(String, String, i64, i64, String, i64)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
    let (mut incomplete, mut secured_weapons) = (0, 0);
    for (pid, name, code, critical, attrs, inc) in products {
        let attrs: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let f = inventory::flow(conn, &pid, today_s)?;
        incomplete += inc;
        if code == 5 {
            match attrs.get("secured_how").and_then(|v| v.as_str()) {
                Some("Not secured") if f.on_hand > 1e-9 => out.push(
                    reminder(format!("unsecured:{pid}"), "critical", "unsecured", format!("Not secured: {name}"),
                        "Children live in this home. Lock it in a safe, lockbox or locked cabinet, then update How it is secured.".into(), "inventory")
                    .product(&pid),
                ),
                Some(_) => secured_weapons += 1,
                None => {}
            }
        }
        if critical == 1 && f.on_hand <= 1e-9 {
            out.push(reminder(format!("out:{pid}"), "critical", "out", format!("Out: {name}"), "A critical item has none on hand.".into(), "inventory").product(&pid));
            continue;
        }
        if f.below_reorder_point {
            out.push(
                reminder(format!("reorder:{pid}"), "warning", "reorder", format!("Restock: {name}"),
                    format!("{} on hand; reorder point {}.", crate_fmt(f.on_hand), crate_fmt(f.reorder_point)), "inventory")
                .product(&pid),
            );
        }
        if f.has_spare == Some(false) {
            out.push(reminder(format!("spare:{pid}"), "warning", "spare", format!("No spare: {name}"), "Two is one, one is none.".into(), "inventory").product(&pid));
        }
    }
    if secured_weapons > 0 {
        let first = Date::from_calendar_date(today.year(), today.month(), 1).unwrap();
        out.push(
            reminder(format!("weapon_check:{}-{:02}", today.year(), today.month() as u8), "info", "weapon_check",
                "Monthly check: weapons storage still locked".into(), "Children live in this home. Check every safe, lockbox and lock.".into(), "inventory")
            .since(first)
            .review(vec!["Every firearm and its ammunition locked, keys and codes out of children's reach".into()]),
        );
    }
    if incomplete > 0 {
        out.push(reminder("incomplete".into(), "info", "incomplete", format!("Finish {incomplete} quick-saved entr{}", if incomplete == 1 { "y" } else { "ies" }),
            "Quick saves count only partly until they're finished.".into(), "inventory"));
    }

    // Water.
    let r = readiness::compute(conn, today_s)?;
    if r.members > 0 {
        match r.water.days {
            Some(d) if d < 3.0 => out.push(reminder("water:low".into(), "critical", "water",
                if r.water.stored_gal <= 1e-9 { "No stored water".into() } else { "Water: under 72 hours".into() },
                format!("{} gal stored: {:.1} days for the household.", crate_fmt(r.water.stored_gal), d), "readiness")),
            None => out.push(reminder("water:low".into(), "critical", "water", "No stored water".into(), "Store at least 3 days: 1 gallon per person per day.".into(), "readiness")),
            _ => {}
        }
    }
    Ok(out)
}

fn plan_reminders(conn: &Connection, today: Date, today_s: &str) -> Result<Vec<Reminder>, InvError> {
    let mut out = vec![];
    for c in planning::certifications(conn, today_s)? {
        match c.state.as_str() {
            "expired" => out.push(reminder(format!("cert:{}:expired", c.id), "warning", "cert", format!("{}'s {} has expired", c.person, c.name),
                format!("Expired {}.", c.expires_on.clone().unwrap_or_default()), "skills")),
            "expiring" => out.push(reminder(format!("cert:{}:expiring", c.id), "warning", "cert", format!("Renew {}'s {}", c.person, c.name),
                format!("Expires {} ({} days).", c.expires_on.clone().unwrap_or_default(), c.days_left.unwrap_or(0)), "skills")),
            _ => {}
        }
    }
    for g in planning::goals(conn, today_s)?.into_iter().filter(|g| g.status == "active") {
        if g.overdue {
            out.push(reminder(format!("goal:{}:overdue", g.id), "warning", "goal", format!("Goal overdue: {}", g.title),
                format!("Target {}; {:.0}% done.", g.target_date, g.progress_pct), "goals"));
        } else if g.behind {
            out.push(reminder(format!("goal:{}:behind", g.id), "warning", "goal", format!("Goal behind pace: {}", g.title),
                format!("{:.0}% done; {:.0}% expected by now.", g.progress_pct, g.expected_pct), "goals"));
        }
        if g.checkin_due {
            // Keyed by the next date, so a snoozed check-in returns at the next one.
            out.push(reminder(format!("goal:{}:checkin:{}", g.id, g.next_checkin.clone().unwrap_or_default()), "info", "goal", format!("Check in on goal: {}", g.title),
                format!("{:.0}% done. Update its progress and mark it checked in on the Goals screen.", g.progress_pct), "goals"));
        }
    }
    for t in tasks::tasks(conn, today_s)?.into_iter().filter(|t| t.due) {
        let due = t.next_due.clone().unwrap_or_default();
        let r = reminder(format!("task:{}:{due}", t.id), if t.overdue { "warning" } else { "info" }, "task",
            format!("{}: {}", if t.overdue { "Overdue task" } else { "Task due" }, t.name), format!("Due {due}. Run it from Tasks to post what it uses."), "tasks");
        out.push(match parse_date(&due) {
            Ok(d) => r.since(d),
            Err(_) => r,
        });
    }
    let pending: Vec<(String, String, String)> = conn
        .prepare("SELECT id, recipient, given_on FROM gift WHERE status = 'pending' AND deleted = 0 ORDER BY given_on")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, to, on) in pending {
        let r = reminder(format!("gift:{id}"), "info", "gift", format!("Gift to {to} awaits approval"),
            "A head of household approves gifts from surplus (Giving).".into(), "giving");
        out.push(match parse_date(&on) {
            Ok(d) => r.since(d),
            Err(_) => r,
        });
    }
    let _ = today;
    Ok(out)
}

fn crate_fmt(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{x:.2}").trim_end_matches('0').to_string() }
}

/// Every reminder due today, before snoozes and done marks are applied.
pub fn all_reminders(conn: &Connection, today_s: &str) -> Result<(Vec<Reminder>, Rotation), InvError> {
    let today = parse_date(today_s)?;
    let (rot, rot_r) = rotation(conn, today, false)?;
    let mut all = stock_reminders(conn, today, today_s)?;
    all.extend(plan_reminders(conn, today, today_s)?);
    all.extend(rot_r);
    all.extend(seasonal(conn, today)?);
    all.extend(crate::knowledge::binder::reminder(conn)?);
    all.extend(crate::emergency::drill_reminders(conn, today_s)?);
    if crate::emergency::is_active(conn) {
        crate::emergency::escalate(&mut all);
    }
    Ok((all, rot))
}

fn rank(r: &Reminder) -> u8 {
    match (r.tier.as_str(), r.kind.as_str()) {
        ("critical", _) => 0,
        ("warning", _) => 1,
        (_, "rotation") => 2, // spec: critical, then warnings, then this week's category
        _ => 3,
    }
}

/// The opening digest for `today`, given the last day the app was opened before it.
pub fn digest(conn: &Connection, today_s: &str, last_opened: Option<&str>) -> Result<Digest, InvError> {
    let today = parse_date(today_s)?;
    // Fix the rotation's starting week the first time a digest is made.
    rotation(conn, today, true)?;
    let (all, rot) = all_reminders(conn, today_s)?;

    let done: std::collections::HashSet<String> = conn
        .prepare("SELECT reminder_key FROM reminder_ack WHERE action = 'done' AND deleted = 0")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let snoozes = active_snoozes(conn, today_s)?;

    let last = last_opened.and_then(|l| parse_date(l).ok());
    let away = last.map(|l| (today - l).whole_days());
    let catch_up = away.is_some_and(|a| a >= AWAY_DAYS);

    let mut showing = vec![];
    let mut snoozed = vec![];
    for mut r in all {
        if done.contains(&r.key) {
            continue;
        }
        if let Some(s) = snoozes.iter().find(|s| s.key == r.key) {
            snoozed.push(Snoozed { title: r.title.clone(), tier: r.tier.clone(), ..s.clone() });
            continue;
        }
        r.new_since_last = match (last, r.since.as_deref().and_then(|s| parse_date(s).ok())) {
            (Some(l), Some(s)) => s > l,
            _ => false,
        };
        showing.push(r);
    }
    // Critical, then warnings, then this week's category, then the rest; oldest first within each.
    // After time away: critical first, then everything new in one combined list, then the rest.
    showing.sort_by(|a, b| {
        let away_rank = |r: &Reminder| if !catch_up || r.tier == "critical" { 0 } else if r.new_since_last { 1 } else { 2 };
        away_rank(a)
            .cmp(&away_rank(b))
            .then(rank(a).cmp(&rank(b)))
            .then(a.since.clone().unwrap_or_default().cmp(&b.since.clone().unwrap_or_default()))
            .then(a.title.cmp(&b.title))
    });
    let more = showing.split_off(showing.len().min(DIGEST_TOP));
    Ok(Digest {
        today: today_s.into(),
        last_opened: last_opened.map(String::from),
        away_days: away,
        catch_up,
        top: showing,
        more,
        snoozed,
        rotation: rot,
    })
}

/// Open the app: record today, and build the digest against the previous opening.
pub fn open_digest(conn: &Connection, today: &str) -> Result<Digest, InvError> {
    let last = record_open(conn, today)?;
    digest(conn, today, last.as_deref())
}

// --------------------------------------------------------- done and snooze

fn active_snoozes(conn: &Connection, today: &str) -> Result<Vec<Snoozed>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT a.reminder_key, a.title, a.tier, a.until, a.reason,
                (SELECT count(*) FROM reminder_ack b WHERE b.reminder_key = a.reminder_key AND b.action = 'snooze' AND b.deleted = 0)
         FROM reminder_ack a
         WHERE a.action = 'snooze' AND a.deleted = 0 AND a.until > ?1
           AND a.on_date = (SELECT max(on_date) FROM reminder_ack c WHERE c.reminder_key = a.reminder_key AND c.action = 'snooze' AND c.deleted = 0)",
    )?;
    let rows = stmt
        .query_map([today], |r| Ok(Snoozed { key: r.get(0)?, title: r.get(1)?, tier: r.get(2)?, until: r.get(3)?, reason: r.get(4)?, times: r.get(5)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    // One row per key (two snoozes on the same day: keep the later until).
    let mut out: Vec<Snoozed> = vec![];
    for s in rows {
        match out.iter_mut().find(|x| x.key == s.key) {
            Some(x) if s.until > x.until => *x = s,
            Some(_) => {}
            None => out.push(s),
        }
    }
    Ok(out)
}

fn find(conn: &Connection, key: &str, today: &str) -> Result<Reminder, InvError> {
    let (all, _) = all_reminders(conn, today)?;
    all.into_iter().find(|r| r.key == key).ok_or_else(|| bad("That reminder no longer applies."))
}

/// Snooze a reminder for `days` with a short reason. Up to 2 weeks;
/// critical items no more than 3 days. Every snooze is kept for reports.
pub fn snooze(conn: &Connection, key: &str, days: i64, reason: &str, today: &str) -> Result<String, InvError> {
    let r = find(conn, key, today)?;
    let reason = reason.trim();
    if reason.chars().count() < 3 {
        return Err(bad("Give a short reason for the snooze."));
    }
    if days < 1 {
        return Err(bad("Snooze for at least 1 day."));
    }
    if days > r.max_snooze_days {
        return Err(bad(&if r.tier == "critical" {
            format!("Critical items can be snoozed for no more than {MAX_SNOOZE_CRITICAL_DAYS} days.")
        } else {
            format!("Snooze for no more than {MAX_SNOOZE_DAYS} days.")
        }));
    }
    let until = (parse_date(today)? + Duration::days(days)).to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO reminder_ack (id, reminder_key, title, tier, action, on_date, until, reason, created_at, modified_at)
         VALUES (?1, ?2, ?3, ?4, 'snooze', ?5, ?6, ?7, ?8, ?8)",
        params![new_id(), key, r.title, r.tier, today, until, reason, now],
    )?;
    db::log_change(conn, "reminder", None, "snoozed", &format!("Snoozed until {until}: {} ({reason})", r.title))?;
    Ok(until)
}

/// Mark a review done (rotation, seasonal, birthday, monthly weapons check).
/// Conditions such as an expired lot clear only when fixed.
pub fn mark_done(conn: &Connection, key: &str, today: &str) -> Result<(), InvError> {
    let r = find(conn, key, today)?;
    if !r.can_done {
        return Err(bad("This clears by itself once it's fixed; it can be snoozed but not marked done."));
    }
    let now = now_iso();
    conn.execute(
        "INSERT INTO reminder_ack (id, reminder_key, title, tier, action, on_date, created_at, modified_at)
         VALUES (?1, ?2, ?3, ?4, 'done', ?5, ?6, ?6)",
        params![new_id(), key, r.title, r.tier, today, now],
    )?;
    db::log_change(conn, "reminder", None, "done", &format!("Done: {}", r.title))?;
    Ok(())
}

// ---------------------------------------------------------------- report

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnoozeRecord {
    pub key: String,
    pub title: String,
    pub tier: String,
    pub times: i64,
    /// Snoozed more than once: the "rule beating" trap (spec: Systems-thinking review).
    pub repeated: bool,
    /// Still snoozed today, until this date.
    pub active_until: Option<String>,
    /// Every snooze: (on, until, reason), newest first.
    pub history: Vec<(String, String, String)>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoweredTarget {
    pub on: String,
    pub summary: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HonestyReport {
    pub snoozes: Vec<SnoozeRecord>,
    pub repeated: usize,
    /// Lowered targets (drift to low performance).
    pub lowered_targets: Vec<LoweredTarget>,
}

/// Snoozes and lowered targets, kept visible so scores stay honest.
pub fn honesty_report(conn: &Connection, today: &str) -> Result<HonestyReport, InvError> {
    let mut stmt = conn.prepare(
        "SELECT reminder_key, title, tier, on_date, until, reason FROM reminder_ack
         WHERE action = 'snooze' AND deleted = 0 ORDER BY on_date DESC, created_at DESC",
    )?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, String, String)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
    let mut out: Vec<SnoozeRecord> = vec![];
    for (key, title, tier, on, until, reason) in rows {
        let active = (until.as_str() > today).then(|| until.clone());
        match out.iter_mut().find(|x| x.key == key) {
            Some(x) => {
                x.times += 1;
                x.history.push((on, until, reason));
                if x.active_until.is_none() {
                    x.active_until = active;
                }
            }
            None => out.push(SnoozeRecord { key, title, tier, times: 1, repeated: false, active_until: active, history: vec![(on, until, reason)] }),
        }
    }
    for x in &mut out {
        x.repeated = x.times > 1;
    }
    out.sort_by(|a, b| b.times.cmp(&a.times).then(a.title.cmp(&b.title)));
    let lowered = conn
        .prepare("SELECT substr(occurred_at, 1, 10), summary FROM change_log WHERE action = 'target_lowered' ORDER BY occurred_at DESC")?
        .query_map([], |r| Ok(LoweredTarget { on: r.get(0)?, summary: r.get(1)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(HonestyReport { repeated: out.iter().filter(|x| x.repeated).count(), snoozes: out, lowered_targets: lowered })
}
