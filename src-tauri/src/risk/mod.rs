//! Risk (author, 2026-12-07): "Do we have any reports that can manage Risk Tolerance, Risk
//! Management, Risk Aversion? ... I think 1 through 4 should be done, so long as it flows
//! organically through the steps of the app (i.e. parameters, to assessment... etc.)."
//!
//! ```text
//!   Parameters  Household › How we weigh risk
//!               - the household's tolerance: cautious, middle or bold, which sets
//!                 · the line under which a risk may be accepted (NIST SP 800-39: acceptance fits
//!                   "when the identified risk is within the organizational risk tolerance")
//!                 · which Hunker-Down case and length the register plans against
//!               - each adult's risk-aversion check: ten lottery choices (Holt and Laury 2002)
//!   Assessment  Risk › The register: every scenario, its likelihood (FEMA's three words, rated by
//!               the household) × its severity (worked out from a Hunker-Down run today), ranked
//!   Planning    each risk's response (NIST's five), owner and next step; a goal from it
//!   Reports     Risk: the register, the tolerance, the adults' attitudes and the next steps
//! ```
//!
//! The severity scale and the score bands are Adjuvandum's own rule, written out where shown
//! (FEMA's handbook asks a plan to "define any general terms").

use crate::db;
use crate::inventory::InvError;
use crate::testrun;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// The sources, as printed under the screen and the report.
pub const SOURCES: &[&str] = &[
    "Likelihood: FEMA, Local Mitigation Planning Handbook (June 2025), section 4.2.2.4, p. 48-49: “\"highly likely\" could be defined as occurring every 1 to 10 years. \"Likely\" could mean to occur every 10 to 50 years, and \"unlikely\" could signal intervals of over 50 years.”",
    "Responses and tolerance: NIST Special Publication 800-39, Managing Information Security Risk (2011), Task 3-1, p. 42: risk acceptance, avoidance, mitigation, sharing or transfer.",
    "Risk-aversion check: C. A. Holt and S. K. Laury, “Risk Aversion and Incentive Effects,” American Economic Review 92(5), 2002, 1644-1655; the ten choices and the ranges of r as given in C. Bellemare and B. S. Shearer, “Sorting, Incentives and Risk Preferences: Evidence from a Field Experiment,” CIRPÉE Working Paper 06-31 (2006), Tables 2 and 3, which use Holt and Laury's payoffs times ten.",
];

// ------------------------------------------------------------------ tolerance

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tolerance {
    /// "cautious", "middle" or "bold"; None until chosen (the register then plans as "middle").
    pub tolerance: Option<String>,
    /// The Hunker-Down case the register plans against: "worst", "likely" or "best".
    pub case: String,
    /// The scenario length it plans for: "long", "likely" or "short".
    pub length: String,
}

/// What each tolerance sets: (case, length, the highest band it accepts).
pub fn preset(t: &str) -> (&'static str, &'static str, &'static str) {
    match t {
        "cautious" => ("worst", "long", "low"),
        "bold" => ("best", "short", "high"),
        _ => ("likely", "likely", "moderate"),
    }
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}
fn put(conn: &Connection, key: &str, v: &str) -> Result<(), InvError> {
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![key, v, db::now_iso()],
    )?;
    Ok(())
}

pub fn tolerance(conn: &Connection) -> Result<Tolerance, InvError> {
    let t = setting(conn, "risk_tolerance")?.filter(|t| ["cautious", "middle", "bold"].contains(&t.as_str()));
    let (case, length, _) = preset(t.as_deref().unwrap_or("middle"));
    Ok(Tolerance {
        case: setting(conn, "risk_case")?.filter(|c| ["worst", "likely", "best"].contains(&c.as_str())).unwrap_or_else(|| case.into()),
        length: setting(conn, "risk_length")?.filter(|c| ["long", "likely", "short"].contains(&c.as_str())).unwrap_or_else(|| length.into()),
        tolerance: t,
    })
}

