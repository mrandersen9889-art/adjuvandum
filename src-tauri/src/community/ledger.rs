//! The aid ledger (spec: "Aid ledger"; intake D14).
//!
//! Help given and received between households: gifts, loans (with a return date),
//! help, and practice done together. Both sides see each entry; only the household
//! that wrote an entry can change it. There are no running balances, so it stays
//! neighborly rather than transactional.

use super::{bad, share::AidShare, CResult};
use crate::db::{self, new_id, now_iso};
use crate::inventory::parse_date;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const KINDS: &[(&str, &str)] = &[("gift", "Gift"), ("loan", "Loan (to be returned)"), ("help", "Help or work"), ("practice", "Practiced together")];

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AidInput {
    pub peer_id: String,
    /// From this household's side.
    pub direction: String,
    pub kind: String,
    pub what: String,
    pub for_whom: Option<String>,
    pub on_date: String,
    pub return_due: Option<String>,
    /// An item from this household's inventory (what is lent or given).
    pub product_id: Option<String>,
    /// How many, when it is from the inventory (1 if not said).
    pub quantity: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AidRow {
    pub id: String,
    pub peer_id: String,
    pub peer: String,
    /// From this household's side, whoever wrote it.
    pub direction: String,
    pub kind: String,
    pub what: String,
    pub for_whom: Option<String>,
    pub on_date: String,
    pub return_due: Option<String>,
    pub returned_on: Option<String>,
    /// Written by this household (only the writer may change it).
    pub ours: bool,
    pub from_gift: bool,
    pub overdue: bool,
    /// The receiving household said it arrived (set by them; seen by both after a swap).
    pub arrived_on: Option<String>,
    /// Our inventory item, when the entry is ours and names one.
    pub product_id: Option<String>,
    pub quantity: Option<f64>,
}

/// One item of ours out on loan, for its Inventory page.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoanOut {
    pub entry_id: String,
    pub peer: String,
    pub on_date: String,
    pub return_due: Option<String>,
    pub arrived_on: Option<String>,
    pub overdue: bool,
}

/// "It arrived": sent back to the household that wrote the entry.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ack {
    pub id: String,
    pub arrived_on: String,
}

fn opposite(d: &str) -> &'static str {
    if d == "given" {
        "received"
    } else {
        "given"
    }
}

fn check(a: &AidInput) -> CResult<()> {
    if a.direction != "given" && a.direction != "received" {
        return Err(bad("Choose whether this household gave or received it."));
    }
    if !KINDS.iter().any(|(k, _)| *k == a.kind) {
        return Err(bad("Choose what kind of help it was."));
    }
    if a.what.trim().is_empty() && a.product_id.is_none() {
        return Err(bad("Say what was given or done, or choose it from the inventory."));
    }
    parse_date(&a.on_date)?;
    if let Some(d) = &a.return_due {
        parse_date(d)?;
        if a.kind != "loan" {
            return Err(bad("Only a loan has a return date."));
        }
    }
    Ok(())
}

fn my_id(conn: &Connection) -> CResult<String> {
    Ok(super::identity::require_me(conn)?.household_id)
}

pub fn add(conn: &Connection, a: &AidInput) -> CResult<String> {
    add_with_id(conn, a, &new_id())
}

