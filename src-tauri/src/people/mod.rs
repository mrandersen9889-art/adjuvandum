//! Human capital and relationships (Phase 5; spec, "Human Capital and
//! Relationships").
//!
//! ```text
//! person (outer circle) ─┬─< person_relation   one row each way: "Mark is neighbor to Jacob" / "Jacob is neighbor to Mark"
//!                        ├─< person_skill      the same table as household skills, so a skill search finds everyone
//!                        ├─< person_resource   truck, generator, well, chainsaw, radio; the needs each serves
//!                        ├─< person_availability  likely / maybe / unlikely per scenario ('default' where none is set)
//!                        └─< help_log          help given and received
//! ```
//!
//! Outside contacts are `person` rows outside the household circle, so the
//! household's own figures (energy needs, allergies, pathways, strengths)
//! never count them. Test Run (Phase 6) counts on a person only when they are
//! rated "yes" or "likely" for that scenario: `counts_on`.

pub mod network;
pub mod socialmap;
pub mod stay;
pub mod trust;
#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso};
use crate::household::relations::{self, clear_pair, insert_pair, HOUSEHOLD};
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

fn text(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}

// ------------------------------------------------------------------ circles

/// The circles an outside contact can belong to, closest first.
pub const CIRCLES: &[(&str, &str)] = &[
    ("c0000000-0000-4000-8000-000000000002", "Extended family"),
    ("c0000000-0000-4000-8000-000000000007", "Close friends"),
    ("c0000000-0000-4000-8000-000000000006", "Friends"),
    ("c0000000-0000-4000-8000-000000000003", "Neighbors"),
    ("c0000000-0000-4000-8000-000000000004", "Parish, town and civic"),
];

pub fn circle_name(id: &str) -> &'static str {
    if id == HOUSEHOLD {
        return "Household";
    }
    CIRCLES.iter().find(|(c, _)| *c == id).map(|(_, n)| *n).unwrap_or("Other")
}

// -------------------------------------------------------------------- roles

/// Roles chosen for an outside contact, as "what they are to us": (key, label, family?).
pub const CONTACT_ROLES: &[(&str, &str, bool)] = &[
    ("father", "Father", true),
    ("mother", "Mother", true),
    ("son", "Son", true),
    ("daughter", "Daughter", true),
    ("sibling", "Sibling", true),
    ("grandparent", "Grandparent", true),
    ("grandchild", "Grandchild", true),
    ("uncle", "Uncle", true),
    ("aunt", "Aunt", true),
    ("nephew", "Nephew", true),
    ("niece", "Niece", true),
    ("cousin", "Cousin", true),
    ("father_in_law", "Father-in-law", true),
    ("mother_in_law", "Mother-in-law", true),
    ("son_in_law", "Son-in-law", true),
    ("daughter_in_law", "Daughter-in-law", true),
    ("sibling_in_law", "Sibling-in-law", true),
    ("godfather", "Godfather", true),
    ("godmother", "Godmother", true),
    ("godson", "Godson", true),
    ("goddaughter", "Goddaughter", true),
    ("other_relative", "Other relative", true),
    ("friend", "Friend", false),
    ("neighbor", "Neighbor", false),
    ("fellow_parishioner", "Fellow parishioner", false),
    ("priest", "Priest/Pastor", false),
    ("parishioner", "Parishioner", false),
    ("professional_associate", "Professional associate", false),
    ("coworker", "Coworker", false),
    ("employer", "Employer", false),
    ("employee", "Employee", false),
    ("doctor", "Doctor", false),
    ("patient", "Patient", false),
    ("teacher", "Teacher", false),
    ("student", "Student", false),
    ("engineer", "Engineer", false),
    ("provider", "Provides a service (mechanic, plumber, electrician...)", false),
    ("client", "Client", false),
    ("mentor", "Mentor", false),
    ("mentee", "Mentee", false),
    ("acquaintance", "Acquaintance", false),
];

/// Labels for roles written only as a reverse (sex not set).
const REVERSE_ONLY: &[(&str, &str)] = &[
    ("aunt_uncle", "Aunt or uncle"),
    ("niece_nephew", "Niece or nephew"),
    ("parent_in_law", "Parent-in-law"),
    ("child_in_law", "Child-in-law"),
    ("godparent", "Godparent"),
    ("godchild", "Godchild"),
];

