//! Life stages, headship, the household calling order, and death records (batch A).
//!
//! ```text
//!   date of birth ──► life stage (child, transitional adult 14-17, adult 18-20,
//!                     maturity 21-25, unique person 26+); "emancipated" counts
//!                     only in the transitional stage
//!   heads + Husband/Wife relations ──► the supreme head
//!   heads first, then oldest to youngest ──► the household calling order;
//!                     each minor stays with their parents (or as chosen), anyone who
//!                     needs care with their next of kin
//!   death record ──► person marked deleted (out of every plan and figure),
//!                     a snapshot kept for In Memory, and what they left
//!                     offered to the living
//! ```

use super::relations::{self, HOUSEHOLD};
use crate::db::{self, now_iso};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}
fn herr(e: super::HouseholdError) -> InvError {
    match e {
        super::HouseholdError::Invalid(m) => InvError::Invalid(m),
        super::HouseholdError::Db(d) => InvError::Db(d),
    }
}

// ------------------------------------------------------------- life stage

/// (key, label) for an age. `emancipated` matters only from 14 to 17.
pub fn life_stage(age: Option<i32>, emancipated: bool) -> (&'static str, &'static str) {
    match age {
        None => ("unknown", "Life stage unknown (no date of birth)"),
        Some(a) if a < 14 => ("child", "Child"),
        Some(a) if a < 18 && emancipated => ("transitional", "Transitional adult (emancipated or trusted as an adult)"),
        Some(a) if a < 18 => ("transitional", "Transitional adult"),
        Some(a) if a < 21 => ("adult", "Adult"),
        Some(a) if a < 26 => ("maturity", "Maturity"),
        Some(_) => ("unique", "Unique person"),
    }
}

/// Counted as an adult: 18 or over, or 14-17 and emancipated or trusted as an adult.
pub fn is_adult(age: Option<i32>, emancipated: bool) -> bool {
    match age {
        Some(a) if a >= 18 => true,
        Some(a) if a >= 14 => emancipated,
        _ => false,
    }
}

// --------------------------------------------------------------- headship

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Headship {
    pub id: String,
    pub name: String,
    /// Why this person: "husband", "wife with children", "oldest head".
    pub reason: String,
}

#[derive(Debug, Clone)]
struct Member {
    id: String,
    name: String,
    sex: Option<String>,
    age: Option<i32>,
    head: bool,
    needs_care: bool,
    emancipated: bool,
}

