//! The "Welcome and Orientation" report (2026-11-23): each household member's
//! roles in each setting, who covers each vital role (the household first, then
//! the network), idleness from age 6, and specialties to share ("more hands,
//! lighten the load"). Rest and recollection are not idleness: the flag means
//! only that no role has been taken up for a setting.

use super::{book, careers, role, share_want, what_they_bring, Bring, ONET_ATTRIBUTION};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use crate::reports::build::base;
use crate::reports::{rec, Report, Section, Table};
use rusqlite::Connection;

/// Roles every household needs someone to hold.
pub const VITAL: &[&str] = &["steward", "quartermaster", "medic", "water", "power", "cook", "caregiver", "communicator", "watch"];

fn rung_names(ns: &[u8]) -> String {
    let names: Vec<String> = ns.iter().filter_map(|n| book().rungs.iter().find(|r| r.n == *n).map(|r| r.name.clone())).collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        _ => format!("{} and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    }
}

/// Vital roles nobody in the household has taken up, by name (the opening
/// window's "!" list uses this; the report below gives who could take them).
pub fn vital_gaps(conn: &Connection, today: &str) -> Result<Vec<String>, InvError> {
    let ids: Vec<String> = conn
        .prepare("SELECT id FROM person WHERE deleted = 0 AND circle_id = ?1")?
        .query_map([HOUSEHOLD], |x| x.get(0))?
        .collect::<Result<_, _>>()?;
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let members: Vec<Bring> = ids.iter().map(|id| what_they_bring(conn, id, today)).collect::<Result<_, _>>()?;
    Ok(book()
        .roles
        .iter()
        .filter(|rl| VITAL.contains(&rl.key.as_str()))
        .filter(|rl| !members.iter().any(|m| m.roles.iter().any(|x| x.key == rl.key && x.taken)))
        .map(|rl| rl.name.clone())
        .collect())
}

pub fn report(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("orientation", today, "Each person's place: the roles they hold in each setting, from an inconvenience to starting over, who covers what the household needs, and specialties to share.")?;
    let ids = |circle_is_household: bool| -> Result<Vec<String>, InvError> {
        let sql = if circle_is_household {
            "SELECT id FROM person WHERE deleted = 0 AND circle_id = ?1 ORDER BY birth_date IS NULL, birth_date"
        } else {
            "SELECT DISTINCT p.id FROM person p JOIN person_career c ON c.person_id = p.id AND c.deleted = 0 WHERE p.deleted = 0 AND p.circle_id != ?1 ORDER BY p.name"
        };
        Ok(conn.prepare(sql)?.query_map([HOUSEHOLD], |x| x.get::<_, String>(0))?.collect::<Result<_, _>>()?)
    };
    let members: Vec<Bring> = ids(true)?.iter().map(|id| what_they_bring(conn, id, today)).collect::<Result<_, _>>()?;
    let contacts: Vec<Bring> = ids(false)?.iter().map(|id| what_they_bring(conn, id, today)).collect::<Result<_, _>>()?;
    if members.is_empty() {
        r.need("Add the household's members first: roles belong to people.", rec("Add each person who lives here.", "household", None));
        return Ok(r);
    }

    // Idleness: from age 6, a setting with no role taken up.
    for m in members.iter().filter(|m| m.stage == "helper" || m.stage == "full") {
        let held: Vec<&super::RoleFit> = m.roles.iter().filter(|x| x.taken).collect();
        let bare: Vec<u8> = book().rungs.iter().map(|g| g.n).filter(|n| !held.iter().any(|x| x.rungs.contains(n))).collect();
        if bare.is_empty() {
            continue;
        }
        let e = if held.is_empty() {
            format!("{} has no role taken up yet. Idleness weighs on a person in a crisis; a role gives them their place.", m.name)
        } else {
            format!("{} has no role for {}.", m.name, rung_names(&bare))
        };
        let offer: Vec<String> = m.roles.iter().filter(|x| !x.taken && x.rungs.iter().any(|n| bare.contains(n))).take(3).map(|x| x.name.to_lowercase()).collect();
        r.need(
            e,
            rec(
                if offer.is_empty() { format!("Talk with {} about a role they would take up.", m.name) } else { format!("Talk with {} about a role: {} would suit.", m.name, offer.join(", ")) },
                "household",
                None,
            ),
        );
    }

    // Vital roles: someone in the household holds each, or the network can.
    let mut cov = Table::new(&["Role", "Settings", "Taken up by", "Could take it up (household)", "In the network"], &[false, false, false, false, false]);
    for rl in &book().roles {
        let takers: Vec<&str> = members.iter().filter(|m| m.roles.iter().any(|x| x.key == rl.key && x.taken)).map(|m| m.name.as_str()).collect();
        let could: Vec<&Bring> = members.iter().filter(|m| m.roles.iter().any(|x| x.key == rl.key && !x.taken && x.score >= 0.3)).collect();
        let net: Vec<&Bring> = contacts.iter().filter(|c| c.roles.iter().any(|x| x.key == rl.key && x.score >= 0.35)).collect();
        let vital = VITAL.contains(&rl.key.as_str());
        cov.row(vec![
            format!("{}{}", rl.name, if vital { " (vital)" } else { "" }),
            rung_names(&rl.rungs),
            if takers.is_empty() { "—".into() } else { takers.join(", ") },
            could.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "),
            net.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "),
        ]);
        if vital && takers.is_empty() {
            let e = format!("No one in the household has taken up the role of {}.", rl.name.to_lowercase());
            let x = if let Some(m) = could.first() {
                rec(format!("Offer the role of {} to {}: it fits what they bring.", rl.name.to_lowercase(), m.name), "household", None)
            } else if let Some(c) = net.first() {
                rec(format!("Ask {} for help with {}, and learn it from them.", c.name, rl.name.to_lowercase()), "relationships", Some(format!("{}: {}", rl.name, rl.goals.first().cloned().unwrap_or_default()))).tier(2)
            } else {
                rec(format!("Someone in the household learns the role of {}: {}.", rl.name.to_lowercase(), rl.goals.first().cloned().unwrap_or_default().to_lowercase()), "household", Some(format!("{}: {}", rl.name, rl.goals.first().cloned().unwrap_or_default()))).tier(2)
            };
            r.need(e, x);
        }
    }

    // Share your specialty: redundancy, not replacement.
    let want = share_want(conn)?;
    let mut sp = Table::new(&["Person", "Specialty", "Others who know it", "Wanted"], &[false, false, false, true]);
    for m in &members {
        for s in &m.specialties {
            sp.row(vec![m.name.clone(), s.skill.clone(), if s.others.is_empty() { "—".into() } else { s.others.join(", ") }, s.want.to_string()]);
            if s.others.len() < s.want {
                let mut x = rec(
                    format!("{} shares {} with {} more: more hands lighten the load.", m.name, s.skill.to_lowercase(), s.want - s.others.len()),
                    "household",
                    Some(format!("Share {}: give {} others a working knowledge", s.skill.to_lowercase(), s.want)),
                )
                .kind("skill")
                .tier(3);
                x.measure = Some(s.measure.clone());
                x.target_amount = Some(s.want as f64);
                x.target_unit = Some("people".into());
                r.need(format!("{}'s {} is known by {} of the {} others wanted.", m.name, s.skill.to_lowercase(), s.others.len(), s.want), x);
            }
        }
    }

    // Each person.
    let mut each = Table::new(&["Person", "Age", "Careers", "Interests", "Roles taken up", "Suggested"], &[false, true, false, false, false, false]);
    for m in &members {
        let cs: Vec<String> = careers(conn, &m.person_id)?.iter().map(|c| format!("{}{}", c.title, if c.kind == "past" { " (past)" } else { "" })).collect();
        each.row(vec![
            m.name.clone(),
            m.age.map(|a| a.to_string()).unwrap_or_else(|| "—".into()),
            if cs.is_empty() { "—".into() } else { cs.join("; ") },
            if m.interests.is_empty() { "—".into() } else { m.interests.clone() },
            m.roles.iter().filter(|x| x.taken).map(|x| x.name.clone()).collect::<Vec<_>>().join(", "),
            match m.stage.as_str() {
                "none" => "Too young for a role: loved and kept safe.".into(),
                "chores" => "Chores, as encouragement (see below).".into(),
                _ => m.roles.iter().filter(|x| !x.taken && x.score >= 0.3).take(3).map(|x| x.name.clone()).collect::<Vec<_>>().join(", "),
            },
        ]);
    }
    r.sections.push(Section { title: "Each person".into(), note: Some("Roles come from careers (O*NET), skills held and interests; a person takes one up on their profile.".into()), lines: vec![], table: Some(each) });
    r.sections.push(Section {
        title: "Roles and who covers them".into(),
        note: Some(format!("Vital roles are listed under Needs action when no one in the household holds them. The settings run {}.", rung_names(&book().rungs.iter().map(|g| g.n).collect::<Vec<_>>()))),
        lines: vec![],
        table: Some(cov),
    });
    let little: Vec<&Bring> = members.iter().filter(|m| m.stage == "chores").collect();
    if !little.is_empty() {
        r.sections.push(Section {
            title: "Ages 4 and 5: chores to encourage".into(),
            note: Some(format!("{}: groundwork for their growth, never a flag.", little.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "))),
            lines: book().chores.clone(),
            table: None,
        });
    }
    if !sp.rows.is_empty() {
        r.sections.push(Section {
            title: "Specialties to share".into(),
            note: Some(format!("Skills held at Proficient or above. Each should be known at Practiced by {want} other{} in the household, extended family or close friends: redundancy, not replacement.", if want == 1 { "" } else { "s" })),
            lines: vec![],
            table: Some(sp),
        });
    }
    let _ = role;
    r.sources.push(ONET_ATTRIBUTION.into());
    for s in &book().sources[1..] {
        r.sources.push(s.clone());
    }
    Ok(r)
}
