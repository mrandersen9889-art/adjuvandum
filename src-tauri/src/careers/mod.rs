//! Careers and the transfer of skills (2026-11-23; docs/feedback-2026-11-22.md,
//! "Careers intake" rounds 1-3). The author's principle: everyone must find a
//! sense of usefulness; usefulness empowers, and idleness through despair and
//! fear cripples.
//!
//! ```text
//! data/reference/onet-occupations.tsv  O*NET 30.3: interests, top elements, task keywords
//! data/reference/onet-titles.tsv       61,000 alternate titles, for search
//! data/reference/roles.json            28 survival roles (draft), the six settings, chores
//!
//! person_career ─┐
//! person_skill ──┼─► fit(person): each role scored ─► roles per setting, transferable skills,
//! interest_pick ─┤                                     specialties to share
//! carry_ability, birth_date ─► who can take which role (ability, age)
//! ```
//!
//! A role's score from a career: 45% the O*NET elements the role leans on
//! (importance above 3 of 5), 40% the role's keywords found in the career's
//! keywords and title, 15% the interest types they share. Skills already held
//! (Practiced or above) in the role's families and the person's interests add
//! to it. The rules are a working draft (roles.json "status").

pub mod orientation;
pub mod pages;

use crate::db::{self, new_id, now_iso};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

pub const ONET_ATTRIBUTION: &str = "O*NET 30.3 Database, U.S. Department of Labor, Employment and Training Administration (USDOL/ETA). Used under the CC BY 4.0 license. O*NET® is a trademark of USDOL/ETA. Modified: interest codes, top elements and keywords extracted for matching.";

/// Inner network for "Share your specialty": the household, Extended family and Close friends.
pub const INNER: &[&str] = &[HOUSEHOLD, "c0000000-0000-4000-8000-000000000002", "c0000000-0000-4000-8000-000000000007"];

// ------------------------------------------------------------------ data

#[derive(Debug, Clone)]
pub struct Occupation {
    pub code: String,
    pub title: String,
    pub zone: Option<u8>,
    /// R I A S E C, 1-7 (0 when missing).
    pub ri: [f64; 6],
    pub elements: Vec<(String, f64)>,
    pub keywords: Vec<String>,
}

pub fn occupations() -> &'static Vec<Occupation> {
    static OCC: OnceLock<Vec<Occupation>> = OnceLock::new();
    OCC.get_or_init(|| {
        include_str!("../../../data/reference/onet-occupations.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                if c.len() < 11 {
                    return None;
                }
                let mut ri = [0.0; 6];
                for (i, v) in c[3..9].iter().enumerate() {
                    ri[i] = v.parse().unwrap_or(0.0);
                }
                Some(Occupation {
                    code: c[0].into(),
                    title: c[1].into(),
                    zone: c[2].parse().ok(),
                    ri,
                    elements: c[9].split(',').filter_map(|e| e.split_once(':').map(|(k, v)| (k.to_string(), v.parse().unwrap_or(0.0)))).collect(),
                    keywords: c[10].split(',').filter(|w| !w.is_empty()).map(String::from).collect(),
                })
            })
            .collect()
    })
}

fn titles() -> &'static Vec<(String, String)> {
    static T: OnceLock<Vec<(String, String)>> = OnceLock::new();
    T.get_or_init(|| {
        include_str!("../../../data/reference/onet-titles.tsv")
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once('\t').map(|(t, c)| (t.to_string(), c.to_string())))
            .collect()
    })
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rung {
    pub n: u8,
    pub key: String,
    pub name: String,
    pub what: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoleTask {
    pub name: String,
    #[serde(alias = "every_days")]
    pub every_days: i64,
    pub kind: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub key: String,
    pub name: String,
    pub what: String,
    pub riasec: String,
    pub families: Vec<String>,
    pub elements: Vec<String>,
    pub keywords: Vec<String>,
    pub rungs: Vec<u8>,
    /// "none", "light", "normal" or "strong".
    pub physical: String,
    #[serde(alias = "min_age")]
    pub min_age: u8,
    pub goals: Vec<String>,
    pub tasks: Vec<RoleTask>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct OwnCareer {
    pub code: String,
    pub title: String,
    pub riasec: String,
    pub elements: Vec<String>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Book {
    pub status: String,
    pub sources: Vec<String>,
    pub rungs: Vec<Rung>,
    pub chores: Vec<String>,
    pub roles: Vec<Role>,
    pub careers: Vec<OwnCareer>,
}

pub fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| serde_json::from_str(include_str!("../../../data/reference/roles.json")).expect("roles.json"))
}

pub fn role(key: &str) -> Option<&'static Role> {
    book().roles.iter().find(|r| r.key == key)
}