/// Save the tolerance. Choosing a new tolerance resets the case and length to its preset;
/// the case and length can then each be changed on their own.
pub fn save_tolerance(conn: &Connection, t: &Tolerance) -> Result<Tolerance, InvError> {
    let tol = t.tolerance.as_deref().unwrap_or("middle");
    if !["cautious", "middle", "bold"].contains(&tol) {
        return Err(InvError::Invalid("Choose cautious, middle or bold.".into()));
    }
    let old = tolerance(conn)?;
    let (case, length) = if old.tolerance.as_deref() != Some(tol) {
        let (c, l, _) = preset(tol);
        (c.to_string(), l.to_string())
    } else {
        (t.case.clone(), t.length.clone())
    };
    if !["worst", "likely", "best"].contains(&case.as_str()) || !["long", "likely", "short"].contains(&length.as_str()) {
        return Err(InvError::Invalid("Choose a case (worst, likely or best) and a length (long, likely or short).".into()));
    }
    put(conn, "risk_tolerance", tol)?;
    put(conn, "risk_case", &case)?;
    put(conn, "risk_length", &length)?;
    db::log_change(conn, "household_setting", None, "updated", &format!("Risk tolerance: {tol}, planning for the {case} case at the {length} length"))?;
    tolerance(conn)
}

// ------------------------------------------------------------ the aversion check

/// The ten choices: (chance of the high payoff in tenths). Option A pays $20.00 or $16.00; option B
/// pays $38.50 or $1.00 (Bellemare and Shearer 2006, Table 2: Holt and Laury's payoffs times ten).
pub const A_HIGH: f64 = 20.00;
pub const A_LOW: f64 = 16.00;
pub const B_HIGH: f64 = 38.50;
pub const B_LOW: f64 = 1.00;

/// The range of r (u(x) = x^(1-r)) each number of safe choices implies (Bellemare and Shearer 2006,
/// Table 3, from Holt and Laury 2002). Index: safe choices; 0-1 and 9-10 share a range.
pub const R_RANGE: [&str; 11] = [
    "r < -0.95",
    "r < -0.95",
    "-0.95 < r < -0.49",
    "-0.49 < r < -0.15",
    "-0.15 < r < 0.15",
    "0.15 < r < 0.41",
    "0.41 < r < 0.68",
    "0.68 < r < 0.97",
    "0.97 < r < 1.37",
    "1.37 < r",
    "1.37 < r",
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub n: u8,
    /// "1/10 of $20.00, 9/10 of $16.00"
    pub a: String,
    pub b: String,
    /// The expected payoff of A less that of B.
    pub difference: f64,
}

pub fn choices() -> Vec<Choice> {
    (1..=10u8)
        .map(|n| {
            let side = |hi: f64, lo: f64| if n == 10 { format!("10/10 of ${hi:.2}") } else { format!("{n}/10 of ${hi:.2}, {}/10 of ${lo:.2}", 10 - n) };
            // In whole cents × 10, then to the nearest 10 cents, as the source's table rounds.
            let c = |x: f64| (x * 100.0).round() as i64;
            let k = n as i64;
            let d10 = k * (c(A_HIGH) - c(B_HIGH)) + (10 - k) * (c(A_LOW) - c(B_LOW));
            let dimes = d10.signum() * ((d10.abs() + 50) / 100);
            Choice { n, a: side(A_HIGH, A_LOW), b: side(B_HIGH, B_LOW), difference: dimes as f64 / 10.0 }
        })
        .collect()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Attitude {
    pub person_id: String,
    pub name: String,
    pub choices: Option<String>,
    pub taken_on: Option<String>,
    /// Number of safe (A) choices.
    pub safe: Option<u8>,
    /// One switch from A to B, and B at the tenth, where B pays more for sure.
    pub consistent: Option<bool>,
    pub r_range: Option<String>,
    /// "leans toward risk" (fewer than 4 safe), "risk neutral" (4) or "risk averse" (more than 4).
    pub lean: Option<String>,
}

/// Fewer than four safe choices leans toward risk, four is risk neutral, more is risk averse
/// (Bellemare and Shearer 2006, p. 8, on Holt and Laury's design).
pub fn lean(safe: u8) -> &'static str {
    match safe {
        0..=3 => "leans toward risk",
        4 => "risk neutral",
        _ => "risk averse",
    }
}