pub fn role_label(role: &str) -> &'static str {
    CONTACT_ROLES
        .iter()
        .find(|(k, _, _)| *k == role)
        .map(|(_, l, _)| *l)
        .or_else(|| REVERSE_ONLY.iter().find(|(k, _)| *k == role).map(|(_, l)| *l))
        .unwrap_or("Related")
}

/// Short label for reading a relation in a sentence ("Mark is neighbor to Jacob").
fn short_label(role: &str) -> &'static str {
    match role {
        "provider" => "Service provider",
        "priest" => "Priest/Pastor",
        r => {
            let l = role_label(r);
            if l == "Related" {
                relations::label(r)
            } else {
                l
            }
        }
    }
}

/// The reverse of a role, worded by the sex of the person it describes.
pub fn inverse(role: &str, sex: Option<&str>) -> &'static str {
    let by_sex = |m: &'static str, f: &'static str, n: &'static str| match sex {
        Some("male") => m,
        Some("female") => f,
        _ => n,
    };
    match role {
        "uncle" | "aunt" | "aunt_uncle" => by_sex("nephew", "niece", "niece_nephew"),
        "nephew" | "niece" | "niece_nephew" => by_sex("uncle", "aunt", "aunt_uncle"),
        "father_in_law" | "mother_in_law" | "parent_in_law" => by_sex("son_in_law", "daughter_in_law", "child_in_law"),
        "son_in_law" | "daughter_in_law" | "child_in_law" => by_sex("father_in_law", "mother_in_law", "parent_in_law"),
        "godfather" | "godmother" | "godparent" => by_sex("godson", "goddaughter", "godchild"),
        "godson" | "goddaughter" | "godchild" => by_sex("godfather", "godmother", "godparent"),
        "employer" => "employee",
        "employee" => "employer",
        "priest" => "parishioner",
        "parishioner" => "priest",
        "mentor" => "mentee",
        "mentee" => "mentor",
        "doctor" => "patient",
        "patient" => "doctor",
        "teacher" => "student",
        "student" => "teacher",
        "engineer" => "client",
        "provider" => "client",
        "client" => "provider",
        "cousin" | "friend" | "neighbor" | "professional_associate" | "coworker" | "fellow_parishioner" | "acquaintance" => {
            CONTACT_ROLES.iter().find(|(k, _, _)| *k == role).map(|(k, _, _)| *k).unwrap_or("acquaintance")
        }
        other => relations::inverse(other, sex),
    }
}

fn is_family(role: &str) -> bool {
    CONTACT_ROLES.iter().any(|(k, _, f)| *k == role && *f)
}

// ---------------------------------------------------------------- scenarios

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    pub id: String,
    pub name: String,
    #[serde(alias = "availability_hint")]
    pub availability_hint: String,
}

/// The scenario library, in the Omaha order (data/reference/scenarios.json).
pub fn scenarios() -> Vec<Scenario> {
    #[derive(Deserialize)]
    struct File {
        scenarios: Vec<Scenario>,
    }
    static JSON: &str = include_str!("../../../data/reference/scenarios.json");
    serde_json::from_str::<File>(JSON).expect("data/reference/scenarios.json").scenarios
}

// ----------------------------------------------------------------- options

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleChoice {
    pub key: String,
    pub label: String,
    pub family: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub circles: Vec<Choice>,
    pub roles: Vec<RoleChoice>,
    pub scenarios: Vec<Scenario>,
    /// What a skill or resource can serve (the skills library's list).
    pub needs: Vec<Choice>,
    /// "Would they show up?": yes, likely, unsure, no.
    pub trust: Vec<Choice>,
    /// Kinds of organization (parish, school, utility...).
    pub org_kinds: Vec<Choice>,
}

/// "Would they show up?" Asked of every contact (Phase 8 network inputs).
pub const TRUST: &[(&str, &str)] = &[
    ("yes", "Yes, they would show up"),
    ("likely", "Likely"),
    ("unsure", "Unsure"),
    ("no", "No, not in a crisis"),
];

/// Kinds of organization a contact can be. Emergency services, government,
/// utilities, medical and charities are "linking" ties: they hold authority
/// or resources beyond the household's own circles.
pub const ORG_KINDS: &[(&str, &str, bool)] = &[
    ("parish", "Parish or church", false),
    ("school", "School or daycare", false),
    ("emergency_services", "Emergency services (fire, police, EMS, emergency management)", true),
    ("government", "Government office", true),
    ("utility", "Utility (power, water, gas)", true),
    ("medical", "Hospital, clinic or pharmacy", true),
    ("charity", "Charity or relief group", true),
    ("business", "Business or store", false),
    ("club", "Club or association", false),
    ("other", "Other organization", false),
];

