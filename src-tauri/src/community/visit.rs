//! Prepare for a visit (Phase 9 stage 3, step 1; docs/phase9-intake.md, "The Table").
//!
//! ```text
//!  background ── everything this household COULD tell the other, worked out when asked
//!                (every category, whether it is turned on or not; no polling)
//!  foreground ── the heads sit down together: block what that household should not see,
//!                list what to bring, ask, talk over and promise, and agree it once
//!  ──────────►  Go to the Table (step 2) starts from what was prepared and agreed
//! ```
//!
//! Blocking a category here is the same switch as "What we share" on the household's card
//! (community_share), so there is one truth for what goes out. Items, quantities and
//! storage places are never shared, whatever is ticked.

use super::{bad, decide, peers, requests, share, CResult};
use crate::db::{self, new_id, now_iso};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const KINDS: &[(&str, &str)] = &[
    ("bring", "To bring, lend or do for them"),
    ("ask", "To ask them for"),
    ("talk", "To talk over"),
    ("promise", "To promise"),
];

/// One category as it would go out today.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryPreview {
    pub id: String,
    pub label: String,
    /// Turned on for this household now.
    pub shared: bool,
    /// False when the rules forbid it at this level (the town, outside the Fellowship).
    pub allowed: bool,
    /// What it would say, in plain lines.
    pub lines: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct VisitItem {
    #[serde(default)]
    pub id: Option<String>,
    pub kind: String,
    pub what: String,
    #[serde(default)]
    pub lifeline: Option<String>,
    /// One of our own things from the inventory, when the item is a thing.
    #[serde(default)]
    pub product_id: Option<String>,
    #[serde(default)]
    pub quantity: Option<f64>,
    /// What it is at the Table: good, skill, service, loan or info (author, 2026-11-30).
    #[serde(default)]
    pub table_kind: Option<String>,
    /// Read from the inventory each time (never stored here): how many we have now, and in what unit.
    #[serde(default)]
    pub on_hand: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
}