/// `add`, with the id chosen by the caller: a line agreed at the Table uses its own id, so both
/// households' ledgers hold the very same entry.
pub fn add_with_id(conn: &Connection, a: &AidInput, id: &str) -> CResult<String> {
    check(a)?;
    let me = my_id(conn)?;
    let peer: String = conn
        .query_row("SELECT name FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [&a.peer_id], |r| r.get(0))
        .map_err(|_| bad("That household is not paired."))?;
    // An inventory item gives the entry its name (only the item's name goes out, never where it is kept).
    let what = match (&a.product_id, a.what.trim()) {
        (Some(pid), "") => conn
            .query_row("SELECT COALESCE(brand || ' ', '') || name FROM product WHERE id = ?1 AND deleted = 0", [pid], |r| r.get::<_, String>(0))
            .map_err(|_| bad("That item is no longer in the inventory."))?,
        (_, w) => w.to_string(),
    };
    let id = id.to_string();
    let now = now_iso();
    // Out of our hands, out of the count (the author, 2026-11-25): a gift from the inventory
    // leaves stock for good; a loan leaves it until it is marked returned.
    let from_stock = a.product_id.is_some() && a.direction == "given" && (a.kind == "gift" || a.kind == "loan");
    let qty = if from_stock { Some(a.quantity.unwrap_or(1.0)) } else { None };
    if qty.is_some_and(|q| !(q > 0.0)) {
        return Err(bad("How many must be more than zero."));
    }
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO aid_entry (id, peer_id, direction, kind, what, for_whom, on_date, return_due, author, product_id, quantity, created_at, modified_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12)",
        params![id, a.peer_id, a.direction, a.kind, what, a.for_whom.as_deref().map(str::trim).filter(|s| !s.is_empty()), a.on_date, a.return_due, me, a.product_id, qty, now],
    )?;
    if let (true, Some(pid), Some(q)) = (from_stock, &a.product_id, qty) {
        let reason = if a.kind == "loan" { "lent" } else { "donated" };
        crate::inventory::reduce_for_aid(&tx, pid, q, reason, &a.on_date, Some(&format!("To {peer} (aid ledger)")), &id)?;
    }
    tx.commit()?;
    db::log_change(conn, "aid", Some(&id), "created", &format!("Aid ledger: {} {} ({})", a.direction, what, peer))?;
    Ok(id)
}