pub fn trust_label(k: &str) -> &'static str {
    TRUST.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or("Not rated")
}

pub fn org_label(k: &str) -> &'static str {
    ORG_KINDS.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or("Organization")
}

pub fn options() -> Options {
    let lib = crate::library::library();
    Options {
        circles: CIRCLES.iter().map(|(k, l)| Choice { key: k.to_string(), label: l.to_string() }).collect(),
        roles: CONTACT_ROLES.iter().map(|(k, l, f)| RoleChoice { key: k.to_string(), label: l.to_string(), family: *f }).collect(),
        scenarios: scenarios(),
        needs: lib.serves.iter().map(|(k, l)| Choice { key: k.clone(), label: l.clone() }).collect(),
        trust: TRUST.iter().map(|(k, l)| Choice { key: k.to_string(), label: l.to_string() }).collect(),
        org_kinds: ORG_KINDS.iter().map(|(k, l, _)| Choice { key: k.to_string(), label: l.to_string() }).collect(),
    }
}

// ----------------------------------------------------------------- contacts

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct ContactInput {
    pub name: String,
    pub circle_id: String,
    pub sex: Option<String>,
    pub trade: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub radio: Option<String>,
    pub meeting_point: Option<String>,
    pub distance_miles: Option<f64>,
    pub walk_minutes: Option<i64>,
    pub drive_minutes: Option<i64>,
    pub may_need: Option<String>,
    pub notes: Option<String>,
    /// They have chosen to share what is kept here (spec, Privacy).
    pub consent: bool,
    /// "Would they show up?": yes, likely, unsure, no; None = not rated.
    pub trust: Option<String>,
    /// "person" (default) or "organization".
    pub contact_kind: Option<String>,
    /// For an organization: parish, school, utility... (ORG_KINDS).
    pub org_kind: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContactRelation {
    pub member_id: String,
    pub member: String,
    /// What the contact is to the member.
    pub role: String,
    pub label: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HeldSkill {
    pub id: String,
    pub skill: String,
    pub level: i64,
    pub level_name: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub serves: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    pub scenario: String,
    pub rating: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Help {
    pub id: String,
    pub direction: String,
    pub on_date: String,
    pub what: String,
    pub hours: Option<f64>,
    pub notes: Option<String>,
    pub recorded_at: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub circle_id: String,
    pub circle: String,
    pub household: bool,
    pub sex: Option<String>,
    pub trade: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub radio: Option<String>,
    pub meeting_point: Option<String>,
    pub distance_miles: Option<f64>,
    pub walk_minutes: Option<i64>,
    pub drive_minutes: Option<i64>,
    /// Filled in from the distance when no time was entered (2.4 mph on foot, 30 mph by car).
    pub walk_estimate: Option<i64>,
    pub drive_estimate: Option<i64>,
    pub may_need: Option<String>,
    pub notes: Option<String>,
    pub consent: bool,
    pub trust: Option<String>,
    pub trust_label: String,
    /// "person" or "organization".
    pub contact_kind: String,
    pub org_kind: Option<String>,
    pub org_label: Option<String>,
    /// Groups they belong to (Phase 8).
    pub groups: Vec<network::GroupRef>,
    /// Other contacts they know.
    pub knows: Vec<network::Known>,
    /// The day the consent box was first saved ticked.
    pub consent_on: Option<String>,
    /// Times they lived with us (arrival and departure).
    pub stays: Vec<stay::Stay>,
    pub relations: Vec<ContactRelation>,
    pub skills: Vec<HeldSkill>,
    pub resources: Vec<Resource>,
    pub availability: Vec<Availability>,
    pub help: Vec<Help>,
}

/// Walking speed for estimates: the average of a healthy adult's usual pace
/// (about 1.34 m/s, 3.0 mph) and the 0.8 m/s (1.8 mph) gait speed used to mark
/// frailty in older adults, so a group that includes someone infirm or in need
/// of care is not overpromised (user decision, 2026-11-19).
pub const WALK_MPH: f64 = 2.4;
/// Driving: an average 30 mph, for safe or delayed driving in an emergency.
pub const DRIVE_MPH: f64 = 30.0;

/// Minutes on foot at 2.4 mph, and by car at an average 30 mph (assumed).
pub fn estimate_minutes(miles: f64) -> (i64, i64) {
    ((miles * 60.0 / WALK_MPH).round() as i64, (miles * 60.0 / DRIVE_MPH).round().max(1.0) as i64)
}

fn circle_of(conn: &Connection, id: &str) -> Result<String, InvError> {
    conn.query_row("SELECT circle_id FROM person WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| bad("That person is no longer listed."))
}

fn require_contact(conn: &Connection, id: &str) -> Result<(), InvError> {
    if circle_of(conn, id)? == HOUSEHOLD {
        return Err(bad("That person is in the household; edit them on the Household screen."));
    }
    Ok(())
}

/// Create (id None) or update an outside contact. Returns the id.
pub fn save(conn: &Connection, id: Option<&str>, c: &ContactInput) -> Result<String, InvError> {
    let name = c.name.trim();
    if name.is_empty() {
        return Err(bad("Each person needs a name."));
    }
    if !CIRCLES.iter().any(|(k, _)| *k == c.circle_id) {
        return Err(bad("Choose a tier: extended family, close friends, friends, neighbors, or parish, town and civic."));
    }
    let sex = text(&c.sex);
    if sex.as_deref().is_some_and(|s| s != "female" && s != "male") {
        return Err(bad("Choose female or male."));
    }
    if c.distance_miles.is_some_and(|d| !(0.0..=10000.0).contains(&d)) {
        return Err(bad("Distance: enter miles from 0 up."));
    }
    if c.walk_minutes.is_some_and(|m| m < 0) || c.drive_minutes.is_some_and(|m| m < 0) {
        return Err(bad("Travel time can't be negative."));
    }
    if c.trust.as_deref().is_some_and(|t| !TRUST.iter().any(|x| x.0 == t)) {
        return Err(bad("Would they show up: choose yes, likely, unsure or no."));
    }
    let kind = c.contact_kind.as_deref().unwrap_or("person");
    if kind != "person" && kind != "organization" {
        return Err(bad("A contact is a person or an organization."));
    }
    let org_kind = if kind == "organization" { text(&c.org_kind) } else { None };
    if org_kind.as_deref().is_some_and(|o| !ORG_KINDS.iter().any(|x| x.0 == o)) {
        return Err(bad("Choose a kind of organization from the list."));
    }
    if let Some(id) = id {
        require_contact(conn, id)?;
    }
    let now = now_iso();
    // A new or changed rating on a contact entered directly means the household talked
    // with them: that confirms it (trust.rs). Someone known only through another waits
    // for an explicit "Reconfirmed".
    let (old_trust, indirect): (Option<String>, bool) = match id {
        Some(id) => conn
            .query_row("SELECT trust, met_through IS NOT NULL FROM person WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .unwrap_or((None, false)),
        None => (None, false),
    };
    let confirm = !indirect && text(&c.trust).is_some() && text(&c.trust) != old_trust;
    let tx = db::Atomic::begin(conn)?;
    let id = match id {
        Some(id) => id.to_string(),
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO person (id, circle_id, name, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![id, c.circle_id, name, now],
            )?;
            id
        }
    };
    tx.execute(
        "UPDATE person SET circle_id=?2, name=?3, sex=?4, trade=?5, address=?6, phone=?7, radio=?8, meeting_point=?9,
           distance_miles=?10, walk_minutes=?11, drive_minutes=?12, may_need=?13, notes=?14, consent=?15, modified_at=?16,
           consent_on = CASE WHEN ?15 THEN COALESCE(consent_on, substr(?16, 1, 10)) ELSE NULL END,
           trust=?17, contact_kind=?18, org_kind=?19
         WHERE id = ?1",
        params![
            id,
            c.circle_id,
            name,
            sex,
            text(&c.trade),
            text(&c.address),
            text(&c.phone),
            text(&c.radio),
            text(&c.meeting_point),
            c.distance_miles,
            c.walk_minutes,
            c.drive_minutes,
            text(&c.may_need),
            text(&c.notes),
            c.consent,
            now,
            text(&c.trust),
            kind,
            org_kind
        ],
    )?;
    if confirm {
        tx.execute("UPDATE person SET trust_confirmed_on = substr(?2, 1, 10) WHERE id = ?1", params![id, now])?;
    }
    db::log_change(&tx, "person", Some(&id), "saved", &format!("Contact: {name}"))?;
    tx.commit()?;
    Ok(id)
}

/// Remove an outside contact, with their relationships.
pub fn remove(conn: &Connection, id: &str) -> Result<(), InvError> {
    require_contact(conn, id)?;
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE person SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    tx.execute("UPDATE person_relation SET deleted = 1, modified_at = ?2 WHERE deleted = 0 AND (person_id = ?1 OR other_id = ?1)", params![id, now])?;
    db::log_change(&tx, "person", Some(id), "removed", "Contact removed")?;
    tx.commit()?;
    Ok(())
}

/// Set what `contact` is to a household member, or to everyone in the
/// household (`member` None, allowed for roles outside the family). `role`
/// None clears it. The reverse is written too, worded by the member's sex.
pub fn set_relation(conn: &Connection, contact: &str, member: Option<&str>, role: Option<&str>) -> Result<(), InvError> {
    require_contact(conn, contact)?;
    if let Some(r) = role {
        if !CONTACT_ROLES.iter().any(|(k, _, _)| *k == r) {
            return Err(bad("Choose a relationship from the list."));
        }
        if member.is_none() && is_family(r) {
            return Err(bad("A family relationship belongs to one person: choose who."));
        }
    }
    let members: Vec<(String, Option<String>)> = match member {
        Some(m) => {
            if circle_of(conn, m)? != HOUSEHOLD {
                return Err(bad("Choose someone in the household."));
            }
            let sex: Option<String> = conn.query_row("SELECT sex FROM person WHERE id = ?1", [m], |r| r.get(0))?;
            vec![(m.to_string(), sex)]
        }
        None => conn
            .prepare("SELECT id, sex FROM person WHERE deleted = 0 AND circle_id = ?1 ORDER BY birth_date IS NULL, birth_date")?
            .query_map([HOUSEHOLD], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?,
    };
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    for (m, sex) in &members {
        clear_pair(&tx, contact, m, &now).map_err(|e| bad(&e.to_string()))?;
        if let Some(r) = role {
            insert_pair(&tx, contact, m, r, inverse(r, sex.as_deref()), None, false, &now).map_err(|e| bad(&e.to_string()))?;
        }
    }
    db::log_change(&tx, "person_relation", Some(contact), if role.is_some() { "set" } else { "cleared" }, "Contact relationship")?;
    tx.commit()?;
    Ok(())
}

// ----------------------------------------------------------- resources

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct ResourceInput {
    pub person_id: String,
    pub name: String,
    pub serves: Vec<String>,
    pub notes: Option<String>,
}

pub fn save_resource(conn: &Connection, id: Option<&str>, r: &ResourceInput) -> Result<String, InvError> {
    circle_of(conn, &r.person_id)?;
    let name = r.name.trim();
    if name.is_empty() {
        return Err(bad("Name the tool or resource (truck, generator, well...)."));
    }
    let lib = crate::library::library();
    if let Some(s) = r.serves.iter().find(|s| !lib.serves.contains_key(s.as_str())) {
        return Err(bad(&format!("Unknown need: {s}.")));
    }
    let serves = (!r.serves.is_empty()).then(|| r.serves.join(","));
    let now = now_iso();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE person_resource SET name=?2, serves=?3, notes=?4, modified_at=?5 WHERE id=?1",
                params![id, name, serves, text(&r.notes), now],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO person_resource (id, person_id, name, serves, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
                params![id, r.person_id, name, serves, text(&r.notes), now],
            )?;
            id
        }
    };
    db::log_change(conn, "person_resource", Some(&id), "saved", &format!("Resource: {name}"))?;
    Ok(id)
}

pub fn delete_resource(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE person_resource SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

// --------------------------------------------------------- availability

/// The one scale (walk-through F24): the same as "Would they show up?".
pub const RATINGS: &[&str] = &["yes", "likely", "unsure", "no"];

/// Set (or with `rating` None, clear) how likely a person is to be free and
/// reachable in a scenario. `scenario` "default" applies wherever no
/// scenario-specific rating is set.
pub fn set_availability(conn: &Connection, person: &str, scenario: &str, rating: Option<&str>, reason: Option<&str>) -> Result<(), InvError> {
    circle_of(conn, person)?;
    if scenario != "default" && !scenarios().iter().any(|s| s.id == scenario) {
        return Err(bad("Choose a scenario from the list."));
    }
    if rating.is_some_and(|r| !RATINGS.contains(&r)) {
        return Err(bad("Choose likely, maybe or unlikely."));
    }
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "UPDATE person_availability SET deleted = 1, modified_at = ?3 WHERE deleted = 0 AND person_id = ?1 AND scenario = ?2",
        params![person, scenario, now],
    )?;
    if let Some(r) = rating {
        let reason = reason.map(str::trim).filter(|x| !x.is_empty());
        tx.execute(
            "INSERT INTO person_availability (id, person_id, scenario, rating, reason, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
            params![new_id(), person, scenario, r, reason, now],
        )?;
    }
    db::log_change(&tx, "person_availability", Some(person), "set", &format!("Availability: {scenario}"))?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityRow {
    pub person_id: String,
    pub name: String,
    pub circle: String,
    pub household: bool,
    /// likely, maybe, unlikely, or "not rated".
    pub rating: String,
    pub reason: Option<String>,
    /// True when the rating came from the person's default, not this scenario.
    pub from_default: bool,
    /// Test Run counts on this person in this scenario.
    pub counted: bool,
}

/// Everyone (household and contacts) with their availability in a scenario.
pub fn availability(conn: &Connection, scenario: &str) -> Result<Vec<AvailabilityRow>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.circle_id,
           (SELECT rating || '|' || COALESCE(reason, '') FROM person_availability a WHERE a.deleted = 0 AND a.person_id = p.id AND a.scenario = ?1),
           (SELECT rating || '|' || COALESCE(reason, '') FROM person_availability a WHERE a.deleted = 0 AND a.person_id = p.id AND a.scenario = 'default')
         FROM person p WHERE p.deleted = 0 ORDER BY p.circle_id != ?2, p.name",
    )?;
    let rows = stmt.query_map(params![scenario, HOUSEHOLD], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))
    })?;
    let mut out = vec![];
    for row in rows {
        let (id, name, circle, own, default) = row?;
        let (picked, from_default) = match (own, default) {
            (Some(o), _) => (Some(o), false),
            (None, Some(d)) => (Some(d), true),
            (None, None) => (None, false),
        };
        let (rating, reason) = match picked {
            Some(p) => {
                let (r, why) = p.split_once('|').unwrap_or((&p, ""));
                (r.to_string(), Some(why.to_string()).filter(|w| !w.is_empty()))
            }
            None => ("not rated".to_string(), None),
        };
        out.push(AvailabilityRow {
            counted: counts_on(&rating),
            household: circle == HOUSEHOLD,
            circle: circle_name(&circle).to_string(),
            person_id: id,
            name,
            rating,
            reason,
            from_default,
        });
    }
    Ok(out)
}