fn read_attitude(person_id: &str, name: &str, row: Option<(String, String)>) -> Attitude {
    let (choices, taken_on) = row.map(|(c, t)| (Some(c), Some(t))).unwrap_or((None, None));
    let safe = choices.as_ref().map(|c| c.chars().filter(|x| *x == 'A').count() as u8);
    let consistent = choices.as_ref().map(|c| !c.contains("BA") && c.ends_with('B'));
    Attitude {
        person_id: person_id.into(),
        name: name.into(),
        r_range: safe.map(|s| R_RANGE[s as usize].to_string()),
        lean: safe.map(|s| lean(s).to_string()),
        safe,
        consistent,
        choices,
        taken_on,
    }
}

/// Every adult (18 and over), with their latest check if taken.
pub fn attitudes(conn: &Connection, today: &str) -> Result<Vec<Attitude>, InvError> {
    let people = crate::household::list(conn, today).map_err(|e| InvError::Invalid(e.to_string()))?;
    let mut out = vec![];
    for p in people.iter().filter(|p| p.age_years.is_none_or(|a| a >= 18)) {
        let row: Option<(String, String)> =
            conn.query_row("SELECT choices, taken_on FROM risk_attitude WHERE person_id = ?1", [&p.id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        out.push(read_attitude(&p.id, &p.name, row));
    }
    Ok(out)
}

pub fn save_attitude(conn: &Connection, person_id: &str, choices: &str, today: &str) -> Result<(), InvError> {
    if choices.len() != 10 || choices.chars().any(|c| c != 'A' && c != 'B') {
        return Err(InvError::Invalid("Choose A or B in each of the ten rows.".into()));
    }
    if !attitudes(conn, today)?.iter().any(|a| a.person_id == person_id) {
        return Err(InvError::Invalid("The check is for adults, 18 and over.".into()));
    }
    conn.execute(
        "INSERT INTO risk_attitude (person_id, choices, taken_on) VALUES (?1, ?2, ?3)
         ON CONFLICT(person_id) DO UPDATE SET choices = excluded.choices, taken_on = excluded.taken_on",
        params![person_id, choices, today],
    )?;
    db::log_change(conn, "person", Some(person_id), "updated", "Risk-aversion check taken")?;
    Ok(())
}

pub fn clear_attitude(conn: &Connection, person_id: &str) -> Result<(), InvError> {
    conn.execute("DELETE FROM risk_attitude WHERE person_id = ?1", [person_id])?;
    Ok(())
}

// --------------------------------------------------------------- the register

/// FEMA's words for likelihood, as 3, 2 and 1.
pub fn likelihood_points(l: &str) -> Option<u8> {
    match l {
        "highly_likely" => Some(3),
        "likely" => Some(2),
        "unlikely" => Some(1),
        _ => None,
    }
}

/// Severity, Adjuvandum's rule, from the first thing that fails in the chosen case and length.
/// Lifeline tier 1 is the body's needs (food, water, shelter, energy, hazardous materials).
/// 1 nothing fails · 2 a tier-2 need fails in the second half · 3 a tier-2 need in the first half,
/// or a tier-1 need in the second half · 4 a tier-1 need in the first half · 5 a tier-1 need
/// inside 72 hours.
pub fn severity(first: Option<(i64, i64)>, days: i64) -> u8 {
    match first {
        None => 1,
        Some((day, tier)) => {
            let early = day * 2 <= days;
            match (tier <= 1, early) {
                (true, _) if day <= 3 => 5,
                (true, true) => 4,
                (true, false) | (false, true) => 3,
                (false, false) => 2,
            }
        }
    }
}

pub const SEVERITY_RULE: &str = "Severity, 1 to 5 (Adjuvandum's rule): 1 nothing fails in the length tested; 2 a need of tier 2 or above (safety, health, communications, transportation) fails in the second half; 3 one fails in the first half, or a body need (food, water, shelter, energy, hazardous materials) fails in the second half; 4 a body need fails in the first half; 5 a body need fails inside 72 hours.";

/// Score = likelihood (1-3) × severity (1-5); the band it falls in.
pub fn band(score: u8) -> &'static str {
    match score {
        0..=3 => "low",
        4..=6 => "moderate",
        7..=9 => "high",
        _ => "very high",
    }
}
pub const BAND_RULE: &str = "Score = likelihood (unlikely 1, likely 2, highly likely 3) × severity (1-5). Bands (Adjuvandum's rule): 1-3 low, 4-6 moderate, 8-9 high, 10-15 very high.";

fn band_rank(b: &str) -> u8 {
    match b {
        "low" => 0,
        "moderate" => 1,
        "high" => 2,
        _ => 3,
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub scenario: String,
    pub name: String,
    pub length_days: i64,
    pub length_label: String,
    /// What fails first in the case planned for, and on which day.
    pub first: Option<String>,
    pub day: Option<i64>,
    pub severity: u8,
    pub likelihood: Option<String>,
    pub score: Option<u8>,
    pub band: Option<String>,
    /// The band is within what the household's tolerance accepts.
    pub within_tolerance: Option<bool>,
    pub response: Option<String>,
    pub owner_id: Option<String>,
    pub owner: Option<String>,
    pub next_step: Option<String>,
    /// The Hunker-Down Test's first suggested action, offered when no next step is written.
    pub suggested: Option<String>,
    /// A plain warning: accepted above the tolerance, or above it with no response.
    pub warning: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Register {
    pub tolerance: Tolerance,
    /// The highest band the tolerance accepts.
    pub accepts: String,
    pub entries: Vec<Entry>,
    /// Why there are no entries yet (no household to test), when so.
    pub blocked: Option<String>,
    pub attitudes: Vec<Attitude>,
    pub severity_rule: String,
    pub band_rule: String,
    pub sources: Vec<String>,
}

/// The first failure in one case: (day, lifeline tier, what).
fn first_in_case(r: &testrun::RunResult, case: &str) -> Option<(i64, i64, String)> {
    r.failures
        .iter()
        .filter_map(|f| {
            let day = match case {
                "best" => f.best,
                "worst" => f.worst.or(Some(f.day)),
                _ => Some(f.day),
            }?;
            let tier = r.lifelines.iter().find(|l| l.id == f.lifeline).map(|l| l.maslow_tier).unwrap_or(2);
            Some((day, tier, f.name.clone()))
        })
        .filter(|(d, _, _)| *d <= r.duration_days)
        .min_by_key(|(d, t, _)| (*d, *t))
}

pub fn register(conn: &Connection, today: &str) -> Result<Register, InvError> {
    let tol = tolerance(conn)?;
    let (_, _, accepts) = preset(tol.tolerance.as_deref().unwrap_or("middle"));
    let people = crate::household::list(conn, today).map_err(|e| InvError::Invalid(e.to_string()))?;
    let mut entries = vec![];
    let mut blocked = None;
    for s in testrun::scenario_list(conn)? {
        let run = match testrun::compute(conn, &s.id, &tol.length, today) {
            Ok(r) => r,
            Err(InvError::Invalid(m)) => {
                blocked = Some(m);
                break;
            }
            Err(e) => return Err(e),
        };
        let first = first_in_case(&run, &tol.case);
        let sev = severity(first.as_ref().map(|(d, t, _)| (*d, *t)), run.duration_days);
        #[allow(clippy::type_complexity)]
        let saved: Option<(Option<String>, Option<String>, Option<String>, Option<String>)> = conn
            .query_row("SELECT likelihood, response, owner_id, next_step FROM risk_entry WHERE scenario = ?1", [&s.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .optional()?;
        let (likelihood, response, owner_id, next_step) = saved.unwrap_or_default();
        let score = likelihood.as_deref().and_then(likelihood_points).map(|l| l * sev);
        let b = score.map(band);
        let within = b.map(|b| band_rank(b) <= band_rank(accepts));
        let warning = match (within, response.as_deref()) {
            (Some(false), Some("accept")) => Some(format!("Accepted, but {} is above what the household's tolerance accepts ({accepts}).", b.unwrap_or_default())),
            (Some(false), None) => Some("Above the household's tolerance, with no response chosen yet.".into()),
            _ => None,
        };
        entries.push(Entry {
            scenario: s.id.clone(),
            name: s.name.clone(),
            length_days: run.duration_days,
            length_label: run.duration_label.clone(),
            first: first.as_ref().map(|(_, _, n)| n.clone()),
            day: first.as_ref().map(|(d, _, _)| *d),
            severity: sev,
            likelihood,
            score,
            band: b.map(String::from),
            within_tolerance: within,
            response,
            owner: owner_id.as_ref().and_then(|id| people.iter().find(|p| &p.id == id).map(|p| p.name.clone())),
            owner_id,
            next_step: next_step.filter(|n| !n.trim().is_empty()),
            suggested: run.actions.first().map(|a| a.title.clone()),
            warning,
        });
    }
    // Biggest first: rated risks by score, then unrated by severity; ties keep the scenario order.
    entries.sort_by_key(|e| (std::cmp::Reverse(e.score.unwrap_or(0)), std::cmp::Reverse(e.severity)));
    Ok(Register {
        tolerance: tol,
        accepts: accepts.into(),
        entries,
        blocked,
        attitudes: attitudes(conn, today)?,
        severity_rule: SEVERITY_RULE.into(),
        band_rule: BAND_RULE.into(),
        sources: SOURCES.iter().map(|s| s.to_string()).collect(),
    })
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct EntryInput {
    pub scenario: String,
    pub likelihood: Option<String>,
    pub response: Option<String>,
    pub owner_id: Option<String>,
    pub next_step: Option<String>,
}

pub fn save_entry(conn: &Connection, e: &EntryInput) -> Result<(), InvError> {
    if !testrun::scenario_list(conn)?.iter().any(|s| s.id == e.scenario) {
        return Err(InvError::Invalid("No such scenario.".into()));
    }
    let blank = |s: &Option<String>| s.clone().filter(|x| !x.trim().is_empty());
    let likelihood = blank(&e.likelihood);
    if likelihood.as_deref().is_some_and(|l| likelihood_points(l).is_none()) {
        return Err(InvError::Invalid("Choose highly likely, likely or unlikely.".into()));
    }
    let response = blank(&e.response);
    if response.as_deref().is_some_and(|r| !["accept", "avoid", "mitigate", "share", "transfer"].contains(&r)) {
        return Err(InvError::Invalid("Choose accept, avoid, mitigate, share or transfer.".into()));
    }
    conn.execute(
        "INSERT INTO risk_entry (scenario, likelihood, response, owner_id, next_step, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(scenario) DO UPDATE SET likelihood = excluded.likelihood, response = excluded.response,
           owner_id = excluded.owner_id, next_step = excluded.next_step, modified_at = excluded.modified_at",
        params![e.scenario, likelihood, response, blank(&e.owner_id), blank(&e.next_step), db::now_iso()],
    )?;
    db::log_change(conn, "risk_entry", None, "updated", &format!("Risk register: {} saved", e.scenario))?;
    Ok(())
}

#[cfg(test)]
mod tests;