fn members(conn: &Connection, today: &str) -> Result<Vec<Member>, InvError> {
    let t = parse_date(today)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, sex, birth_date, head_of_household, needs_care, emancipated FROM person
         WHERE deleted = 0 AND circle_id = ?1 ORDER BY birth_date IS NULL, birth_date, name",
    )?;
    let rows = stmt.query_map([HOUSEHOLD], |r| {
        let b: Option<String> = r.get(3)?;
        Ok(Member {
            id: r.get(0)?,
            name: r.get(1)?,
            sex: r.get(2)?,
            age: b.as_deref().and_then(|b| parse_date(b).ok()).map(|b| crate::profile::age_years(b, t)),
            head: r.get::<_, i64>(4)? == 1,
            needs_care: r.get::<_, i64>(5)? == 1,
            emancipated: r.get::<_, i64>(6)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The supreme head: a head who is Husband to someone in the household; else a
/// wife (or mother) heading the household alone with her children; else the
/// oldest head. Headship carries more responsibility, not more power.
pub fn supreme_head(conn: &Connection, today: &str) -> Result<Option<Headship>, InvError> {
    let ms = members(conn, today)?;
    let rels = relations::list(conn).map_err(herr)?;
    let living = |id: &str| ms.iter().any(|m| m.id == id);
    let has_role = |id: &str, roles: &[&str]| rels.iter().any(|r| r.person_id == id && living(&r.other_id) && roles.contains(&r.role.as_str()));
    let heads: Vec<&Member> = ms.iter().filter(|m| m.head).collect();
    if let Some(h) = heads.iter().find(|m| has_role(&m.id, &["husband"])) {
        return Ok(Some(Headship { id: h.id.clone(), name: h.name.clone(), reason: "husband".into() }));
    }
    if let Some(h) = heads.iter().find(|m| m.sex.as_deref() == Some("female") && has_role(&m.id, &["mother", "parent"])) {
        return Ok(Some(Headship { id: h.id.clone(), name: h.name.clone(), reason: "wife with children".into() }));
    }
    Ok(heads.first().map(|h| Headship { id: h.id.clone(), name: h.name.clone(), reason: "oldest head".into() }))
}

// --------------------------------------------------- household calling order

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HouseCall {
    pub id: String,
    pub name: String,
    pub phone: Option<String>,
    pub age: Option<i32>,
    pub stage: String,
    pub head: bool,
    pub supreme: bool,
    pub needs_care: bool,
    /// Who they stay with or keep close contact with (minors and anyone who needs care).
    pub stays_with: Option<String>,
    pub stays_reason: Option<String>,
    /// The adults they stay with (one or both parents, or as the household chose).
    pub stays_with_ids: Vec<String>,
    /// The household chose who they stay with (Emergency Plans).
    pub stays_custom: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HouseOrder {
    pub people: Vec<HouseCall>,
    /// The household has reordered it by hand.
    pub custom: bool,
}

const KIN: &[&[&str]] = &[&["husband", "wife", "spouse"], &["father", "mother", "parent"], &["son", "daughter", "child"], &["sibling"], &["grandparent", "grandchild", "sibling_in_law", "other_relative"]];

/// Heads first (the supreme head at the top), then everyone else from oldest
/// to youngest; a saved order wins, with anyone new added by the same rule.
pub fn household_order(conn: &Connection, today: &str) -> Result<HouseOrder, InvError> {
    let ms = members(conn, today)?;
    let rels = relations::list(conn).map_err(herr)?;
    let sup = supreme_head(conn, today)?.map(|h| h.id);
    let mut default: Vec<&Member> = vec![];
    if let Some(s) = &sup {
        default.extend(ms.iter().filter(|m| &m.id == s));
    }
    default.extend(ms.iter().filter(|m| m.head && Some(&m.id) != sup.as_ref()));
    default.extend(ms.iter().filter(|m| !m.head));
    let saved: Vec<String> = conn
        .query_row("SELECT value FROM household_setting WHERE key = 'household_call_order'", [], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let custom = !saved.is_empty();
    let mut order: Vec<&Member> = saved.iter().filter_map(|id| ms.iter().find(|m| &m.id == id)).collect();
    for m in default {
        if !order.iter().any(|o| o.id == m.id) {
            order.push(m);
        }
    }
    let adults: Vec<&Member> = ms.iter().filter(|m| is_adult(m.age, m.emancipated) && !m.needs_care).collect();
    let phone = |id: &str| -> Option<String> { conn.query_row("SELECT phone FROM person WHERE id = ?1", [id], |r| r.get(0)).ok().flatten() };
    let chosen = stays_chosen(conn)?;
    let people = order
        .iter()
        .map(|m| {
            let (with, stays_reason): (Vec<&&Member>, Option<String>) = stays(m, &adults, &rels, chosen.get(&m.id));
            let stays_with = (!with.is_empty()).then(|| with.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" and "));
            HouseCall {
                id: m.id.clone(),
                name: m.name.clone(),
                phone: phone(&m.id),
                age: m.age,
                stage: life_stage(m.age, m.emancipated).1.to_string(),
                head: m.head,
                supreme: sup.as_deref() == Some(m.id.as_str()),
                needs_care: m.needs_care,
                stays_with,
                stays_reason,
                stays_with_ids: with.iter().map(|a| a.id.clone()).collect(),
                stays_custom: chosen.get(&m.id).is_some_and(|v| !v.is_empty()),
            }
        })
        .collect();
    Ok(HouseOrder { people, custom })
}

/// Who a minor, or anyone who needs care, stays with (user decision 2026-11-24):
/// as the household chose, else a minor stays with their parents (one or both),
/// else the nearest kin (grandparent, adult sibling, other relative: a niece or
/// nephew with an aunt or uncle), else the oldest adult. Anyone who needs care
/// stays with their next of kin.
fn stays<'a>(m: &Member, adults: &'a [&'a Member], rels: &[relations::Relation], chosen: Option<&Vec<String>>) -> (Vec<&'a &'a Member>, Option<String>) {
    let others: Vec<&&Member> = adults.iter().filter(|a| a.id != m.id).collect();
    if let Some(ids) = chosen {
        let picked: Vec<&&Member> = others.iter().copied().filter(|a| ids.contains(&a.id)).collect();
        if !picked.is_empty() {
            return (picked, Some("chosen by the household".into()));
        }
    }
    let is = |a: &Member, roles: &[&str]| rels.iter().any(|r| r.person_id == a.id && r.other_id == m.id && roles.contains(&r.role.as_str()));
    if m.needs_care {
        let kin = KIN.iter().find_map(|roles| others.iter().copied().find(|a| is(a, roles)));
        return match kin.or_else(|| others.first().copied()) {
            Some(k) => (vec![k], Some(if kin.is_some() { "next of kin (needs care)" } else { "oldest adult able to give care (no kin recorded)" }.into())),
            None => (vec![], None),
        };
    }
    if m.age.is_none() || is_adult(m.age, m.emancipated) {
        return (vec![], None);
    }
    let parents: Vec<&&Member> = others.iter().copied().filter(|a| is(a, &["father", "mother", "parent"])).collect();
    if !parents.is_empty() {
        let why = if parents.len() == 1 { "a parent" } else { "their parents" };
        return (parents, Some(why.into()));
    }
    let kin = [&["grandparent"][..], &["sibling"], &["sibling_in_law", "other_relative"]].iter().find_map(|roles| others.iter().copied().find(|a| is(a, roles)));
    match kin {
        Some(k) => (vec![k], Some("nearest kin (no parent in the household)".into())),
        None => match others.first() {
            Some(a) => (vec![*a], Some("oldest adult able to give care (no parent or kin recorded)".into())),
            None => (vec![], None),
        },
    }
}

/// The household's own choices: person id -> the adults they stay with.
fn stays_chosen(conn: &Connection) -> Result<std::collections::HashMap<String, Vec<String>>, InvError> {
    Ok(conn
        .query_row("SELECT value FROM household_setting WHERE key = 'stays_with'", [], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// Choose the adults a minor (or anyone who needs care) stays with; an empty list goes back to the default.
pub fn set_stays_with(conn: &Connection, person: &str, adults: &[String], today: &str) -> Result<(), InvError> {
    let ms = members(conn, today)?;
    let m = ms.iter().find(|x| x.id == person).ok_or_else(|| bad("That person is no longer in the household."))?;
    if is_adult(m.age, m.emancipated) && !m.needs_care {
        return Err(bad("Only a minor, or someone who needs care, is placed with an adult."));
    }
    for a in adults {
        let ok = ms.iter().any(|x| &x.id == a && x.id != person && is_adult(x.age, x.emancipated) && !x.needs_care);
        if !ok {
            return Err(bad("Choose adults in the household who don't need care themselves."));
        }
    }
    let mut chosen = stays_chosen(conn)?;
    if adults.is_empty() {
        chosen.remove(person);
    } else {
        chosen.insert(person.to_string(), adults.to_vec());
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('stays_with', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![serde_json::to_string(&chosen).unwrap(), now_iso()],
    )?;
    db::log_change(conn, "household_setting", Some(person), "saved", &format!("Who {} stays with", m.name))?;
    Ok(())
}

/// Save the household's own order; an empty list goes back to the default.
pub fn save_household_order(conn: &Connection, ids: &[String]) -> Result<(), InvError> {
    if ids.is_empty() {
        conn.execute("DELETE FROM household_setting WHERE key = 'household_call_order'", [])?;
    } else {
        let mut seen = std::collections::HashSet::new();
        let keep: Vec<&String> = ids.iter().filter(|i| seen.insert(i.to_string())).collect();
        conn.execute(
            "INSERT INTO household_setting (key, value, modified_at) VALUES ('household_call_order', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
            params![serde_json::to_string(&keep).unwrap(), now_iso()],
        )?;
    }
    db::log_change(conn, "household_setting", None, "saved", "Household calling order")?;
    Ok(())
}

// ------------------------------------------------------------ death records

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LeftItem {
    /// duty, kit, grab, pickup, succession, calling, out_of_town, skill, head
    pub kind: String,
    /// The row to hand over (plan_role id, kit id, product id), when it can be handed over here.
    pub ref_id: Option<String>,
    pub what: String,
    /// The living who could take it up, best first.
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub why: String,
}

fn ids_json(conn: &Connection, key: &str) -> Result<Vec<String>, InvError> {
    Ok(conn
        .query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// What a person holds now: duties, kits they carry, things they grab, pickups,
/// their place in the succession and calling orders, skills only they hold.
pub fn holdings(conn: &Connection, id: &str, today: &str) -> Result<Vec<LeftItem>, InvError> {
    let ms = members(conn, today)?;
    // Candidates: the living adults of the household, heads first, then those with the fewest duties.
    let duty_count = |pid: &str| -> i64 { conn.query_row("SELECT count(*) FROM plan_role WHERE person_id = ?1 AND deleted = 0", [pid], |r| r.get(0)).unwrap_or(0) };
    let mut cands: Vec<(&Member, i64)> = ms.iter().filter(|m| m.id != id && is_adult(m.age, m.emancipated) && !m.needs_care).map(|m| (m, duty_count(&m.id))).collect();
    cands.sort_by(|a, b| b.0.head.cmp(&a.0.head).then(a.1.cmp(&b.1)));
    let base: Vec<Candidate> = cands
        .iter()
        .map(|(m, n)| Candidate { id: m.id.clone(), name: m.name.clone(), why: format!("{}{} duties now", if m.head { "head of household, " } else { "" }, n) })
        .collect();
    let mut out = vec![];
    let plan_name = |pid: &Option<String>| -> String {
        match pid {
            None => "every plan".into(),
            Some(p) => conn.query_row("SELECT title FROM emergency_plan WHERE id = ?1", [p], |r| r.get::<_, String>(0)).unwrap_or_else(|_| "a plan".into()),
        }
    };
    let roles: Vec<(String, Option<String>, String, bool)> = conn
        .prepare("SELECT id, plan_id, duty, lead FROM plan_role WHERE person_id = ?1 AND deleted = 0")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? == 1)))?
        .collect::<Result<_, _>>()?;
    for (rid, pid, duty, lead) in roles {
        out.push(LeftItem {
            kind: "duty".into(),
            ref_id: Some(rid),
            what: format!("{} ({}) in {}", crate::emergency::duty_label(&duty), if lead { "lead" } else { "backup" }, plan_name(&pid)),
            candidates: base.clone(),
        });
    }
    let kits: Vec<(String, String)> = conn
        .prepare("SELECT k.id, l.name FROM kit k JOIN location l ON l.id = k.location_id WHERE k.carrier_id = ?1 AND k.deleted = 0")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (k, name) in kits {
        out.push(LeftItem { kind: "kit".into(), ref_id: Some(k), what: format!("Carries the kit \"{name}\""), candidates: base.clone() });
    }
    let grabs: Vec<(String, String)> = conn
        .prepare("SELECT id, name FROM product WHERE grabber_id = ?1 AND deleted = 0")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (p, name) in grabs {
        out.push(LeftItem { kind: "grab".into(), ref_id: Some(p), what: format!("Grabs \"{name}\" when leaving"), candidates: base.clone() });
    }
    let pickups: Vec<(String, String)> = conn
        .prepare("SELECT place, authorized FROM child_pickup WHERE deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (place, auth) in pickups {
        let a: Vec<String> = serde_json::from_str(&auth).unwrap_or_default();
        if a.iter().any(|x| x == id) {
            out.push(LeftItem { kind: "pickup".into(), ref_id: None, what: format!("Allowed to pick up from {place} (change it on Emergency Plans)"), candidates: base.clone() });
        }
    }
    if let Some(pos) = ids_json(conn, "succession")?.iter().position(|x| x == id) {
        out.push(LeftItem { kind: "succession".into(), ref_id: None, what: format!("Number {} in who takes charge (change it on Emergency Plans)", pos + 1), candidates: base.clone() });
    }
    let comms: serde_json::Value = conn
        .query_row("SELECT value FROM household_setting WHERE key = 'comms_plan'", [], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if comms.get("outOfTownId").and_then(|v| v.as_str()) == Some(id) {
        out.push(LeftItem { kind: "out_of_town".into(), ref_id: None, what: "The out-of-town contact (choose another on Emergency Plans)".into(), candidates: vec![] });
    }
    let only: Vec<String> = conn
        .prepare(
            "SELECT s.name FROM person_skill ps JOIN skill s ON s.id = ps.skill_id
             WHERE ps.person_id = ?1 AND ps.deleted = 0 AND ps.level >= 3
               AND NOT EXISTS (SELECT 1 FROM person_skill o JOIN person p ON p.id = o.person_id
                               WHERE o.skill_id = ps.skill_id AND o.person_id != ?1 AND o.deleted = 0 AND o.level >= 3 AND p.deleted = 0)
             ORDER BY s.name",
        )?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for s in only {
        out.push(LeftItem { kind: "skill".into(), ref_id: None, what: format!("The only one Proficient or better in {s}: someone should learn it"), candidates: base.clone() });
    }
    Ok(out)
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Memorial {
    pub person_id: String,
    pub name: String,
    pub household: bool,
    pub died_on: String,
    pub note: Option<String>,
    pub last_roles: Vec<String>,
    pub associated: Vec<String>,
}

/// Record a death. The person drops out of every plan, list and figure; what
/// they held is returned so the living can take it up. A husband's wife
/// becomes a head of household (supreme headship follows the rules above).
pub fn record_death(conn: &Connection, id: &str, died_on: &str, note: Option<&str>, today: &str) -> Result<Vec<LeftItem>, InvError> {
    parse_date(died_on).map_err(|_| bad("Date of death: use a date like 2026-05-31."))?;
    if died_on > today {
        return Err(bad("The date of death can't be in the future."));
    }
    let (name, circle, birth): (String, String, Option<String>) = conn
        .query_row("SELECT name, circle_id, birth_date FROM person WHERE id = ?1 AND deleted = 0", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| bad("That person is no longer listed."))?;
    if birth.as_deref().is_some_and(|b| died_on < b) {
        return Err(bad("The date of death is before the date of birth."));
    }
    let left = holdings(conn, id, today)?;
    let rels = relations::list(conn).map_err(herr)?;
    let mut associated: Vec<String> = rels.iter().filter(|r| r.person_id == id).map(|r| format!("{} to {}", r.label, r.other)).collect();
    let groups: Vec<String> = conn
        .prepare("SELECT g.name FROM contact_group_member m JOIN contact_group g ON g.id = m.group_id WHERE m.person_id = ?1 AND m.deleted = 0 AND g.deleted = 0")
        .and_then(|mut s| s.query_map([id], |r| r.get(0))?.collect())
        .unwrap_or_default();
    associated.extend(groups.into_iter().map(|g| format!("Member of {g}")));
    if circle != HOUSEHOLD {
        associated.insert(0, crate::people::circle_name(&circle).to_string());
    }
    let tx = db::Atomic::begin(conn)?;
    // A widow takes up headship.
    let husband = rels.iter().filter(|r| r.person_id == id && r.role == "husband").map(|r| r.other_id.clone()).collect::<Vec<_>>();
    for w in &husband {
        conn.execute("UPDATE person SET head_of_household = 1, modified_at = ?2 WHERE id = ?1 AND deleted = 0", params![w, now_iso()])?;
    }
    conn.execute(
        "INSERT INTO person_death (person_id, died_on, note, name, circle_id, last_roles, associated, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            died_on,
            note.map(str::trim).filter(|n| !n.is_empty()),
            name,
            circle,
            serde_json::to_string(&left.iter().map(|l| l.what.clone()).collect::<Vec<_>>()).unwrap(),
            serde_json::to_string(&associated).unwrap(),
            now_iso()
        ],
    )?;
    conn.execute("UPDATE person SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "person", Some(id), "died", &format!("Death recorded: {name}, {died_on}"))?;
    tx.commit()?;
    // Their own duties and kits are listed with the living who could take them; the rows stay until handed over.
    Ok(left)
}

/// What a person who has died left that is still waiting for someone.
pub fn left_open(conn: &Connection, id: &str, today: &str) -> Result<Vec<LeftItem>, InvError> {
    let alive: i64 = conn.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))?;
    if alive > 0 {
        return Err(bad("That person is living."));
    }
    // holdings() reads by id, so it still finds rows held by the deceased.
    Ok(holdings(conn, id, today)?.into_iter().filter(|l| l.ref_id.is_some()).collect())
}

/// Hand one thing over: a duty, a kit to carry, or an item to grab.
pub fn take_over(conn: &Connection, kind: &str, ref_id: &str, person_id: &str) -> Result<(), InvError> {
    let name: String = conn
        .query_row("SELECT name FROM person WHERE id = ?1 AND deleted = 0", [person_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("Choose someone living."))?;
    let n = match kind {
        "duty" => conn.execute("UPDATE plan_role SET person_id = ?2, modified_at = ?3 WHERE id = ?1 AND deleted = 0", params![ref_id, person_id, now_iso()])?,
        "kit" => conn.execute("UPDATE kit SET carrier_id = ?2, modified_at = ?3 WHERE id = ?1", params![ref_id, person_id, now_iso()])?,
        "grab" => conn.execute("UPDATE product SET grabber_id = ?2, modified_at = ?3 WHERE id = ?1", params![ref_id, person_id, now_iso()])?,
        _ => return Err(bad("That can't be handed over here.")),
    };
    if n == 0 {
        return Err(bad("Not found."));
    }
    db::log_change(conn, kind, Some(ref_id), "handed_over", &format!("Taken up by {name}"))?;
    Ok(())
}

pub fn memorials(conn: &Connection) -> Result<Vec<Memorial>, InvError> {
    let rows: Vec<(String, String, String, String, Option<String>, String, String)> = conn
        .prepare("SELECT person_id, name, circle_id, died_on, note, last_roles, associated FROM person_death ORDER BY died_on DESC, name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(person_id, name, circle, died_on, note, roles, assoc)| Memorial {
            person_id,
            name,
            household: circle == HOUSEHOLD,
            died_on,
            note,
            last_roles: serde_json::from_str(&roles).unwrap_or_default(),
            associated: serde_json::from_str(&assoc).unwrap_or_default(),
        })
        .collect())
}

/// Remove a death record entered by mistake: the person is listed again.
pub fn undo_death(conn: &Connection, id: &str) -> Result<(), InvError> {
    let name: String = conn.query_row("SELECT name FROM person_death WHERE person_id = ?1", [id], |r| r.get(0)).optional()?.ok_or_else(|| bad("No death record."))?;
    let tx = db::Atomic::begin(conn)?;
    conn.execute("DELETE FROM person_death WHERE person_id = ?1", [id])?;
    conn.execute("UPDATE person SET deleted = 0, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    db::log_change(conn, "person", Some(id), "restored", &format!("Death record removed (entered by mistake): {name}"))?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};

    const TODAY: &str = "2026-11-22";

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        (dir, c)
    }
    fn person(c: &Connection, name: &str, sex: &str, born: &str, head: bool) -> String {
        household::save(c, None, &PersonInput { name: name.into(), sex: Some(sex.into()), birth_date: Some(born.into()), head_of_household: head, ..Default::default() }, TODAY).unwrap()
    }

    #[test]
    fn life_stages_follow_the_age_and_emancipation_counts_only_from_14_to_17() {
        assert_eq!(life_stage(Some(13), true).0, "child");
        assert_eq!(life_stage(Some(15), false).1, "Transitional adult");
        assert_eq!(life_stage(Some(18), false).0, "adult");
        assert_eq!(life_stage(Some(21), false).0, "maturity");
        assert_eq!(life_stage(Some(26), false).1, "Unique person");
        assert!(is_adult(Some(16), true) && !is_adult(Some(16), false) && !is_adult(Some(12), true));

        let (_d, c) = db();
        let teen = household::save(&c, None, &PersonInput { name: "Ann".into(), birth_date: Some("2010-01-01".into()), emancipated: true, ..Default::default() }, TODAY).unwrap();
        let kid = household::save(&c, None, &PersonInput { name: "Bo".into(), birth_date: Some("2020-01-01".into()), emancipated: true, ..Default::default() }, TODAY).unwrap();
        let list = household::list(&c, TODAY).unwrap();
        let get = |id: &str| list.iter().find(|p| p.id == id).unwrap().clone();
        assert!(get(&teen).emancipated);
        assert_eq!(get(&teen).life_stage, "transitional");
        assert!(!get(&kid).emancipated, "a child can't be marked emancipated");
    }

    #[test]
    fn the_husband_is_supreme_head_the_calling_order_pairs_minors_and_a_death_hands_over() {
        let (_d, c) = db();
        let kaia = person(&c, "Kaia", "female", "1992-04-01", true);
        let jacob = person(&c, "Jacob", "male", "1990-03-01", true);
        let grandma = person(&c, "Grandma", "female", "1950-01-01", false);
        let felix = person(&c, "Felix", "male", "2024-01-01", false);
        conn_flag(&c, &grandma);
        relations::set(&c, &jacob, &kaia, Some("husband"), None, false).unwrap();
        relations::set(&c, &kaia, &felix, Some("mother"), None, false).unwrap();
        relations::set(&c, &kaia, &grandma, Some("daughter"), None, false).unwrap();
        let h = supreme_head(&c, TODAY).unwrap().unwrap();
        assert_eq!((h.name.as_str(), h.reason.as_str()), ("Jacob", "husband"));

        // Heads first (the supreme head on top), then oldest to youngest.
        let o = household_order(&c, TODAY).unwrap();
        assert_eq!(o.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Jacob", "Kaia", "Grandma", "Felix"]);
        assert!(!o.custom);
        let jp_line = o.people.iter().find(|p| p.name == "Felix").unwrap();
        assert_eq!((jp_line.stays_with.as_deref(), jp_line.stays_reason.as_deref()), (Some("Kaia"), Some("a parent")), "a minor stays with a parent");
        // Both parents recorded: with both. Chosen by hand: with whom the household chose; empty goes back.
        relations::set(&c, &jacob, &felix, Some("father"), None, false).unwrap();
        let both = |c: &Connection| household_order(c, TODAY).unwrap().people.into_iter().find(|p| p.name == "Felix").unwrap();
        assert_eq!(both(&c).stays_with_ids.len(), 2);
        assert_eq!(both(&c).stays_reason.as_deref(), Some("their parents"));
        set_stays_with(&c, &felix, &[jacob.clone()], TODAY).unwrap();
        assert_eq!((both(&c).stays_with.as_deref(), both(&c).stays_custom), (Some("Jacob"), true));
        assert!(set_stays_with(&c, &felix, &[grandma.clone()], TODAY).is_err(), "someone who needs care can't take a child");
        assert!(set_stays_with(&c, &jacob, &[kaia.clone()], TODAY).is_err(), "an adult isn't placed");
        set_stays_with(&c, &felix, &[], TODAY).unwrap();
        assert!(!both(&c).stays_custom);
        let gm = o.people.iter().find(|p| p.name == "Grandma").unwrap();
        assert_eq!(gm.stays_with.as_deref(), Some("Kaia"), "needs care: next of kin (her daughter)");
        // Reordered by hand, then back to the default.
        save_household_order(&c, &[kaia.clone(), jacob.clone()]).unwrap();
        let o = household_order(&c, TODAY).unwrap();
        assert_eq!(o.people[0].name, "Kaia");
        assert!(o.custom);
        save_household_order(&c, &[]).unwrap();
        assert!(!household_order(&c, TODAY).unwrap().custom);

        // Jacob holds a duty; when he dies it is offered to the living.
        let role = crate::emergency::save_role(&c, None, &crate::emergency::RoleInput { plan_id: None, person_id: jacob.clone(), duty: "shutoffs".into(), detail: None, lead: true }).unwrap();
        assert!(record_death(&c, &jacob, "2027-01-01", None, TODAY).is_err(), "not in the future");
        let left = record_death(&c, &jacob, "2026-11-01", Some("At peace"), TODAY).unwrap();
        assert!(left.iter().any(|l| l.kind == "duty" && l.ref_id.as_deref() == Some(role.as_str())));
        assert_eq!(left[0].candidates[0].name, "Kaia");
        // Gone from the household, the roles and the calling order; the widow is the supreme head.
        assert!(household::list(&c, TODAY).unwrap().iter().all(|p| p.name != "Jacob"));
        assert!(crate::emergency::roles(&c).unwrap().is_empty());
        let h = supreme_head(&c, TODAY).unwrap().unwrap();
        assert_eq!((h.name.as_str(), h.reason.as_str()), ("Kaia", "wife with children"));
        assert_eq!(left_open(&c, &jacob, TODAY).unwrap().len(), 1);
        take_over(&c, "duty", &role, &kaia).unwrap();
        assert_eq!(crate::emergency::roles(&c).unwrap()[0].person, "Kaia");
        assert!(left_open(&c, &jacob, TODAY).unwrap().is_empty());
        let m = memorials(&c).unwrap();
        assert_eq!(m[0].name, "Jacob");
        assert!(m[0].last_roles[0].starts_with("Shutoffs") || m[0].last_roles[0].contains("lead"), "{:?}", m[0].last_roles);
        assert!(m[0].associated.iter().any(|a| a == "Husband to Kaia"), "{:?}", m[0].associated);
        // Entered by mistake: restored.
        undo_death(&c, &jacob).unwrap();
        assert!(household::list(&c, TODAY).unwrap().iter().any(|p| p.name == "Jacob"));
        assert!(memorials(&c).unwrap().is_empty());
    }

    fn conn_flag(c: &Connection, id: &str) {
        c.execute("UPDATE person SET needs_care = 1 WHERE id = ?1", [id]).unwrap();
    }
}