/// Test Run counts only on a person who is sure or likely to be free and reachable.
pub fn counts_on(rating: &str) -> bool {
    matches!(rating, "yes" | "likely")
}

// -------------------------------------------------------------- help log

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct HelpInput {
    pub person_id: String,
    pub direction: String,
    pub on_date: String,
    pub what: String,
    pub hours: Option<f64>,
    pub notes: Option<String>,
}

pub fn log_help(conn: &Connection, h: &HelpInput) -> Result<String, InvError> {
    circle_of(conn, &h.person_id)?;
    if h.direction != "given" && h.direction != "received" {
        return Err(bad("Choose given or received."));
    }
    parse_date(&h.on_date).map_err(|_| bad("Date: use a date like 2026-11-19."))?;
    let what = h.what.trim();
    if what.is_empty() {
        return Err(bad("Say what the help was."));
    }
    if h.hours.is_some_and(|x| x < 0.0) {
        return Err(bad("Hours can't be negative."));
    }
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO help_log (id, person_id, direction, on_date, what, hours, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
        params![id, h.person_id, h.direction, h.on_date, what, h.hours, text(&h.notes), now],
    )?;
    db::log_change(conn, "help_log", Some(&id), "logged", &format!("Help {}: {what}", h.direction))?;
    Ok(id)
}

