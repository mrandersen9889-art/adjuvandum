//! Reports (Phase 8; spec, "Reports"). Thirteen one-page reports, each built
//! once as a `Report` and then shown three ways from that one template:
//!
//! ```text
//! build(conn, key) ──► Report { needs action first, sections (tables), trend }
//!                        ├─► the Reports screen (JSON)
//!                        ├─► csv::bytes()   UTF-8 with a byte order mark, ISO dates
//!                        ├─► pdf::bytes()   grayscale, US Letter, prints on light paper
//!                        └─► html()         for the print dialog and the binder
//! snapshot ──► monthly summary (and daily during an emergency) ──► trend lines
//! ```
//!
//! "Little noise": every report opens with exceptions only (what needs action);
//! the full detail follows.

pub mod build;
pub mod build2;
pub mod matters;
pub mod csv;
pub mod pdf;
pub mod thresholds;
pub mod build3;
pub mod build4;
pub mod build5;
pub mod build6;
pub mod build7;
pub mod build8;
#[cfg(test)]
mod tests;

use crate::db::{new_id, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ------------------------------------------------------------------- model

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub columns: Vec<String>,
    /// Columns holding numbers (right-aligned).
    pub numeric: Vec<bool>,
    pub rows: Vec<Vec<String>>,
    /// Cells that link to the screen their figure comes from (batch R).
    pub links: Vec<CellLink>,
}

/// One table cell that links to a screen: on screen a button, in print plain text.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CellLink {
    pub row: usize,
    pub col: usize,
    pub screen: String,
    /// A Library book this cell opens (its guide id), when the link is to a book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
}

/// A practical action for what needs action (batch R): where it is done, and
/// the goal it can become with "Create Goal".
#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Rec {
    pub text: String,
    /// The screen where it is fixed, or where the figure comes from.
    pub screen: Option<String>,
    /// That screen's name, for print, PDF and CSV.
    pub place: Option<String>,
    /// The goal "Create Goal" makes; None when a goal wouldn't fit (an approval, a setting).
    pub goal: Option<String>,
    pub goal_kind: String,
    pub maslow_tier: u8,
    /// What happens if nothing changes: the exception that led here.
    pub because: String,
    /// For a goal whose progress counts itself (e.g. "share:<skill>|<person>"), and its target.
    pub measure: Option<String>,
    pub target_amount: Option<f64>,
    pub target_unit: Option<String>,
}

/// Screen names, matching the sidebar (src/lib/stores/nav.svelte.ts).
pub fn screen_name(id: &str) -> &'static str {
    match id {
        "dashboard" => "Dashboard",
        "household" => "Household",
        "inventory" => "Inventory",
        "skills" => "Skills",
        "goals" => "Goals",
        "tasks" => "Tasks",
        "giving" => "Giving",
        "readiness" => "Readiness",
        "library" => "Library",
        "relationships" => "Relationships",
        "plans" => "Emergency Plans",
        "emergency" => "Emergency home",
        "bugout" => "Bug out",
        "kits" => "Kits",
        "testrun" => "Hunker-Down Test",
        "risk" => "Risk",
        "meals" => "Meals",
        "bugouttest" => "Bug-Out Test",
        "network" => "Network",
        "reports" => "Reports",
        "settings" => "Settings",
        "medicines" => "Medicines",
        "shopping" => "Shopping trip",
        "about" => "About",
        "community" => "Village",
        "fellowship" => "Fellowship",
        "villageguide" => "How the Village works",
        _ => "",
    }
}

/// A recommendation done on `screen`. `goal`: the goal title, or None for no goal button.
pub fn rec(text: impl Into<String>, screen: &str, goal: Option<String>) -> Rec {
    Rec {
        text: text.into(),
        screen: Some(screen.to_string()),
        place: Some(screen_name(screen).to_string()),
        goal,
        goal_kind: "other".into(),
        maslow_tier: 2,
        because: String::new(),
        measure: None,
        target_amount: None,
        target_unit: None,
    }
}

impl Rec {
    pub fn kind(mut self, k: &str) -> Rec {
        self.goal_kind = k.into();
        self
    }
    pub fn tier(mut self, t: u8) -> Rec {
        self.maslow_tier = t;
        self
    }
}

/// "All is well" when nothing needs action (the author's wording, 2026-11-23).
pub const ALL_WELL: &str = "All is well. Maintain current discipline.";