// ----------------------------------------------------------------- search

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CareerHit {
    pub code: String,
    pub title: String,
    /// The alternate title that matched, when it wasn't the occupation's own.
    pub matched: Option<String>,
    pub interests: String,
}

/// O*NET occupations (and the app's own careers) by title or alternate title, best first.
pub fn search(q: &str) -> Vec<CareerHit> {
    let q = q.trim().to_lowercase();
    if q.len() < 2 {
        return vec![];
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let all_in = |t: &str| {
        let t = t.to_lowercase();
        words.iter().all(|w| t.contains(w))
    };
    let mut hits: Vec<(u8, CareerHit)> = vec![];
    for c in &book().careers {
        if all_in(&c.title) {
            hits.push((0, CareerHit { code: c.code.clone(), title: c.title.clone(), matched: None, interests: c.riasec.clone() }));
        }
    }
    let by_code: BTreeMap<&str, &Occupation> = occupations().iter().map(|o| (o.code.as_str(), o)).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for o in occupations() {
        if all_in(&o.title) {
            let rank = if o.title.to_lowercase().starts_with(&q) { 0 } else { 1 };
            seen.insert(o.code.clone());
            hits.push((rank, CareerHit { code: o.code.clone(), title: o.title.clone(), matched: None, interests: letters(&o.ri) }));
        }
    }
    for (t, code) in titles() {
        if seen.contains(code) || !all_in(t) {
            continue;
        }
        if let Some(o) = by_code.get(code.as_str()) {
            seen.insert(code.clone());
            let rank = if t.to_lowercase() == q { 0 } else { 2 };
            hits.push((rank, CareerHit { code: o.code.clone(), title: o.title.clone(), matched: Some(t.clone()), interests: letters(&o.ri) }));
        }
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.title.len().cmp(&b.1.title.len())));
    hits.into_iter().take(20).map(|(_, h)| h).collect()
}

const RIASEC: [char; 6] = ['R', 'I', 'A', 'S', 'E', 'C'];

/// The top three interest types, strongest first ("SIC").
pub fn letters(ri: &[f64; 6]) -> String {
    let mut idx: Vec<usize> = (0..6).filter(|&i| ri[i] > 0.0).collect();
    idx.sort_by(|a, b| ri[*b].partial_cmp(&ri[*a]).unwrap_or(std::cmp::Ordering::Equal));
    idx.into_iter().take(3).map(|i| RIASEC[i]).collect()
}

pub fn interest_name(c: char) -> &'static str {
    match c {
        'R' => "Realistic: hands-on work with tools, machines, plants or animals",
        'I' => "Investigative: ideas, research and working out problems",
        'A' => "Artistic: making, designing and expressing",
        'S' => "Social: helping, teaching and caring for people",
        'E' => "Enterprising: leading, persuading and starting things",
        _ => "Conventional: order, records, numbers and careful detail",
    }
}