impl VisitItem {
    /// What the list stores, without what is read from the inventory.
    fn stored(&self) -> VisitItem {
        VisitItem { on_hand: None, unit: None, ..self.clone() }
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoanDue {
    pub what: String,
    /// "given" (ours, with them) or "received" (theirs, with us).
    pub direction: String,
    pub return_due: Option<String>,
    pub overdue: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    /// "ours" (we posted it to them) or "theirs" (it reached us from them).
    pub side: String,
    pub kind: String,
    pub what: String,
    pub urgent: bool,
    pub answered: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub peer_id: String,
    pub peer: String,
    pub level: String,
    pub categories: Vec<CategoryPreview>,
    /// Outside contacts ticked for this household.
    pub contacts: Vec<String>,
    /// Never prepared and nothing turned on yet: the screen starts with everything ticked.
    pub fresh: bool,
    pub items: Vec<VisitItem>,
    pub notes: String,
    pub loans: Vec<LoanDue>,
    pub requests: Vec<OpenRequest>,
    /// How old their latest news is, in days; None if none has arrived.
    pub their_news_days: Option<i64>,
    pub agreed_by: Option<String>,
    pub agreed_at: Option<String>,
    /// Something was changed after the heads agreed.
    pub changed_since: bool,
}

fn join(v: &[String]) -> String {
    v.join(", ")
}

/// Every category as it would read if sent today.
fn previews(conn: &Connection, peer: &str, level: &str, on: &[String], today: &str) -> CResult<Vec<CategoryPreview>> {
    let coop = level == "cooperation";
    let mut out = vec![];
    for (id, label) in share::CATEGORIES {
        let lines: Vec<String> = match *id {
            "coverage" => {
                let mut l: Vec<String> = share::coverage(conn, today)?
                    .into_iter()
                    .map(|c| match c.days {
                        Some(d) => format!("{}: {d} days", c.lifeline),
                        None => format!("{}: not measured", c.lifeline),
                    })
                    .collect();
                let n: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM person WHERE deleted = 0 AND circle_id = ?1 AND missing_since IS NULL",
                    [crate::household::relations::HOUSEHOLD],
                    |r| r.get(0),
                )?;
                l.push(format!("For {n} {}", if n == 1 { "person" } else { "people" }));
                l
            }
            "offers" => {
                let o = share::offers(conn, today)?;
                if o.is_empty() { vec!["Nothing extra at the moment".into()] } else { vec![join(&o)] }
            }
            "needs" => {
                let n = share::needs(conn, today)?;
                if n.is_empty() { vec!["Nothing short at the moment".into()] } else { vec![join(&n)] }
            }
            "skills" => {
                let s = share::skills(conn, coop)?;
                if s.is_empty() {
                    vec!["No skills recorded yet".into()]
                } else {
                    s.into_iter()
                        .map(|k| if coop { format!("{}: {}", k.skill, join(&k.people)) } else { format!("{}: {} {}", k.skill, k.count, if k.count == 1 { "person" } else { "people" }) })
                        .collect()
                }
            }
            "employability" => {
                let w = share::employability(conn, today)?;
                if w.is_empty() {
                    vec!["No work or roles recorded yet".into()]
                } else {
                    w.into_iter()
                        .map(|w| {
                            let mut parts = vec![];
                            if !w.careers.is_empty() { parts.push(join(&w.careers)); }
                            if !w.roles.is_empty() { parts.push(format!("roles: {}", join(&w.roles))); }
                            if !w.teaches.is_empty() { parts.push(format!("teaches {}", join(&w.teaches))); }
                            format!("{}: {}", w.person, parts.join("; "))
                        })
                        .collect()
                }
            }
            "town" => {
                if !coop {
                    vec!["Shared only within the Fellowship".into()]
                } else {
                    vec![share::town(conn)?.unwrap_or_else(|| "No home set yet".into())]
                }
            }
            "contacts" => {
                let c = share::contacts(conn, peer)?;
                if c.is_empty() { vec!["None ticked yet".into()] } else { c.into_iter().map(|c| c.name).collect() }
            }
            "ledger" => {
                let n = super::ledger::list(conn, Some(peer), today)?.len();
                vec![if n == 0 { "No help recorded between us yet".into() } else { format!("{n} {} between us", if n == 1 { "entry" } else { "entries" }) }]
            }
            _ => vec![],
        };
        out.push(CategoryPreview {
            id: (*id).into(),
            label: (*label).into(),
            shared: on.iter().any(|x| x == id),
            allowed: *id != "town" || coop,
            lines,
        });
    }
    Ok(out)
}

fn live(conn: &Connection, peer: &str) -> CResult<(String, String)> {
    conn.query_row("SELECT name, level FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [peer], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| bad("That household is not paired, or was revoked."))
}

fn items(conn: &Connection, peer: &str) -> CResult<Vec<VisitItem>> {
    let mut st = conn.prepare(
        "SELECT i.id, i.kind, i.what, i.lifeline, p.id, i.quantity,
                CASE WHEN p.id IS NULL THEN NULL ELSE (SELECT COALESCE(SUM(on_hand), 0) FROM lot_on_hand l WHERE l.product_id = p.id) END, p.unit,
                i.table_kind
         FROM community_visit_item i LEFT JOIN product p ON p.id = i.product_id AND p.deleted = 0
         WHERE i.peer_id = ?1 ORDER BY i.position, i.created_at",
    )?;
    let v = st
        .query_map([peer], |r| {
            Ok(VisitItem { id: Some(r.get(0)?), kind: r.get(1)?, what: r.get(2)?, lifeline: r.get(3)?, product_id: r.get(4)?, quantity: r.get(5)?, on_hand: r.get(6)?, unit: r.get(7)?, table_kind: r.get(8)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Everything for the Prepare screen: the background package and the foreground list.
pub fn view(conn: &Connection, peer: &str, today: &str) -> CResult<Visit> {
    let (name, level) = live(conn, peer)?;
    let on = peers::shares(conn, peer)?;
    let row: Option<(Option<String>, Option<String>, Option<String>, bool)> = conn
        .query_row("SELECT notes, agreed_by, agreed_at, changed FROM community_visit WHERE peer_id = ?1", [peer], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    let list = items(conn, peer)?;
    let (notes, agreed_by, agreed_at, changed) = row.clone().unwrap_or((None, None, None, false));
    let changed_since = agreed_at.is_some() && changed;

    let loans = super::ledger::list(conn, Some(peer), today)?
        .into_iter()
        .filter(|r| r.kind == "loan" && r.returned_on.is_none())
        .map(|r| LoanDue { what: r.what, direction: r.direction, return_due: r.return_due, overdue: r.overdue })
        .collect();

    let board = requests::board(conn, today)?;
    let mut reqs: Vec<OpenRequest> = board
        .mine
        .iter()
        .filter(|m| m.open && m.to.iter().any(|t| *t == name))
        .map(|m| OpenRequest { side: "ours".into(), kind: m.notice.kind.clone(), what: m.notice.what.clone(), urgent: m.notice.urgent, answered: m.matches.iter().any(|x| x.peer_id.as_deref() == Some(peer) && x.strength == 4) })
        .collect();
    reqs.extend(board.incoming.iter().filter(|i| i.open && i.from_peer == peer).map(|i| OpenRequest {
        side: "theirs".into(),
        kind: i.notice.kind.clone(),
        what: i.notice.what.clone(),
        urgent: i.notice.urgent,
        answered: i.my_answer.as_ref().is_some_and(|a| !a.withdrawn),
    }));

    let received = peers::get(conn, peer, today)?.received.map(|r| r.days_old);
    let contacts = {
        let mut st = conn.prepare("SELECT person_id FROM community_share_contact WHERE peer_id = ?1")?;
        let v = st.query_map([peer], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
        v
    };
    Ok(Visit {
        peer_id: peer.into(),
        peer: name,
        categories: previews(conn, peer, &level, &on, today)?,
        level,
        contacts,
        fresh: on.is_empty() && agreed_at.is_none(),
        items: list,
        notes: notes.unwrap_or_default(),
        loans,
        requests: reqs,
        their_news_days: received,
        agreed_by,
        agreed_at,
        changed_since,
    })
}

/// Save the list and notes. Anyone may jot things down; it counts as changed until agreed again.
fn write_list(conn: &Connection, peer: &str, list: &[VisitItem], notes: &str, now: &str) -> CResult<()> {
    for i in list {
        if !KINDS.iter().any(|(k, _)| *k == i.kind) {
            return Err(bad(&format!("Unknown kind of item: {}", i.kind)));
        }
        if i.what.trim().is_empty() {
            return Err(bad("Each item needs a few words saying what it is."));
        }
        if i.quantity.is_some_and(|q| !(q > 0.0)) {
            return Err(bad(&format!("How many {}? Give a number above zero, or leave it empty.", i.what.trim())));
        }
        if let Some(p) = &i.product_id {
            let ok: i64 = conn.query_row("SELECT COUNT(*) FROM product WHERE id = ?1 AND deleted = 0", [p], |r| r.get(0))?;
            if ok == 0 {
                return Err(bad(&format!("{} is no longer in the inventory.", i.what.trim())));
            }
        }
    }
    let old: Vec<VisitItem> = items(conn, peer)?.iter().map(VisitItem::stored).collect();
    let old_notes: Option<String> = conn.query_row("SELECT notes FROM community_visit WHERE peer_id = ?1", [peer], |r| r.get(0)).optional()?.flatten();
    let notes = notes.trim();
    let new: Vec<VisitItem> = list
        .iter()
        .map(|i| VisitItem {
            id: Some(i.id.clone().filter(|id| old.iter().any(|o| o.id.as_deref() == Some(id))).unwrap_or_else(new_id)),
            kind: i.kind.clone(),
            what: i.what.trim().to_string(),
            lifeline: i.lifeline.clone().filter(|s| !s.is_empty()),
            product_id: i.product_id.clone().filter(|s| !s.is_empty()),
            quantity: i.quantity,
            // An inventory item is goods (or a loan); otherwise the kind chosen, if it is one.
            table_kind: if i.product_id.is_none() && super::exchange::is_lesson(&i.what) {
                Some("skill".into())
            } else {
                i.table_kind.clone().filter(|k| ["good", "skill", "service", "loan", "info"].contains(&k.as_str()))
            },
            on_hand: None,
            unit: None,
        })
        .collect();
    let differs = new != old || old_notes.as_deref().unwrap_or("") != notes;

    let tx = db::Atomic::begin(conn)?;
    tx.execute("DELETE FROM community_visit_item WHERE peer_id = ?1", [peer])?;
    for (pos, i) in new.iter().enumerate() {
        tx.execute(
            "INSERT INTO community_visit_item (id, peer_id, kind, what, lifeline, product_id, quantity, position, created_at, modified_at, table_kind)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9,?10)",
            params![i.id, peer, i.kind, i.what, i.lifeline, i.product_id, i.quantity, pos as i64, now, i.table_kind],
        )?;
    }
    tx.execute(
        "INSERT INTO community_visit (peer_id, notes, changed, modified_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(peer_id) DO UPDATE SET notes = excluded.notes, changed = community_visit.changed OR excluded.changed,
           modified_at = excluded.modified_at",
        params![peer, (!notes.is_empty()).then_some(notes), differs, now],
    )?;
    tx.commit()?;
    Ok(())
}

/// A draft: the list and notes only. Sharing choices wait for the heads to agree.
pub fn save_draft(conn: &Connection, peer: &str, list: &[VisitItem], notes: &str, today: &str) -> CResult<Visit> {
    live(conn, peer)?;
    write_list(conn, peer, list, notes, &now_iso())?;
    view(conn, peer, today)
}

/// The heads agree the prepared visit: what is shared (blocked categories off) and the list.
pub fn agree(conn: &Connection, peer: &str, categories: &[String], contacts: &[String], list: &[VisitItem], notes: &str, agreed: &[String], today: &str) -> CResult<Visit> {
    let (name, _) = live(conn, peer)?;
    let by = decide::check(conn, today, agreed)?;
    peers::set_shares(conn, peer, categories, contacts, agreed, today)?;
    let now = now_iso();
    write_list(conn, peer, list, notes, &now)?;
    conn.execute("UPDATE community_visit SET agreed_by = ?2, agreed_at = ?3, changed = 0 WHERE peer_id = ?1", params![peer, by, now])?;
    db::log_change(conn, "community", Some(peer), "updated", &format!("Visit to {name} prepared; agreed by {by}"))?;
    view(conn, peer, today)
}