fn ours(conn: &Connection, id: &str) -> CResult<()> {
    let me = my_id(conn)?;
    let author: Option<String> = conn.query_row("SELECT author FROM aid_entry WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0)).optional()?;
    match author {
        None => Err(bad("That ledger entry no longer exists.")),
        Some(a) if a != me => Err(bad("Only the household that wrote an entry can change it. Ask them to correct it.")),
        Some(_) => Ok(()),
    }
}

/// A loan came back.
pub fn returned(conn: &Connection, id: &str, on: &str) -> CResult<()> {
    ours(conn, id)?;
    parse_date(on)?;
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE aid_entry SET returned_on = ?1, modified_at = ?2 WHERE id = ?3 AND kind = 'loan'", params![on, now_iso(), id])?;
    // Back home: the lent stock returns to the very lots it left.
    tx.execute("UPDATE stock_reduction SET deleted = 1, modified_at = ?1 WHERE aid_id = ?2 AND reason = 'lent'", params![now_iso(), id])?;
    tx.commit()?;
    Ok(())
}

pub fn remove(conn: &Connection, id: &str) -> CResult<()> {
    ours(conn, id)?;
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE aid_entry SET deleted = 1, modified_at = ?1 WHERE id = ?2", params![now_iso(), id])?;
    // Entered by mistake: whatever it took from stock goes back.
    tx.execute("UPDATE stock_reduction SET deleted = 1, modified_at = ?1 WHERE aid_id = ?2", params![now_iso(), id])?;
    db::log_change(&tx, "aid", Some(id), "deleted", "Aid ledger entry removed (any stock it took is back)")?;
    tx.commit()?;
    Ok(())
}

pub fn list(conn: &Connection, peer: Option<&str>, today: &str) -> CResult<Vec<AidRow>> {
    let me = super::identity::me(conn)?.map(|m| m.household_id).unwrap_or_default();
    let mut st = conn.prepare(
        "SELECT a.id, a.peer_id, p.name, a.direction, a.kind, a.what, a.for_whom, a.on_date, a.return_due, a.returned_on, a.author, a.gift_id,
                a.arrived_on, a.product_id, a.quantity
         FROM aid_entry a JOIN community_peer p ON p.id = a.peer_id
         WHERE a.deleted = 0 AND (?1 IS NULL OR a.peer_id = ?1) ORDER BY a.on_date DESC, a.created_at DESC",
    )?;
    let rows = st.query_map(params![peer], |r| {
        let author: String = r.get(10)?;
        let dir: String = r.get(3)?;
        let due: Option<String> = r.get(8)?;
        let back: Option<String> = r.get(9)?;
        Ok(AidRow {
            id: r.get(0)?,
            peer_id: r.get(1)?,
            peer: r.get(2)?,
            direction: if author == me { dir } else { opposite(&dir).into() },
            kind: r.get(4)?,
            what: r.get(5)?,
            for_whom: r.get(6)?,
            on_date: r.get(7)?,
            overdue: back.is_none() && due.as_deref().is_some_and(|d| d < today),
            return_due: due,
            returned_on: back,
            ours: author == me,
            from_gift: r.get::<_, Option<String>>(11)?.is_some(),
            arrived_on: r.get(12)?,
            product_id: if author == me { r.get(13)? } else { None },
            quantity: r.get(14)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The entries this household wrote about one peer, for its next package (deletions too).
pub fn for_peer(conn: &Connection, peer: &str) -> CResult<Vec<AidShare>> {
    let me = my_id(conn)?;
    let mut st = conn.prepare(
        "SELECT id, direction, kind, what, for_whom, on_date, return_due, returned_on, author, deleted, modified_at, quantity
         FROM aid_entry WHERE peer_id = ?1 AND author = ?2 ORDER BY on_date",
    )?;
    let v = st
        .query_map(params![peer, me], |r| {
            Ok(AidShare {
                id: r.get(0)?,
                direction: r.get(1)?,
                kind: r.get(2)?,
                what: r.get(3)?,
                for_whom: r.get(4)?,
                on_date: r.get(5)?,
                return_due: r.get(6)?,
                returned_on: r.get(7)?,
                author: r.get(8)?,
                deleted: r.get::<_, i64>(9)? == 1,
                modified_at: r.get(10)?,
                quantity: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Merge the entries a peer wrote, newest version wins. Entries claiming to be
/// written by anyone but that peer are ignored.
pub fn merge(conn: &Connection, peer: &str, entries: &[AidShare]) -> CResult<usize> {
    let mut n = 0;
    for e in entries.iter().filter(|e| e.author == peer) {
        if !matches!(e.direction.as_str(), "given" | "received") || !KINDS.iter().any(|(k, _)| *k == e.kind) || parse_date(&e.on_date).is_err() {
            continue;
        }
        let have: Option<(String, String)> = conn.query_row("SELECT modified_at, peer_id FROM aid_entry WHERE id = ?1", [&e.id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match have {
            Some((_, p)) if p != peer => continue,
            Some((m, _)) if m >= e.modified_at => continue,
            Some(_) => {
                conn.execute(
                    "UPDATE aid_entry SET direction=?2, kind=?3, what=?4, for_whom=?5, on_date=?6, return_due=?7, returned_on=?8, deleted=?9, modified_at=?10, quantity=?11 WHERE id=?1",
                    params![e.id, e.direction, e.kind, e.what, e.for_whom, e.on_date, e.return_due, e.returned_on, e.deleted as i64, e.modified_at, e.quantity],
                )?;
            }
            None => {
                conn.execute(
                    "INSERT INTO aid_entry (id, peer_id, direction, kind, what, for_whom, on_date, return_due, returned_on, author, deleted, created_at, modified_at, quantity)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12,?13)",
                    params![e.id, peer, e.direction, e.kind, e.what, e.for_whom, e.on_date, e.return_due, e.returned_on, e.author, e.deleted as i64, e.modified_at, e.quantity],
                )?;
            }
        }
        n += 1;
    }
    Ok(n)
}

/// A gift from the Giving screen to someone linked to a paired household goes into the ledger.
pub fn from_gift(conn: &Connection, person_id: &str, on: &str, what: &str) -> CResult<()> {
    let Some(me) = super::identity::me(conn)? else { return Ok(()) };
    let peer: Option<String> = conn
        .query_row(
            "SELECT pp.peer_id FROM community_peer_person pp JOIN community_peer p ON p.id = pp.peer_id WHERE pp.person_id = ?1 AND p.revoked_on IS NULL",
            [person_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(peer) = peer else { return Ok(()) };
    let who: String = conn.query_row("SELECT name FROM person WHERE id = ?1", [person_id], |r| r.get(0))?;
    let now = now_iso();
    conn.execute(
        "INSERT INTO aid_entry (id, peer_id, direction, kind, what, for_whom, on_date, author, gift_id, created_at, modified_at)
         VALUES (?1,?2,'given','gift',?3,?4,?5,?6,?7,?8,?8)",
        params![new_id(), peer, what, who, on, me.household_id, "giving", now],
    )?;
    Ok(())
}

/// The receiving household marks a gift or loan from another household as arrived.
pub fn arrived(conn: &Connection, id: &str, on: &str) -> CResult<()> {
    parse_date(on)?;
    let me = my_id(conn)?;
    let author: Option<String> = conn.query_row("SELECT author FROM aid_entry WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0)).optional()?;
    match author {
        None => Err(bad("That ledger entry no longer exists.")),
        Some(a) if a == me => Err(bad("The household that received it marks it arrived.")),
        Some(_) => {
            conn.execute("UPDATE aid_entry SET arrived_on = ?1 WHERE id = ?2", params![on, id])?;
            Ok(())
        }
    }
}

/// Our "arrived" marks on entries a peer wrote, to send back to them.
pub fn acks_for_peer(conn: &Connection, peer: &str) -> CResult<Vec<Ack>> {
    let mut st = conn.prepare("SELECT id, arrived_on FROM aid_entry WHERE peer_id = ?1 AND author = ?1 AND arrived_on IS NOT NULL")?;
    let v = st.query_map([peer], |r| Ok(Ack { id: r.get(0)?, arrived_on: r.get(1)? }))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// A peer's "arrived" marks on entries we wrote for them.
pub fn merge_acks(conn: &Connection, peer: &str, acks: &[Ack]) -> CResult<()> {
    let me = my_id(conn)?;
    for a in acks {
        if parse_date(&a.arrived_on).is_ok() {
            conn.execute("UPDATE aid_entry SET arrived_on = ?1 WHERE id = ?2 AND peer_id = ?3 AND author = ?4", params![a.arrived_on, a.id, peer, me])?;
        }
    }
    Ok(())
}

/// Our item out on loan, and to whom, for its Inventory page.
pub fn loans_for(conn: &Connection, product_id: &str, today: &str) -> CResult<Vec<LoanOut>> {
    let Some(me) = super::identity::me(conn)? else { return Ok(vec![]) };
    let mut st = conn.prepare(
        "SELECT a.id, p.name, a.on_date, a.return_due, a.arrived_on FROM aid_entry a JOIN community_peer p ON p.id = a.peer_id
         WHERE a.product_id = ?1 AND a.author = ?2 AND a.kind = 'loan' AND a.direction = 'given' AND a.returned_on IS NULL AND a.deleted = 0
         ORDER BY a.on_date",
    )?;
    let v = st
        .query_map(params![product_id, me.household_id], |r| {
            let due: Option<String> = r.get(3)?;
            Ok(LoanOut { entry_id: r.get(0)?, peer: r.get(1)?, on_date: r.get(2)?, overdue: due.as_deref().is_some_and(|d| d < today), return_due: due, arrived_on: r.get(4)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Every item of ours out on loan now, by product, for the Inventory list.
pub fn loans_out(conn: &Connection) -> CResult<std::collections::BTreeMap<String, Vec<String>>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let Some(me) = super::identity::me(conn)? else { return Ok(out) };
    let mut st = conn.prepare(
        "SELECT a.product_id, COALESCE(a.quantity, 1), p.name FROM aid_entry a JOIN community_peer p ON p.id = a.peer_id
         WHERE a.product_id IS NOT NULL AND a.author = ?1 AND a.kind = 'loan' AND a.direction = 'given' AND a.returned_on IS NULL AND a.deleted = 0",
    )?;
    for row in st.query_map([me.household_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))? {
        let (pid, q, peer) = row?;
        // "2 to Jones, Oak Ave.": how many, and who has them.
        let n = if q.fract() == 0.0 { format!("{q:.0}") } else { format!("{q}") };
        out.entry(pid).or_default().push(format!("{n} to {peer}"));
    }
    Ok(out)
}

/// An entry the other household wrote, made at the Table while both were there: the same id,
/// author and wording as theirs, so both ledgers match without waiting for the next swap.
#[allow(clippy::too_many_arguments)]
pub fn add_theirs(conn: &Connection, id: &str, peer: &str, kind: &str, what: &str, on: &str, return_due: Option<&str>, quantity: Option<f64>) -> CResult<()> {
    parse_date(on)?;
    let now = now_iso();
    conn.execute(
        "INSERT OR IGNORE INTO aid_entry (id, peer_id, direction, kind, what, on_date, return_due, author, quantity, created_at, modified_at)
         VALUES (?1, ?2, 'given', ?3, ?4, ?5, ?6, ?2, ?7, ?8, ?8)",
        params![id, peer, kind, what, on, return_due, quantity, now],
    )?;
    Ok(())
}