// ----------------------------------------------------------------- careers

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Career {
    pub id: String,
    pub person_id: String,
    pub kind: String,
    pub code: Option<String>,
    pub title: String,
    pub employer_id: Option<String>,
    pub employer: Option<String>,
    pub interests: String,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct CareerInput {
    pub person_id: String,
    pub kind: String,
    pub code: Option<String>,
    pub title: String,
    pub employer_id: Option<String>,
}

fn career_interests(code: Option<&str>) -> String {
    match code {
        Some(c) if c.starts_with("x-") => book().careers.iter().find(|x| x.code == c).map(|x| x.riasec.clone()).unwrap_or_default(),
        Some(c) => occupations().iter().find(|o| o.code == c).map(|o| letters(&o.ri)).unwrap_or_default(),
        None => String::new(),
    }
}

pub fn careers(conn: &Connection, person: &str) -> Result<Vec<Career>, InvError> {
    let rows = conn
        .prepare(
            "SELECT c.id, c.person_id, c.kind, c.code, c.title, c.employer_id, e.name FROM person_career c
             LEFT JOIN person e ON e.id = c.employer_id AND e.deleted = 0
             WHERE c.person_id = ?1 AND c.deleted = 0 ORDER BY c.kind DESC, c.created_at",
        )?
        .query_map([person], |r| {
            Ok(Career {
                id: r.get(0)?,
                person_id: r.get(1)?,
                kind: r.get(2)?,
                code: r.get(3)?,
                title: r.get(4)?,
                employer_id: r.get(5)?,
                employer: r.get(6)?,
                interests: String::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().map(|mut c| {
        c.interests = career_interests(c.code.as_deref());
        c
    }).collect())
}

pub fn save_career(conn: &Connection, id: Option<&str>, c: &CareerInput) -> Result<String, InvError> {
    let title = c.title.trim();
    if title.is_empty() {
        return Err(bad("Name the career or the work."));
    }
    if !["past", "current"].contains(&c.kind.as_str()) {
        return Err(bad("Choose past or current."));
    }
    let found: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [&c.person_id], |r| r.get(0))?;
    if found == 0 {
        return Err(bad("That person is no longer listed."));
    }
    let code = c.code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(k) = code {
        let known = book().careers.iter().any(|x| x.code == k) || occupations().iter().any(|o| o.code == k);
        if !known {
            return Err(bad("That career isn't in the list; type it in your own words instead."));
        }
    }
    let employer = if c.kind == "current" { c.employer_id.as_deref().filter(|s| !s.is_empty()) } else { None };
    if let Some(e) = employer {
        let ok: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0 AND contact_kind = 'organization'", [e], |r| r.get(0))?;
        if ok == 0 {
            return Err(bad("The employer must be an organization in Relationships."));
        }
    }
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE person_career SET kind = ?2, code = ?3, title = ?4, employer_id = ?5, modified_at = ?6 WHERE id = ?1 AND deleted = 0",
                params![id, c.kind, code, title, employer, now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO person_career (id, person_id, kind, code, title, employer_id, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![id, c.person_id, c.kind, code, title, employer, now],
            )?;
            id
        }
    };
    db::log_change(conn, "person_career", Some(&id), "saved", title)?;
    Ok(id)
}

pub fn delete_career(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE person_career SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

pub const WORK_STATUS: &[(&str, &str)] = &[
    ("employed", "Employed"),
    ("self_employed", "Self-employed"),
    ("seeking", "Looking for work"),
    ("retired", "Retired"),
    ("student", "Student"),
    ("home", "At home (homemaker or parent)"),
    ("unable", "Unable to work now"),
    ("other", "Other"),
];

/// Work status and the person's own pick of interest types (up to three of R I A S E C).
pub fn set_work(conn: &Connection, person: &str, status: Option<&str>, pick: Option<&str>) -> Result<(), InvError> {
    if let Some(s) = status {
        if !WORK_STATUS.iter().any(|(k, _)| *k == s) {
            return Err(bad("Choose a work status from the list."));
        }
    }
    let pick: Option<String> = pick.map(|p| {
        let mut out = String::new();
        for c in p.to_uppercase().chars() {
            if RIASEC.contains(&c) && !out.contains(c) {
                out.push(c);
            }
        }
        out
    });
    if pick.as_ref().is_some_and(|p| p.len() > 3) {
        return Err(bad("Choose up to three interest types."));
    }
    let pick = pick.filter(|p| !p.is_empty());
    conn.execute("UPDATE person SET work_status = ?2, interest_pick = ?3, modified_at = ?4 WHERE id = ?1", params![person, status, pick, now_iso()])?;
    Ok(())
}

// ------------------------------------------------------------- matching

/// What a career says about a person, for matching.
struct Profile {
    title: String,
    elements: BTreeMap<String, f64>,
    words: Vec<String>,
    letters: String,
}

fn words_of(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 3).map(String::from).collect()
}

fn profile(code: Option<&str>, title: &str) -> Profile {
    let mut words = words_of(title);
    match code {
        Some(c) if c.starts_with("x-") => {
            if let Some(x) = book().careers.iter().find(|x| x.code == c) {
                words.extend(x.keywords.iter().cloned());
                return Profile { title: x.title.clone(), elements: x.elements.iter().map(|e| (e.clone(), 4.5)).collect(), words, letters: x.riasec.clone() };
            }
        }
        Some(c) => {
            if let Some(o) = occupations().iter().find(|o| o.code == c) {
                words.extend(words_of(&o.title));
                words.extend(o.keywords.iter().cloned());
                return Profile { title: o.title.clone(), elements: o.elements.iter().cloned().collect(), words, letters: letters(&o.ri) };
            }
        }
        None => {}
    }
    Profile { title: title.to_string(), elements: BTreeMap::new(), words, letters: String::new() }
}

/// A role keyword is found when a career word starts with it (or the reverse, for long words).
fn kw_hit(words: &[String], kw: &str) -> bool {
    words.iter().any(|w| w.starts_with(kw) || (w.len() >= 5 && kw.starts_with(w.as_str())))
}

/// How well a career fits a role, 0-1, and the words that showed it.
fn career_fit(p: &Profile, r: &Role) -> (f64, Vec<String>) {
    let denom = r.elements.len().clamp(1, 5) as f64;
    let el: f64 = r.elements.iter().map(|e| p.elements.get(e).map(|v| ((v - 3.0) / 2.0).clamp(0.0, 1.0)).unwrap_or(0.0)).sum::<f64>() / denom;
    let found: Vec<String> = r.keywords.iter().filter(|k| kw_hit(&p.words, k)).cloned().collect();
    let kw = (found.len() as f64 / 3.0).min(1.0);
    let ri = if r.riasec.is_empty() { 0.0 } else { r.riasec.chars().filter(|c| p.letters.contains(*c)).count() as f64 / r.riasec.len() as f64 };
    (0.45 * el.min(1.0) + 0.40 * kw + 0.15 * ri, found)
}

fn physical_rank(s: &str) -> u8 {
    match s {
        "none" => 0,
        "light" => 1,
        "normal" => 2,
        _ => 3,
    }
}

/// The heaviest role a person can take, from their carrying ability (Bug out).
fn ability_cap(a: Option<&str>) -> u8 {
    match a {
        Some("none") | Some("light") => 1,
        Some("normal") => 2,
        _ => 3,
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoleFit {
    pub key: String,
    pub name: String,
    pub what: String,
    /// 0-1.5: career, skills and interests together.
    pub score: f64,
    /// Why it was suggested: "From Registered Nurses: patient, care", "Skills: Water purification".
    pub why: Vec<String>,
    pub taken: bool,
    pub rungs: Vec<u8>,
    pub families: Vec<String>,
    pub goals: Vec<String>,
    pub tasks: Vec<RoleTask>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillSuggestion {
    pub name: String,
    pub family: String,
    /// The role that calls for it.
    pub role: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Specialty {
    pub skill: String,
    pub level: i64,
    /// Others in the inner network with a working knowledge (Practiced or above).
    pub others: Vec<String>,
    /// How many others it should be shared with: 1, 2 or 3, by the inner network's size.
    pub want: usize,
    /// The goal measure that counts it.
    pub measure: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bring {
    pub person_id: String,
    pub name: String,
    pub member: bool,
    pub age: Option<i32>,
    /// "none" (under 4), "chores" (4-5), "helper" (6-13), "full" (14 and up, or age unknown).
    pub stage: String,
    pub careers: Vec<Career>,
    pub work_status: Option<String>,
    pub interest_pick: Option<String>,
    /// The person's interest types: their pick, else from their careers.
    pub interests: String,
    pub interests_from: String,
    pub ability: Option<String>,
    /// Every role they could take, best first.
    pub roles: Vec<RoleFit>,
    /// Per setting (1-6): up to three role keys, taken roles first.
    pub by_rung: Vec<(u8, Vec<String>)>,
    pub skills: Vec<SkillSuggestion>,
    pub chores: Vec<String>,
    pub specialties: Vec<Specialty>,
    pub share_want: usize,
}

struct PersonRow {
    name: String,
    circle: String,
    birth: Option<String>,
    ability: Option<String>,
    status: Option<String>,
    pick: Option<String>,
    /// Needs ongoing care (infirm, disabled, recovering).
    needs_care: bool,
}

fn person_row(conn: &Connection, id: &str) -> Result<PersonRow, InvError> {
    conn.query_row(
        "SELECT name, circle_id, birth_date, carry_ability, work_status, interest_pick, needs_care FROM person WHERE id = ?1 AND deleted = 0",
        [id],
        |r| Ok(PersonRow { name: r.get(0)?, circle: r.get(1)?, birth: r.get(2)?, ability: r.get(3)?, status: r.get(4)?, pick: r.get(5)?, needs_care: r.get::<_, i64>(6)? != 0 }),
    )
    .optional()?
    .ok_or_else(|| bad("That person is no longer listed."))
}

fn age_on(birth: Option<&str>, today: &str) -> Option<i32> {
    let b = crate::inventory::parse_date(birth?).ok()?;
    let t = crate::inventory::parse_date(today).ok()?;
    Some(crate::profile::age_years(b, t))
}

pub fn stage_of(age: Option<i32>) -> &'static str {
    match age {
        Some(a) if a < 4 => "none",
        Some(a) if a < 6 => "chores",
        Some(a) if a < 14 => "helper",
        _ => "full",
    }
}

/// Skills a person holds: name → level.
fn held(conn: &Connection, person: &str) -> Result<BTreeMap<String, i64>, InvError> {
    let rows = conn
        .prepare("SELECT s.name, ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id WHERE ps.person_id = ?1 AND ps.deleted = 0")?
        .query_map([person], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().collect())
}

pub fn taken(conn: &Connection, person: &str) -> Result<BTreeSet<String>, InvError> {
    Ok(conn
        .prepare("SELECT role_key FROM person_role WHERE person_id = ?1 AND deleted = 0")?
        .query_map([person], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?)
}

/// How many others a specialty should be shared with: 1 up to 4 in the inner network, 2 for 5-9, 3 for 10+.
pub fn share_want(conn: &Connection) -> Result<usize, InvError> {
    let n: i64 = conn.query_row(
        &format!("SELECT count(*) FROM person WHERE deleted = 0 AND circle_id IN ({})", INNER.iter().map(|c| format!("'{c}'")).collect::<Vec<_>>().join(", ")),
        [],
        |r| r.get(0),
    )?;
    Ok(match n {
        0..=4 => 1,
        5..=9 => 2,
        _ => 3,
    })
}

/// Others in the inner network who know a skill at Practiced or above.
pub fn knowers(conn: &Connection, skill: &str, except: &str) -> Result<Vec<String>, InvError> {
    Ok(conn
        .prepare(&format!(
            "SELECT p.name FROM person_skill ps JOIN skill s ON s.id = ps.skill_id JOIN person p ON p.id = ps.person_id
             WHERE ps.deleted = 0 AND p.deleted = 0 AND ps.level >= 2 AND s.name = ?1 COLLATE NOCASE AND p.id != ?2
               AND p.circle_id IN ({}) ORDER BY p.name",
            INNER.iter().map(|c| format!("'{c}'")).collect::<Vec<_>>().join(", ")
        ))?
        .query_map(params![skill, except], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?)
}

pub fn what_they_bring(conn: &Connection, person: &str, today: &str) -> Result<Bring, InvError> {
    let p = person_row(conn, person)?;
    let age = age_on(p.birth.as_deref(), today);
    let stage = stage_of(age);
    let cs = careers(conn, person)?;
    let skills = held(conn, person)?;
    let taken = taken(conn, person)?;
    let profiles: Vec<(f64, Profile)> = cs.iter().map(|c| (if c.kind == "current" { 1.0 } else { 0.85 }, profile(c.code.as_deref(), &c.title))).collect();
    // Interests: the person's own pick, else the strongest types across their careers.
    let (interests, from) = match p.pick.as_deref().filter(|s| !s.is_empty()) {
        Some(x) => (x.to_string(), "pick"),
        None => {
            let mut sum = [0.0; 6];
            for c in &cs {
                if let Some(o) = c.code.as_deref().and_then(|k| occupations().iter().find(|o| o.code == k)) {
                    for i in 0..6 {
                        sum[i] += o.ri[i];
                    }
                }
            }
            let l = letters(&sum);
            if l.is_empty() {
                let own: String = cs.iter().filter_map(|c| c.code.as_deref()).filter(|k| k.starts_with("x-")).map(|k| career_interests(Some(k))).collect::<String>().chars().take(3).collect();
                let f = if own.is_empty() { "" } else { "careers" };
                (own, f)
            } else {
                (l, "careers")
            }
        }
    };
    let lib = crate::library::library();
    // Someone who needs care is not sent running or hauling water (walk-through F3, author, 2026-12-08): light
    // work at most, and not Runner and helper or Caregiver.
    let cap = if p.needs_care { ability_cap(p.ability.as_deref()).min(1) } else { ability_cap(p.ability.as_deref()) };
    let mut roles: Vec<RoleFit> = vec![];
    if stage == "helper" || stage == "full" {
        for r in &book().roles {
            let eligible = (stage == "full" || r.min_age <= 6) && physical_rank(&r.physical) <= cap && !(p.needs_care && matches!(r.key.as_str(), "runner" | "caregiver"));
            if !eligible && !taken.contains(&r.key) {
                continue;
            }
            let mut why = vec![];
            let mut best = 0.0f64;
            for (w, pr) in &profiles {
                let (s, found) = career_fit(pr, r);
                if s * w > best {
                    best = s * w;
                    if s >= 0.2 {
                        why.retain(|x: &String| !x.starts_with("From "));
                        why.push(if found.is_empty() { format!("From {}", pr.title) } else { format!("From {}: {}", pr.title, found.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) });
                    }
                }
            }
            let mine: Vec<&String> =
                skills.iter().filter(|(n, l)| **l >= 2 && lib.entries.iter().any(|e| e.name.eq_ignore_ascii_case(n) && r.families.contains(&e.family))).map(|(n, _)| n).collect();
            let sk = (mine.len() as f64 / 2.0).min(1.0) * 0.5;
            if !mine.is_empty() {
                why.push(format!("Skills: {}", mine.iter().take(3).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
            }
            let fit_i = if r.riasec.is_empty() || interests.is_empty() { 0.0 } else { r.riasec.chars().filter(|c| interests.contains(*c)).count() as f64 / r.riasec.len() as f64 };
            if fit_i > 0.0 && best < 0.2 && mine.is_empty() {
                why.push(format!("Interests: {}", interests));
            }
            let score = ((best + sk + 0.2 * fit_i) * 100.0).round() / 100.0;
            roles.push(RoleFit {
                key: r.key.clone(),
                name: r.name.clone(),
                what: r.what.clone(),
                score,
                why,
                taken: taken.contains(&r.key),
                rungs: r.rungs.clone(),
                families: r.families.clone(),
                goals: r.goals.clone(),
                tasks: r.tasks.clone(),
            });
        }
        roles.sort_by(|a, b| b.taken.cmp(&a.taken).then(b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)).then(a.name.cmp(&b.name)));
    }
    // Suggested = taken, or a real fit; with nothing to go on, a place to start (helper roles first).
    let suggested: Vec<&RoleFit> = {
        let fit: Vec<&RoleFit> = roles.iter().filter(|r| r.taken || r.score >= 0.3).collect();
        if fit.len() >= 2 {
            fit
        } else {
            let mut start: Vec<&RoleFit> = roles.iter().filter(|r| r.taken || r.score >= 0.3 || ["runner", "caregiver", "cook", "water", "grower"].contains(&r.key.as_str())).collect();
            start.dedup_by(|a, b| a.key == b.key);
            start
        }
    };
    let by_rung: Vec<(u8, Vec<String>)> = book().rungs.iter().map(|g| (g.n, suggested.iter().filter(|r| r.rungs.contains(&g.n)).take(3).map(|r| r.key.clone()).collect())).collect();
    // Transferable skills: from the roles their careers point to, skills they don't hold yet.
    let mut sugg: Vec<SkillSuggestion> = vec![];
    let words: Vec<String> = profiles.iter().flat_map(|(_, p)| p.words.iter().cloned()).collect();
    for r in roles.iter().filter(|r| r.why.iter().any(|w| w.starts_with("From "))).take(4) {
        let mut found = false;
        for e in lib.entries.iter().filter(|e| r.families.contains(&e.family)) {
            if skills.keys().any(|k| k.eq_ignore_ascii_case(&e.name)) || sugg.iter().any(|s| s.name == e.name) {
                continue;
            }
            let hit = crate::library::stems(&e.name).iter().any(|s| s.len() >= 4 && words.iter().any(|w| w.starts_with(s.as_str())));
            if hit {
                sugg.push(SkillSuggestion { name: e.name.clone(), family: e.family.clone(), role: r.name.clone() });
                found = true;
            }
        }
        if !found {
            if let Some(e) = lib.entries.iter().find(|e| r.families.first() == Some(&e.family) && !skills.keys().any(|k| k.eq_ignore_ascii_case(&e.name)) && !sugg.iter().any(|s| s.name == e.name)) {
                sugg.push(SkillSuggestion { name: e.name.clone(), family: e.family.clone(), role: r.name.clone() });
            }
        }
    }
    sugg.truncate(8);
    let want = share_want(conn)?;
    let mut specialties = vec![];
    for (skill, level) in skills.iter().filter(|(_, l)| **l >= 3) {
        specialties.push(Specialty { skill: skill.clone(), level: *level, others: knowers(conn, skill, person)?, want, measure: format!("share:{skill}|{person}") });
    }
    Ok(Bring {
        person_id: person.into(),
        name: p.name,
        member: p.circle == HOUSEHOLD,
        age,
        stage: stage.into(),
        careers: cs,
        work_status: p.status,
        interest_pick: p.pick,
        interests,
        interests_from: from.into(),
        ability: p.ability,
        roles,
        by_rung,
        skills: sugg,
        chores: if stage == "chores" { book().chores.clone() } else { vec![] },
        specialties,
        share_want: want,
    })
}

/// Take up a role, or set it down (household members).
pub fn take_role(conn: &Connection, person: &str, key: &str, on: bool) -> Result<(), InvError> {
    if role(key).is_none() {
        return Err(bad("Unknown role."));
    }
    let circle: Option<String> = conn.query_row("SELECT circle_id FROM person WHERE id = ?1 AND deleted = 0", [person], |r| r.get(0)).optional()?;
    if circle.as_deref() != Some(HOUSEHOLD) {
        return Err(bad("Roles are taken up by household members."));
    }
    let now = now_iso();
    if on {
        conn.execute(
            "INSERT INTO person_role (id, person_id, role_key, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(person_id, role_key) DO UPDATE SET deleted = 0, modified_at = excluded.modified_at",
            params![new_id(), person, key, now],
        )?;
    } else {
        conn.execute("UPDATE person_role SET deleted = 1, modified_at = ?3 WHERE person_id = ?1 AND role_key = ?2", params![person, key, now])?;
    }
    Ok(())
}

/// The roles and the six settings, for the screens.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoleBookView {
    pub status: String,
    pub rungs: Vec<Rung>,
    pub roles: Vec<Role>,
    pub work_status: Vec<(String, String)>,
    pub interests: Vec<(String, String)>,
    pub attribution: String,
}

pub fn book_view() -> RoleBookView {
    RoleBookView {
        status: book().status.clone(),
        rungs: book().rungs.clone(),
        roles: book().roles.clone(),
        work_status: WORK_STATUS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        interests: RIASEC.iter().map(|c| (c.to_string(), interest_name(*c).to_string())).collect(),
        attribution: ONET_ATTRIBUTION.into(),
    }
}

#[cfg(test)]
mod tests;