impl Table {
    pub fn new(columns: &[&str], numeric: &[bool]) -> Table {
        Table { columns: columns.iter().map(|c| c.to_string()).collect(), numeric: numeric.to_vec(), rows: vec![], links: vec![] }
    }
    pub fn row(&mut self, cells: Vec<String>) {
        self.rows.push(cells);
    }
    /// Link a cell of the last row added to the screen its figure comes from.
    pub fn link_last(&mut self, col: usize, screen: &str) {
        if let Some(row) = self.rows.len().checked_sub(1) {
            self.links.push(CellLink { row, col, screen: screen.into(), guide: None });
        }
    }
    /// Link a cell of the last row added to a Library book, by its manifest key.
    pub fn link_book(&mut self, col: usize, key: &str) {
        if let Some(row) = self.rows.len().checked_sub(1) {
            self.links.push(CellLink { row, col, screen: "library".into(), guide: Some(crate::knowledge::seed_id(key)) });
        }
    }
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub title: String,
    /// A sentence or two under the title.
    pub note: Option<String>,
    /// Plain lines (bullets).
    pub lines: Vec<String>,
    pub table: Option<Table>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub label: String,
    /// [local date, value], oldest first.
    pub points: Vec<(String, f64)>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trend {
    pub title: String,
    pub unit: String,
    pub series: Vec<Series>,
    /// "Since last month" for each series: [label, change], when there are two snapshots.
    pub since_last: Vec<(String, f64)>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub key: String,
    pub title: String,
    pub group: String,
    pub made_on: String,
    /// One sentence: what the report is for.
    pub purpose: String,
    /// What needs action, shown first. Empty = nothing needs action.
    pub exceptions: Vec<String>,
    pub sections: Vec<Section>,
    pub trend: Option<Trend>,
    /// Sources for any figure that rests on one.
    pub sources: Vec<String>,
    /// "How to read this": what it shows, how to read its figures, what to do (batch A).
    pub how_to_read: Vec<String>,
    /// Practical actions for what needs action, beside it (batch R). Empty = all is well.
    pub recommendations: Vec<Rec>,
}

impl Report {
    /// Something needs action, and what to do about it. The same action for
    /// several exceptions is listed once.
    pub fn need(&mut self, exception: impl Into<String>, mut r: Rec) {
        let e = exception.into();
        if r.because.is_empty() {
            r.because = e.clone();
        }
        self.exceptions.push(e);
        self.recommend(r);
    }
    pub fn recommend(&mut self, r: Rec) {
        if !self.recommendations.iter().any(|x| x.text == r.text) {
            self.recommendations.push(r);
        }
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReportInfo {
    pub key: String,
    pub title: String,
    pub group: String,
    pub shows: String,
    /// Printed in the grid-down binder.
    pub binder: bool,
}

/// The reports: the spec's twelve, snoozes and lowered targets, and batch A's four.
pub const REPORTS: &[(&str, &str, &str, &str, bool)] = &[
    ("readiness", "Readiness dashboard", "Readiness", "Maslow tiers, milestone badges, days of coverage (normal and reduced rations), weak and strong points", true),
    ("testrun", "Hunker-Down Test and Emergency", "Readiness", "How long every system lasts, weak points, givable amount, what to fix first", false),
    ("nutrition", "Nutrition", "Readiness", "Calories and macros, micronutrients, fat quality, shelf-stable vs. power-dependent days", false),
    ("expiry", "Expiry and rotation", "Readiness", "What expires in 30, 90 and 365 days; eat or give first; the waste log", false),
    ("shopping", "Shopping list", "Planning", "Sorted by Maslow tier and goal pace", false),
    ("goals", "Goals and budget", "Planning", "Progress per goal, resources per month against plan, ahead or behind", false),
    ("skills", "Skills and certifications", "Planning", "Each person's levels, practice, expiring certificates", false),
    ("giving", "Compassion budget", "Planning", "Givable now, reserve status, giving history", false),
    ("locations", "Inventory by location", "Household", "What is where; audits and evacuation grab lists", true),
    ("longevity", "Longevity and maintenance", "Household", "Repairs, upcoming maintenance, weakest items to upgrade", false),
    ("medical", "Medicines and medical safety", "Household", "Each person's medicines and supplements, the dosing schedule, children's doses from published tables, allergies and herb warnings", true),
    ("plans", "Emergency plans and drills", "Household", "Meeting places, contacts, communications plan, drill log", true),
    ("calling", "Calling lists", "Household", "The household in order and who each child stays with, then the bridges and wider circles, with phones, radios and channels", false),
    ("honesty", "Snoozes and lowered targets", "Household", "Reminders put off more than once and targets lowered, so readiness stays honest", false),
    ("redundancies", "Redundancies", "Household", "Backups for every duty and need, more for the vital ones", false),
    ("chiefs", "Too Many Chiefs", "Household", "Two leads for one duty, or more people in charge than the household needs", false),
    ("memory", "In Memory", "Household", "Those who have died: last assignments, ties, and what is still to take up", false),
    ("judgments", "Judgments and thresholds", "Household", "Every threshold the app uses, where it comes from, and which you can change", false),
    ("cascades", "Cascades", "Complexity", "If power, water, fuel, a service or a person fails, what fails next; and what backups keep running", false),
    ("diversity", "Diversity of sources", "Complexity", "How varied the ways are that meet each need (Shannon's index)", false),
    ("resilience", "Specified and general resilience", "Complexity", "Readiness for the named disasters, and for the ones nobody foresaw", false),
    ("practice", "Practice loop", "Complexity", "Drill times over time: is practice making the household faster?", false),
    ("tipping", "Tipping points", "Complexity", "Days of margin before each lifeline fails, and the trigger lines to watch", false),
    ("orientation", "Welcome and Orientation", "Household", "Each person's roles from an inconvenience to starting over, who covers what, idleness, and specialties to share", false),
    ("domains", "Kinds of situation", "Complexity", "Clear, complicated, complex or chaotic: what the household has met, and whether its plans fit", false),
    // Batch E (author, 2026-11-24).
    ("core", "80/20: the core 20%", "Readiness", "The Rule of Threes core (shelter, clothing and fire; water; first aid; communication and a plan; power and light) beside the days covered, then the supporting 80%", true),
    ("after", "After the emergency", "Readiness", "The latest emergency day by day: supplies run down, what was used, who helped, the review and its lessons", false),
    ("principles", "The Eight Principles", "Principles", "All eight principles, each scored 0-100 with its parts and described in words", false),
    ("p_systems", "Systems Thinking (Prudence)", "Principles", "Lifelines measured, systems mapped, vital failures backed up, plans written", false),
    ("p_resilience", "Resilience (Fortitude)", "Principles", "The weakest lifeline against the target, specified resilience, drills practiced", false),
    ("p_antifragility", "Antifragility (Temperance)", "Principles", "Chosen stresses, lessons kept, drills getting faster", false),
    ("p_community", "Communitarianism (Charity and Justice)", "Principles", "Giving, the reserve, help given and received, goods to share", false),
    ("p_ecology", "Ecological Systems (Piety)", "Principles", "The layers of the Social Map, institutions, the calling order", false),
    ("p_network", "Network Science (Affability)", "Principles", "Tested ties, bridges, balance, single points of failure", false),
    ("p_complexity", "Complexity Science (Humility)", "Principles", "Specified and general resilience, situations named in reviews", false),
    ("p_gametheory", "Game Theory (Gratitude)", "Principles", "Reciprocity, assurance, focal points, something to offer", false),
    ("reciprocity", "Reciprocity", "Game theory", "Good returned for good: help given and received with each tie", false),
    ("assurance", "Assurance (the stag hunt)", "Game theory", "Who the plans rely on outside the household, and whether each is confirmed", false),
    ("maximin", "Worst cases (maximin)", "Game theory", "Each scenario's earliest failure at worst, and the weakest worst case", false),
    // Risk (author, 2026-12-07).
    ("bugout_runs", "Bug-Out Test runs", "Readiness", "Every Bug-Out Test run with its two answers, leaving right now and with time to get ready: is leaving getting safer?", false),
    ("meals", "Meals and rations", "Readiness", "What each person ate, day over day, against their need and the 2/3 floor: the last 7 days and the whole latest emergency", false),
    ("risk", "Risk", "Readiness", "Every risk biggest first: likelihood, severity, response, owner and next step, against the household's tolerance; how each adult weighs risk", false),
    ("focal", "Focal points", "Game theory", "Meeting points and defaults everyone would choose without a word", true),
    ("bargaining", "Bargaining position", "Game theory", "What the household brings, what it lacks, and how long it holds without a trade", false),
    ("barter", "Negotiation and barter", "Game theory", "What to offer and seek, reference values, the just price, and settling a quarrel", false),
    // Batch G (author, 2026-11-25): "it is imperative to know if we can protect ourselves and advance our interests."
    ("defense", "Defense and security readiness", "Readiness", "Who knows what in defense, tactics, rescue, logistics and intelligence; the gaps; trusted help outside; the means on hand, kept safely", false),
    // Phase 9 stage 2: the village, around the Eight Principles (intake E16).
    ("village_coverage", "Village coverage", "Village", "Every lifeline across the village: days each household holds, as last shared", false),
    ("village_gaps", "Gaps no one covers", "Village", "Lifelines no household holds soundly, and vital roles no one has taken up", false),
    ("village_fill", "Who can fill whose gap", "Village", "Each household's gaps beside the households that could fill them, and open requests", false),
    ("village_solidarity", "Solidarity and Subsidiarity", "Village", "Each household on its own for 72 hours first; then help both ways, nearest first", false),
    ("village_swot", "Village SWOT", "Village", "Strengths, weaknesses, opportunities and threats of the whole village, for each scenario", false),
    ("village_sim", "Village simulation (Monte Carlo)", "Village", "2,000 runs of each emergency: who lasts alone, who lasts with neighbors' leftovers shared, who runs out first", false),
    // Stewardship (author, 2026-11-30; docs/proposals/stewards-ledger.md §9).
    ("s_position", "Statement of position", "Stewardship", "What the household holds today beside the last close: items, replacement value, water, days, skills and ties", false),
    ("s_flows", "Statement of flows", "Stewardship", "What came in and went out this period, item by item, and the money spent on preparedness", false),
    ("s_reconcile", "Reconciliation", "Stewardship", "Counts of the shelves against the records; differences found, resolved and still open; where things drift", false),
    ("s_budget", "Budget, in every resource", "Stewardship", "Hours, money, stores and goodwill this period: the budget, what the goals ask, and what happened", false),
    ("s_report", "Steward's report", "Stewardship", "One page for the binder: the period in brief, closed by both heads together", false),
    ("village_principles", "The Eight Principles in the Village", "Village", "Each principle scored at the scale of the village, with its parts", false),
];

pub fn list() -> Vec<ReportInfo> {
    REPORTS
        .iter()
        .map(|(k, t, g, s, b)| ReportInfo { key: k.to_string(), title: t.to_string(), group: g.to_string(), shows: s.to_string(), binder: *b })
        .collect()
}

/// The household's favorite reports (batch G), in the order they were starred.
/// Kept in household_setting 'report_favorites'; a key no longer in REPORTS is dropped.
pub fn favorites(conn: &Connection) -> Result<Vec<String>, InvError> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM household_setting WHERE key = 'report_favorites'", [], |r| r.get(0))
        .optional()?;
    let keys: Vec<String> = raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    Ok(keys.into_iter().filter(|k| REPORTS.iter().any(|r| r.0 == k)).collect())
}

/// Star or unstar a report; returns the favorites as they now stand.
pub fn set_favorite(conn: &Connection, key: &str, on: bool) -> Result<Vec<String>, InvError> {
    info(key)?;
    let mut keys = favorites(conn)?;
    keys.retain(|k| k != key);
    if on {
        keys.push(key.to_string());
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('report_favorites', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![serde_json::to_string(&keys).unwrap(), now_iso()],
    )?;
    Ok(keys)
}

pub fn info(key: &str) -> Result<ReportInfo, InvError> {
    list().into_iter().find(|r| r.key == key).ok_or_else(|| InvError::Invalid("Unknown report.".into()))
}

// --------------------------------------------------------------- snapshots

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub food_days: Option<f64>,
    pub food_days_reduced: Option<f64>,
    pub water_days: Option<f64>,
    /// Lifeline id → days (None = not measured).
    pub lifelines: BTreeMap<String, Option<f64>>,
    /// Category name → containers on hand.
    pub categories: BTreeMap<String, f64>,
    pub goals_active: usize,
    pub goals_behind: usize,
    pub goal_progress_pct: Option<f64>,
    /// Items thrown out (spoiled, expired, broken, lost, stolen) in the 30 days before.
    pub waste_30d: f64,
}

/// What the household has now, in summary.
pub fn summarize(conn: &Connection, today: &str) -> Result<Snapshot, InvError> {
    let r = crate::readiness::compute(conn, today)?;
    let mut categories = BTreeMap::new();
    for (name, qty) in conn
        .prepare(
            "SELECT c.name, COALESCE(SUM(l.on_hand), 0) FROM category c
             LEFT JOIN product p ON p.category_id = c.id AND p.deleted = 0
             LEFT JOIN lot_on_hand l ON l.product_id = p.id
             WHERE c.deleted = 0 GROUP BY c.id ORDER BY c.code",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?
    {
        categories.insert(name, (qty * 100.0).round() / 100.0);
    }
    let goals = crate::planning::goals(conn, today)?;
    let active: Vec<_> = goals.iter().filter(|g| g.status == "active").collect();
    let since = (crate::inventory::parse_date(today)? - time::Duration::days(30)).to_string();
    let waste_30d: f64 = conn.query_row(
        "SELECT COALESCE(SUM(quantity), 0) FROM stock_reduction WHERE deleted = 0 AND reason IN ('spoiled', 'expired', 'broken', 'lost', 'stolen') AND occurred_on > ?1",
        [&since],
        |r| r.get(0),
    )?;
    let round = |x: Option<f64>| x.map(|d| (d * 10.0).round() / 10.0);
    Ok(Snapshot {
        food_days: round(r.shelf_stable.calories_and_macros.days),
        food_days_reduced: round(r.shelf_stable.calories_and_macros.reduced_days),
        water_days: round(r.water.days),
        lifelines: r.lifelines.iter().map(|l| (l.id.clone(), round(l.days))).collect(),
        categories,
        goals_active: active.len(),
        goals_behind: active.iter().filter(|g| g.behind || g.overdue).count(),
        goal_progress_pct: (!active.is_empty()).then(|| (active.iter().map(|g| g.progress_pct).sum::<f64>() / active.len() as f64).round()),
        waste_30d,
    })
}

/// Take what is due: this month's snapshot if none yet, and today's during an
/// emergency. Called once when the app opens (and on the emergency screen), so
/// nothing runs in the background. Returns how many were taken.
pub fn take_due(conn: &Connection, today: &str) -> Result<usize, InvError> {
    let month = &today[..7];
    let have_month: Option<String> =
        conn.query_row("SELECT id FROM snapshot WHERE kind = 'monthly' AND substr(taken_on, 1, 7) = ?1", [month], |r| r.get(0)).optional()?;
    let emergency = crate::emergency::is_active(conn);
    let have_day: Option<String> = conn.query_row("SELECT id FROM snapshot WHERE kind = 'daily' AND taken_on = ?1", [today], |r| r.get(0)).optional()?;
    let need_month = have_month.is_none();
    let need_day = emergency && have_day.is_none();
    if !need_month && !need_day {
        return Ok(0);
    }
    let data = serde_json::to_string(&summarize(conn, today)?).unwrap();
    let mut n = 0;
    for (kind, due) in [("monthly", need_month), ("daily", need_day)] {
        if due {
            conn.execute(
                "INSERT OR IGNORE INTO snapshot (id, kind, taken_on, data, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![new_id(), kind, today, data, now_iso()],
            )?;
            n += 1;
        }
    }
    Ok(n)
}

/// Snapshots of one kind, oldest first, at most `limit` (the latest ones).
pub fn snapshots(conn: &Connection, kind: &str, limit: usize) -> Result<Vec<(String, Snapshot)>, InvError> {
    let mut rows: Vec<(String, Snapshot)> = conn
        .prepare("SELECT taken_on, data FROM snapshot WHERE kind = ?1 ORDER BY taken_on DESC LIMIT ?2")?
        .query_map(params![kind, limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(d, j)| (d, serde_json::from_str(&j).unwrap_or_default()))
        .collect();
    rows.reverse();
    Ok(rows)
}

/// A trend from the monthly snapshots: one series per (label, value picker).
pub fn trend(conn: &Connection, title: &str, unit: &str, pick: &[(&str, &dyn Fn(&Snapshot) -> Option<f64>)]) -> Result<Option<Trend>, InvError> {
    let snaps = snapshots(conn, "monthly", 24)?;
    if snaps.is_empty() {
        return Ok(None);
    }
    let series: Vec<Series> = pick
        .iter()
        .map(|(label, f)| Series { label: label.to_string(), points: snaps.iter().filter_map(|(d, s)| f(s).map(|v| (d.clone(), v))).collect() })
        .filter(|s| !s.points.is_empty())
        .collect();
    if series.is_empty() {
        return Ok(None);
    }
    let since_last = series
        .iter()
        .filter(|s| s.points.len() >= 2)
        .map(|s| (s.label.clone(), ((s.points[s.points.len() - 1].1 - s.points[s.points.len() - 2].1) * 10.0).round() / 10.0))
        .collect();
    Ok(Some(Trend { title: title.into(), unit: unit.into(), series, since_last }))
}

// ------------------------------------------------------------------ html

/// A recommendation as plain text: "Do this (on Inventory)."
pub fn rec_line(x: &Rec) -> String {
    match x.place.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => format!("{} (on {p})", x.text.trim_end_matches('.')),
        None => x.text.clone(),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The report as a page for the print dialog and the binder: grayscale, on light paper.
pub fn html_body(r: &Report) -> String {
    let mut h = format!("<section class=\"report\"><h1>{}</h1><p class=\"meta\">{} · made {}</p><p>{}</p>", esc(&r.title), esc(&r.group), esc(&r.made_on), esc(&r.purpose));
    if !r.how_to_read.is_empty() {
        h.push_str("<p class=\"meta\"><b>How to read this:</b> ");
        h.push_str(&r.how_to_read.iter().map(|l| esc(l)).collect::<Vec<_>>().join(" "));
        h.push_str("</p>");
    }
    h.push_str("<h2>Needs action</h2>");
    if r.exceptions.is_empty() {
        h.push_str(&format!("<p>{}</p>", ALL_WELL));
    } else {
        h.push_str("<ul>");
        for e in &r.exceptions {
            h.push_str(&format!("<li>{}</li>", esc(e)));
        }
        h.push_str("</ul>");
        if !r.recommendations.is_empty() {
            h.push_str("<h2>Recommendations</h2><ol>");
            for x in &r.recommendations {
                h.push_str(&format!("<li>{}</li>", esc(&rec_line(x))));
            }
            h.push_str("</ol>");
        }
    }
    if let Some(t) = &r.trend {
        h.push_str(&format!("<h2>{}</h2>", esc(&t.title)));
        for s in &t.series {
            let pts: Vec<String> = s.points.iter().map(|(d, v)| format!("{d}: {v} {}", t.unit)).collect();
            h.push_str(&format!("<p><strong>{}</strong>: {}</p>", esc(&s.label), esc(&pts.join("; "))));
        }
    }
    for s in &r.sections {
        h.push_str(&format!("<h2>{}</h2>", esc(&s.title)));
        if let Some(n) = &s.note {
            h.push_str(&format!("<p class=\"note\">{}</p>", esc(n)));
        }
        if !s.lines.is_empty() {
            h.push_str("<ul>");
            for l in &s.lines {
                h.push_str(&format!("<li>{}</li>", esc(l)));
            }
            h.push_str("</ul>");
        }
        if let Some(t) = &s.table {
            h.push_str("<table><thead><tr>");
            for (i, c) in t.columns.iter().enumerate() {
                let num = t.numeric.get(i).copied().unwrap_or(false);
                h.push_str(&format!("<th{}>{}</th>", if num { " class=\"num\"" } else { "" }, esc(c)));
            }
            h.push_str("</tr></thead><tbody>");
            for row in &t.rows {
                h.push_str("<tr>");
                for (i, c) in row.iter().enumerate() {
                    let num = t.numeric.get(i).copied().unwrap_or(false);
                    h.push_str(&format!("<td{}>{}</td>", if num { " class=\"num\"" } else { "" }, esc(c)));
                }
                h.push_str("</tr>");
            }
            h.push_str("</tbody></table>");
        }
    }
    if !r.sources.is_empty() {
        h.push_str("<h2>Sources</h2><ol>");
        for s in &r.sources {
            h.push_str(&format!("<li>{}</li>", esc(s)));
        }
        h.push_str("</ol>");
    }
    h.push_str("</section>");
    h
}

pub const PRINT_CSS: &str = "body{font-family:'Atkinson Hyperlegible',Arial,Helvetica,sans-serif;color:#000;background:#fff;font-size:10.5pt;margin:0.6in}
h1{font-size:16pt;margin:0 0 2pt}h2{font-size:12pt;margin:12pt 0 3pt;border-bottom:1px solid #777}
.meta,.note{color:#333;font-size:9pt}table{border-collapse:collapse;width:100%;font-size:9pt}
th,td{border:1px solid #999;padding:2pt 4pt;text-align:left;vertical-align:top}th{background:#e6e6e6}
.num{text-align:right}.report{page-break-after:always}@media print{body{margin:0}}";

pub fn html(reports: &[Report]) -> String {
    let body: String = reports.iter().map(html_body).collect();
    let title = if reports.len() == 1 { esc(&reports[0].title) } else { "Adjuvandum reports".into() };
    format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title><style>{PRINT_CSS}</style></head><body>{body}</body></html>")
}