pub fn delete_help(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE help_log SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

// --------------------------------------------------------------- reading

fn skills_of(conn: &Connection, id: &str) -> Result<Vec<HeldSkill>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT ps.id, s.name, ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND s.deleted = 0 AND ps.person_id = ?1 ORDER BY ps.level DESC, s.name",
    )?;
    let rows = stmt.query_map([id], |r| {
        let level: i64 = r.get(2)?;
        Ok(HeldSkill { id: r.get(0)?, skill: r.get(1)?, level, level_name: crate::planning::level_name(level).to_string() })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn resources_of(conn: &Connection, id: &str) -> Result<Vec<Resource>, InvError> {
    let mut stmt = conn.prepare("SELECT id, name, serves, notes FROM person_resource WHERE deleted = 0 AND person_id = ?1 ORDER BY name")?;
    let rows = stmt.query_map([id], |r| {
        let serves: Option<String> = r.get(2)?;
        Ok(Resource {
            id: r.get(0)?,
            name: r.get(1)?,
            serves: serves.map(|s| s.split(',').map(String::from).collect()).unwrap_or_default(),
            notes: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn relations_of(conn: &Connection, id: &str) -> Result<Vec<ContactRelation>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT r.other_id, o.name, r.role FROM person_relation r JOIN person o ON o.id = r.other_id
         WHERE r.deleted = 0 AND o.deleted = 0 AND r.person_id = ?1 ORDER BY o.birth_date IS NULL, o.birth_date, o.name",
    )?;
    let rows = stmt.query_map([id], |r| {
        let role: String = r.get(2)?;
        Ok(ContactRelation { member_id: r.get(0)?, member: r.get(1)?, label: short_label(&role).to_string(), role })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn availability_of(conn: &Connection, id: &str) -> Result<Vec<Availability>, InvError> {
    let mut stmt = conn.prepare("SELECT scenario, rating, reason FROM person_availability WHERE deleted = 0 AND person_id = ?1")?;
    let rows = stmt.query_map([id], |r| Ok(Availability { scenario: r.get(0)?, rating: r.get(1)?, reason: r.get(2)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn help_of(conn: &Connection, id: &str) -> Result<Vec<Help>, InvError> {
    let mut stmt = conn.prepare(
        "SELECT id, direction, on_date, what, hours, notes, created_at FROM help_log WHERE deleted = 0 AND person_id = ?1 ORDER BY on_date DESC, created_at DESC",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok(Help { id: r.get(0)?, direction: r.get(1)?, on_date: r.get(2)?, what: r.get(3)?, hours: r.get(4)?, notes: r.get(5)?, recorded_at: r.get(6)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

const CONTACT_COLS: &str =
    "id, name, circle_id, sex, trade, address, phone, radio, meeting_point, distance_miles, walk_minutes, drive_minutes, may_need, notes, consent, consent_on, trust, contact_kind, org_kind";

fn read(conn: &Connection, r: &rusqlite::Row) -> Result<Contact, InvError> {
    let id: String = r.get(0)?;
    let circle_id: String = r.get(2)?;
    let distance: Option<f64> = r.get(9)?;
    let walk: Option<i64> = r.get(10)?;
    let drive: Option<i64> = r.get(11)?;
    let est = distance.map(estimate_minutes);
    Ok(Contact {
        name: r.get(1)?,
        circle: circle_name(&circle_id).to_string(),
        household: circle_id == HOUSEHOLD,
        sex: r.get(3)?,
        trade: r.get(4)?,
        address: r.get(5)?,
        phone: r.get(6)?,
        radio: r.get(7)?,
        meeting_point: r.get(8)?,
        distance_miles: distance,
        walk_minutes: walk,
        drive_minutes: drive,
        walk_estimate: if walk.is_none() { est.map(|e| e.0) } else { None },
        drive_estimate: if drive.is_none() { est.map(|e| e.1) } else { None },
        may_need: r.get(12)?,
        notes: r.get(13)?,
        consent: r.get::<_, i64>(14)? == 1,
        consent_on: r.get(15)?,
        trust_label: trust_label(r.get::<_, Option<String>>(16)?.as_deref().unwrap_or("")).to_string(),
        trust: r.get(16)?,
        contact_kind: r.get(17)?,
        org_label: r.get::<_, Option<String>>(18)?.map(|k| org_label(&k).to_string()),
        org_kind: r.get(18)?,
        groups: network::groups_of(conn, &id)?,
        knows: network::knows_of(conn, &id)?,
        stays: stay::of(conn, &id)?,
        relations: relations_of(conn, &id)?,
        skills: skills_of(conn, &id)?,
        resources: resources_of(conn, &id)?,
        availability: availability_of(conn, &id)?,
        help: help_of(conn, &id)?,
        circle_id,
        id,
    })
}

/// Every outside contact, closest circle first.
pub fn list(conn: &Connection) -> Result<Vec<Contact>, InvError> {
    let order: String = CIRCLES.iter().enumerate().map(|(i, (id, _))| format!("WHEN '{id}' THEN {i}")).collect::<Vec<_>>().join(" ");
    let mut stmt =
        conn.prepare(&format!("SELECT {CONTACT_COLS} FROM person WHERE deleted = 0 AND circle_id != ?1 ORDER BY CASE circle_id {order} ELSE 99 END, name"))?;
    let mut rows = stmt.query([HOUSEHOLD])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        out.push(read(conn, r)?);
    }
    Ok(out)
}

/// One person, household or contact, with everything kept about them here.
pub fn get(conn: &Connection, id: &str) -> Result<Contact, InvError> {
    let mut stmt = conn.prepare(&format!("SELECT {CONTACT_COLS} FROM person WHERE deleted = 0 AND id = ?1"))?;
    let mut rows = stmt.query([id])?;
    match rows.next()? {
        Some(r) => read(conn, r),
        None => Err(bad("That person is no longer listed.")),
    }
}

// ----------------------------------------------------------------- search

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub person_id: String,
    pub name: String,
    pub circle: String,
    pub household: bool,
    /// Why they matched: "Skill: First aid (Can teach)", "Has: Generator", "Trade: Nurse".
    pub why: Vec<String>,
    /// The best skill level among matched skills (0 when none matched).
    pub level: i64,
}

/// Search everyone, household and contacts, by name, trade, skill, tool or
/// resource, or a need ("water", "medicine"): a skill or resource that serves
/// it matches. Best skill level first.
pub fn search(conn: &Connection, query: &str) -> Result<Vec<Match>, InvError> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let lib = crate::library::library();
    // A need named in words: its key ("water") or its label ("Shelter and clothing").
    let need: Option<String> = lib.serves.iter().find(|(k, l)| **k == q || l.to_lowercase() == q).map(|(k, _)| k.clone());
    let serves_of_skill = |name: &str, own_need: Option<&str>| -> Vec<String> {
        let mut s: Vec<String> = lib.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name)).map(|e| e.serves.clone()).unwrap_or_default();
        if let Some(n) = own_need {
            if !s.iter().any(|x| x == n) {
                s.push(n.to_string());
            }
        }
        s
    };
    let like = format!("%{q}%");
    let mut out: Vec<Match> = vec![];
    let mut add = |id: String, name: String, circle: String, why: String, level: i64| {
        let household = circle == HOUSEHOLD;
        match out.iter_mut().find(|m| m.person_id == id) {
            Some(m) => {
                if !m.why.contains(&why) {
                    m.why.push(why);
                }
                m.level = m.level.max(level);
            }
            None => out.push(Match { person_id: id, name, circle: circle_name(&circle).to_string(), household, why: vec![why], level }),
        }
    };
    // Names and trades.
    for row in conn
        .prepare("SELECT id, name, circle_id, trade FROM person WHERE deleted = 0 AND (lower(name) LIKE ?1 OR lower(COALESCE(trade, '')) LIKE ?1)")?
        .query_map([&like], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?)))?
    {
        let (id, name, circle, trade) = row?;
        let why = match trade.filter(|t| t.to_lowercase().contains(&q)) {
            Some(t) => format!("Trade: {t}"),
            None => "Name".to_string(),
        };
        add(id, name, circle, why, 0);
    }
    // Skills, by name or by the need they serve.
    for row in conn
        .prepare(
            "SELECT p.id, p.name, p.circle_id, s.name, s.need, ps.level FROM person_skill ps JOIN skill s ON s.id = ps.skill_id JOIN person p ON p.id = ps.person_id
             WHERE ps.deleted = 0 AND s.deleted = 0 AND p.deleted = 0",
        )?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, i64>(5)?))
        })?
    {
        let (id, name, circle, skill, own_need, level) = row?;
        let by_name = skill.to_lowercase().contains(&q);
        let by_need = need.as_ref().is_some_and(|n| serves_of_skill(&skill, own_need.as_deref()).contains(n));
        if by_name || by_need {
            add(id, name, circle, format!("Skill: {skill} ({})", crate::planning::level_name(level)), level);
        }
    }
    // Tools and resources, by name or need.
    for row in conn
        .prepare(
            "SELECT p.id, p.name, p.circle_id, r.name, COALESCE(r.serves, '') FROM person_resource r JOIN person p ON p.id = r.person_id
             WHERE r.deleted = 0 AND p.deleted = 0",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))?
    {
        let (id, name, circle, res, serves) = row?;
        let by_name = res.to_lowercase().contains(&q);
        let by_need = need.as_ref().is_some_and(|n| serves.split(',').any(|s| s == n));
        if by_name || by_need {
            add(id, name, circle, format!("Has: {res}"), 0);
        }
    }
    out.sort_by(|a, b| b.level.cmp(&a.level).then(b.household.cmp(&a.household)).then(a.name.cmp(&b.name)));
    Ok(out)
}
