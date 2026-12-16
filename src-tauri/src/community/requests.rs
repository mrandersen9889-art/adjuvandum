//! Requests in the village (intake E15) and the group relay (intake A3).
//!
//! ```text
//!  post(need | offer, lifeline, words, chosen households) ── signed by this household
//!      └─► rides in each chosen household's next package (Share.requests)
//!  received ─► "We can help" ── a signed answer ─► back in the next package (Share.answers)
//!  a group's household ─► "Pass it along" (only if the poster allowed it), signature kept
//!  board ─► for each need: who answered, who has it extra, whose coverage is sound;
//!           for each offer: who asked, who runs short
//! ```
//!
//! The match is shown on both sides: the poster sees who can help, the helper sees that
//! its answer went out. Nobody can change a request on the way: it is signed, and the
//! household ID is worked out from the keys it carries.

use super::{b64, bad, unb64, CResult};
use crate::db::{self, new_id, now_iso};
use crate::inventory::parse_date;
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A request stays open this many days unless the poster chooses otherwise.
pub const OPEN_DAYS: i64 = 14;
/// A closed request is still sent this long, so the others see it was filled.
pub const CLOSED_SHOWN_DAYS: i64 = 14;

/// A need or an offer, as signed by the household that posted it.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: String,
    /// The household ID of the poster.
    pub origin: String,
    pub origin_name: String,
    pub sign_pk: String,
    pub box_pk: String,
    /// "need" or "offer".
    pub kind: String,
    /// A FEMA lifeline id, when it fits one.
    pub lifeline: Option<String>,
    pub what: String,
    pub note: Option<String>,
    pub urgent: bool,
    pub posted_on: String,
    pub until_on: String,
    pub closed: bool,
    /// The poster allows a group's household to pass it along.
    pub relay_ok: bool,
    pub sig: String,
    /// Not signed: the household that passed it along, if it came that way.
    #[serde(default)]
    pub via: Option<String>,
}

/// "We can help", signed by the household that answers.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub request_id: String,
    /// The household that posted the request.
    pub origin: String,
    pub from: String,
    pub from_name: String,
    pub sign_pk: String,
    pub box_pk: String,
    pub note: Option<String>,
    pub on_date: String,
    pub withdrawn: bool,
    pub sig: String,
    #[serde(default)]
    pub via: Option<String>,
}

impl Notice {
    fn signed_text(&self) -> String {
        serde_json::to_string(&(
            "adjr1",
            &self.id,
            &self.origin,
            &self.origin_name,
            &self.sign_pk,
            &self.box_pk,
            &self.kind,
            &self.lifeline,
            &self.what,
            &self.note,
            self.urgent,
            &self.posted_on,
            &self.until_on,
            self.closed,
            self.relay_ok,
        ))
        .expect("json")
    }
}

impl Answer {
    fn signed_text(&self) -> String {
        serde_json::to_string(&("adja1", &self.request_id, &self.origin, &self.from, &self.from_name, &self.sign_pk, &self.box_pk, &self.note, &self.on_date, self.withdrawn))
            .expect("json")
    }
}

/// The keys carried must give the household ID claimed, and the signature must hold.
fn genuine(id: &str, sign_pk: &str, box_pk: &str, text: &str, sig: &str) -> bool {
    let (Ok(s), Ok(b), Ok(g)) = (unb64(sign_pk), unb64(box_pk), unb64(sig)) else { return false };
    let (Ok(s), Ok(b), Ok(g)) = (<[u8; 32]>::try_from(s), <[u8; 32]>::try_from(b), <[u8; 64]>::try_from(g)) else { return false };
    if super::identity::household_id(&s, &b) != id {
        return false;
    }
    let Ok(vk) = VerifyingKey::from_bytes(&s) else { return false };
    vk.verify(text.as_bytes(), &Signature::from_bytes(&g)).is_ok()
}

pub fn notice_genuine(n: &Notice) -> bool {
    genuine(&n.origin, &n.sign_pk, &n.box_pk, &n.signed_text(), &n.sig)
}

pub fn answer_genuine(a: &Answer) -> bool {
    genuine(&a.from, &a.sign_pk, &a.box_pk, &a.signed_text(), &a.sig)
}

fn sign_notice(me: &super::identity::SelfRow, mut n: Notice) -> Notice {
    n.origin = me.household_id.clone();
    n.origin_name = me.name.clone();
    n.sign_pk = b64(&me.keys.sign_pk());
    n.box_pk = b64(&me.keys.box_pk());
    n.via = None;
    n.sig = b64(&me.keys.sign.sign(n.signed_text().as_bytes()).to_bytes());
    n
}

fn sign_answer(me: &super::identity::SelfRow, mut a: Answer) -> Answer {
    a.from = me.household_id.clone();
    a.from_name = me.name.clone();
    a.sign_pk = b64(&me.keys.sign_pk());
    a.box_pk = b64(&me.keys.box_pk());
    a.via = None;
    a.sig = b64(&me.keys.sign.sign(a.signed_text().as_bytes()).to_bytes());
    a
}

fn add_days(day: &str, n: i64) -> CResult<String> {
    Ok((parse_date(day)? + time::Duration::days(n)).to_string())
}

/// Open: not closed and not past its last day.
pub fn is_open(n: &Notice, today: &str) -> bool {
    !n.closed && n.until_on.as_str() >= today
}

// ------------------------------------------------------------------ lifelines

/// Lifeline id → its name, in the order of the lifelines file.
pub fn lifeline_names() -> Vec<(String, String)> {
    crate::readiness::lifeline_specs().into_iter().map(|l| (l.id, l.name)).collect()
}

pub fn lifeline_name(id: &str) -> String {
    lifeline_names().into_iter().find(|(i, _)| i == id).map(|(_, n)| n).unwrap_or_else(|| id.to_string())
}

/// Category name → the lifelines its supplies count toward (from data/reference/lifelines.json).
pub fn category_lifelines(conn: &Connection) -> CResult<BTreeMap<String, Vec<String>>> {
    let specs = crate::readiness::lifeline_specs();
    let mut st = conn.prepare("SELECT code, name FROM category WHERE deleted = 0")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(code, name)| (name, specs.iter().filter(|s| s.rules.iter().any(|r| r.category == code)).map(|s| s.id.clone()).collect()))
        .collect())
}

// ------------------------------------------------------------------ posting

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct PostInput {
    pub kind: String,
    pub lifeline: Option<String>,
    pub what: String,
    pub note: Option<String>,
    #[serde(default)]
    pub urgent: bool,
    /// Days it stays open (default 14).
    pub open_days: Option<i64>,
    #[serde(default)]
    pub relay_ok: bool,
    pub to: Vec<String>,
}

fn live_peer(conn: &Connection, id: &str) -> CResult<String> {
    let row: Option<(String, Option<String>)> = conn.query_row("SELECT name, revoked_on FROM community_peer WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    match row {
        None => Err(bad("That household is not paired.")),
        Some((name, Some(_))) => Err(bad(&format!("The pairing with {name} was revoked; meet again first."))),
        Some((name, None)) => Ok(name),
    }
}

/// Post a need or an offer to the chosen households. The deciders agree, as for any sharing.
pub fn post(conn: &Connection, input: &PostInput, agreed: &[String], today: &str) -> CResult<String> {
    let me = super::identity::require_me(conn)?;
    if input.kind != "need" && input.kind != "offer" {
        return Err(bad("A request is a need or an offer."));
    }
    let what = input.what.trim();
    if what.is_empty() {
        return Err(bad("Say in a few words what is needed or offered."));
    }
    if let Some(l) = &input.lifeline {
        if !lifeline_names().iter().any(|(i, _)| i == l) {
            return Err(bad("Unknown lifeline."));
        }
    }
    if input.to.is_empty() {
        return Err(bad("Choose at least one household to send it to."));
    }
    let names: Vec<String> = input.to.iter().map(|p| live_peer(conn, p)).collect::<CResult<_>>()?;
    let by = super::decide::check(conn, today, agreed)?;
    let days = input.open_days.unwrap_or(OPEN_DAYS).clamp(1, 90);
    let n = sign_notice(
        &me,
        Notice {
            id: new_id(),
            kind: input.kind.clone(),
            lifeline: input.lifeline.clone(),
            what: what.to_string(),
            note: input.note.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            urgent: input.urgent,
            posted_on: today.to_string(),
            until_on: add_days(today, days)?,
            closed: false,
            relay_ok: input.relay_ok,
            ..Default::default()
        },
    );
    let tx = db::Atomic::begin(conn)?;
    tx.execute(
        "INSERT INTO community_request (id, data, posted_on, modified_at) VALUES (?1, ?2, ?3, ?4)",
        params![n.id, serde_json::to_string(&n).unwrap(), today, now_iso()],
    )?;
    for p in &input.to {
        tx.execute("INSERT OR IGNORE INTO community_request_to (request_id, peer_id) VALUES (?1, ?2)", params![n.id, p])?;
    }
    let word = if n.kind == "need" { "Need" } else { "Offer" };
    db::log_change(&tx, "community", Some(&n.id), "created", &format!("{word} posted to {}: {}; agreed by {by}", names.join(", "), n.what))?;
    tx.commit()?;
    Ok(n.id)
}

fn own(conn: &Connection, id: &str) -> CResult<Notice> {
    let data: String = conn.query_row("SELECT data FROM community_request WHERE id = ?1", [id], |r| r.get(0)).optional()?.ok_or_else(|| bad("That request is not on record."))?;
    serde_json::from_str(&data).map_err(|_| bad("That request is damaged."))
}

/// Close a request (filled, or no longer needed). It is signed again, so the others see it closed.
pub fn close(conn: &Connection, id: &str, today: &str) -> CResult<()> {
    let me = super::identity::require_me(conn)?;
    let mut n = own(conn, id)?;
    if n.closed {
        return Ok(());
    }
    n.closed = true;
    let n = sign_notice(&me, n);
    conn.execute(
        "UPDATE community_request SET data = ?2, closed_on = ?3, modified_at = ?4 WHERE id = ?1",
        params![id, serde_json::to_string(&n).unwrap(), today, now_iso()],
    )?;
    db::log_change(conn, "community", Some(id), "updated", &format!("Request closed: {}", n.what))?;
    Ok(())
}

/// Remove a request altogether (it stops travelling; the others' copies age out).
pub fn remove(conn: &Connection, id: &str) -> CResult<()> {
    let n = own(conn, id)?;
    conn.execute("DELETE FROM community_request WHERE id = ?1", [id])?;
    db::log_change(conn, "community", Some(id), "deleted", &format!("Request removed: {}", n.what))?;
    Ok(())
}

// ------------------------------------------------------------------ what came in

/// The latest share from each live household, with its sender's ID and name.
fn received(conn: &Connection) -> CResult<Vec<(String, String, super::share::Share)>> {
    let mut st = conn.prepare(
        "SELECT p.id, p.name, r.data FROM community_received r JOIN community_peer p ON p.id = r.peer_id WHERE p.revoked_on IS NULL ORDER BY p.name COLLATE NOCASE",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().filter_map(|(id, name, data)| serde_json::from_str(&data).ok().map(|s| (id, name, s))).collect())
}

/// One incoming request, with the household it came from.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    pub notice: Notice,
    pub lifeline_name: Option<String>,
    /// The paired household it reached us from (the poster, or the group that passed it along).
    pub from_peer: String,
    pub from_peer_name: String,
    /// The poster is paired with us directly.
    pub poster_paired: bool,
    pub open: bool,
    pub my_answer: Option<Answer>,
    /// Why this household could fill it (for a need), or use it (for an offer).
    pub we_could: Vec<String>,
    /// This household passes it along for its group.
    pub relayed: bool,
    /// It may be passed along: the poster allows it and this household speaks for a group.
    pub can_relay: bool,
}

/// Every request that reached this household, newest first; one copy each (the poster's own if both came).
pub fn incoming(conn: &Connection, today: &str) -> CResult<Vec<Incoming>> {
    let Some(me) = super::identity::me(conn)? else { return Ok(vec![]) };
    let paired: BTreeSet<String> = conn.prepare("SELECT id FROM community_peer WHERE revoked_on IS NULL")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut by: BTreeMap<String, (Notice, String, String)> = BTreeMap::new();
    for (pid, pname, s) in received(conn)? {
        for mut n in s.requests.unwrap_or_default() {
            if n.origin == me.household_id || !notice_genuine(&n) {
                continue;
            }
            let direct = n.origin == pid;
            if direct {
                n.via = None;
            } else if n.via.is_none() {
                n.via = Some(pname.clone());
            }
            match by.get(&n.id) {
                // The poster's own copy wins over one passed along; a later version wins over an earlier.
                Some((old, _, _)) if old.via.is_none() && !direct => {}
                Some((old, _, _)) if old.closed && !n.closed && old.via.is_none() == direct => {}
                _ => {
                    by.insert(n.id.clone(), (n, pid.clone(), pname.clone()));
                }
            }
        }
    }
    let answers = my_answers(conn)?;
    let relayed: BTreeSet<String> = conn.prepare("SELECT request_id FROM community_relay")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut v: Vec<Incoming> = by
        .into_values()
        .map(|(n, pid, pname)| -> CResult<Incoming> {
            Ok(Incoming {
                lifeline_name: n.lifeline.as_deref().map(lifeline_name),
                poster_paired: paired.contains(&n.origin),
                open: is_open(&n, today),
                my_answer: answers.get(&n.id).cloned(),
                we_could: we_could(conn, &n, today)?,
                relayed: relayed.contains(&n.id),
                can_relay: n.relay_ok && me.group_name.is_some(),
                from_peer: pid,
                from_peer_name: pname,
                notice: n,
            })
        })
        .collect::<CResult<_>>()?;
    v.sort_by(|a, b| b.open.cmp(&a.open).then(b.notice.urgent.cmp(&a.notice.urgent)).then(b.notice.posted_on.cmp(&a.notice.posted_on)));
    Ok(v)
}

fn my_answers(conn: &Connection) -> CResult<BTreeMap<String, Answer>> {
    let mut st = conn.prepare("SELECT request_id, data FROM community_answer")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().filter_map(|(id, d)| serde_json::from_str(&d).ok().map(|a| (id, a))).collect())
}

/// What this household itself has toward a request: for a need, what it could give; for an offer, why it could use it.
fn we_could(conn: &Connection, n: &Notice, today: &str) -> CResult<Vec<String>> {
    let Some(l) = &n.lifeline else { return Ok(vec![]) };
    let name = lifeline_name(l);
    let cov = super::share::coverage(conn, today)?;
    let mine = cov.iter().find(|c| c.lifeline == name);
    let mut v = vec![];
    if n.kind == "need" {
        let map = category_lifelines(conn)?;
        let extra: Vec<String> = super::share::offers(conn, today)?.into_iter().filter(|c| map.get(c).is_some_and(|ls| ls.contains(l))).collect();
        if !extra.is_empty() {
            v.push(format!("We have extra: {}.", extra.join(", ")));
        }
        if let Some(c) = mine.filter(|c| c.status == "ok") {
            v.push(format!("Our {name} is sound{}.", c.days.map(|d| format!(" ({d:.0} days)")).unwrap_or_default()));
        }
    } else if let Some(c) = mine.filter(|c| c.status == "low" || c.status == "out") {
        v.push(format!("Our {name} runs short{}.", c.days.map(|d| format!(" ({d:.1} days)")).unwrap_or_default()));
    }
    Ok(v)
}

// ------------------------------------------------------------------ answering and passing along

/// "We can help" (or take it back with `withdrawn`).
pub fn answer(conn: &Connection, request_id: &str, note: Option<&str>, withdrawn: bool, today: &str) -> CResult<()> {
    let me = super::identity::require_me(conn)?;
    let inc = incoming(conn, today)?.into_iter().find(|i| i.notice.id == request_id).ok_or_else(|| bad("That request is not here any more."))?;
    if !withdrawn && !inc.open {
        return Err(bad("That request is closed."));
    }
    let a = sign_answer(
        &me,
        Answer {
            request_id: request_id.into(),
            origin: inc.notice.origin.clone(),
            note: note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            on_date: today.into(),
            withdrawn,
            ..Default::default()
        },
    );
    conn.execute(
        "INSERT INTO community_answer (request_id, origin, data, modified_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(request_id) DO UPDATE SET data = excluded.data, modified_at = excluded.modified_at",
        params![request_id, a.origin, serde_json::to_string(&a).unwrap(), now_iso()],
    )?;
    let said = if withdrawn { "Answer taken back" } else { "We can help" };
    db::log_change(conn, "community", Some(request_id), "updated", &format!("{said}: {} ({})", inc.notice.what, inc.notice.origin_name))?;
    Ok(())
}

/// Pass a request along to the rest of this household's village, for its group (intake A3).
pub fn relay(conn: &Connection, request_id: &str, on: bool, today: &str) -> CResult<()> {
    let me = super::identity::require_me(conn)?;
    if !on {
        conn.execute("DELETE FROM community_relay WHERE request_id = ?1", [request_id])?;
        return db::log_change(conn, "community", Some(request_id), "updated", "Stopped passing a request along").map_err(Into::into);
    }
    let Some(group) = me.group_name.clone() else {
        return Err(bad("Only a household that speaks for a group (a parish, CERT team or co-op) passes requests along. Set the group under This household."));
    };
    let inc = incoming(conn, today)?.into_iter().find(|i| i.notice.id == request_id).ok_or_else(|| bad("That request is not here any more."))?;
    if !inc.notice.relay_ok {
        return Err(bad(&format!("{} did not allow this request to be passed along.", inc.notice.origin_name)));
    }
    let mut n = inc.notice.clone();
    n.via = None;
    conn.execute(
        "INSERT INTO community_relay (request_id, origin, data, relayed_on) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(request_id) DO UPDATE SET data = excluded.data",
        params![request_id, n.origin, serde_json::to_string(&n).unwrap(), today],
    )?;
    db::log_change(conn, "community", Some(request_id), "updated", &format!("Passing along for {group}: {} ({})", n.what, n.origin_name))?;
    Ok(())
}

/// Refresh relayed copies from the latest received (a closed request travels on closed).
fn relayed_notices(conn: &Connection, today: &str) -> CResult<Vec<Notice>> {
    let mut st = conn.prepare("SELECT request_id, data FROM community_relay")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    let latest: BTreeMap<String, Notice> = incoming(conn, today)?.into_iter().map(|i| (i.notice.id.clone(), i.notice)).collect();
    Ok(rows
        .into_iter()
        .filter_map(|(id, d)| latest.get(&id).cloned().or_else(|| serde_json::from_str(&d).ok()))
        .filter(|n: &Notice| notice_genuine(n) && (is_open(n, today) || n.until_on.as_str() >= today))
        .collect())
}

// ------------------------------------------------------------------ what goes out

/// The requests and answers for one paired household's next package.
pub fn for_peer(conn: &Connection, peer: &str, today: &str) -> CResult<(Vec<Notice>, Vec<Answer>)> {
    let Some(me) = super::identity::me(conn)? else { return Ok((vec![], vec![])) };
    let shown_from = add_days(today, -CLOSED_SHOWN_DAYS)?;
    let mut st = conn.prepare(
        "SELECT r.data FROM community_request r JOIN community_request_to t ON t.request_id = r.id
         WHERE t.peer_id = ?1 AND (r.closed_on IS NULL OR r.closed_on >= ?2) ORDER BY r.posted_on",
    )?;
    let mut notices: Vec<Notice> = st
        .query_map(params![peer, shown_from], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter_map(|d| serde_json::from_str(&d).ok())
        .filter(|n: &Notice| n.closed || n.until_on.as_str() >= shown_from.as_str())
        .collect();
    if me.group_name.is_some() {
        for mut n in relayed_notices(conn, today)? {
            if n.origin != peer && !notices.iter().any(|x| x.id == n.id) {
                n.via = Some(me.name.clone());
                notices.push(n);
            }
        }
    }
    // Our answers: to requests the peer posted, or that reached us through the peer.
    let through: BTreeSet<String> = incoming(conn, today)?.into_iter().filter(|i| i.from_peer == peer || i.notice.origin == peer).map(|i| i.notice.id).collect();
    let mut answers: Vec<Answer> = my_answers(conn)?.into_values().filter(|a| a.origin == peer || through.contains(&a.request_id)).collect();
    // As a group's household: carry other households' answers back to the poster of a request we passed along.
    if me.group_name.is_some() {
        let ours: BTreeSet<String> = conn.prepare("SELECT request_id FROM community_relay WHERE origin = ?1")?.query_map([peer], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for (pid, pname, s) in received(conn)? {
            if pid == peer {
                continue;
            }
            for mut a in s.answers.unwrap_or_default() {
                if a.origin == peer && ours.contains(&a.request_id) && answer_genuine(&a) && !answers.iter().any(|x| x.request_id == a.request_id && x.from == a.from) {
                    a.via = Some(pname.clone());
                    answers.push(a);
                }
            }
        }
    }
    Ok((notices, answers))
}

// ------------------------------------------------------------------ the board

/// A household that could fill a need (or use an offer), and why.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub household: String,
    pub peer_id: Option<String>,
    pub reason: String,
    /// 4 = said so, 3 = posted the matching request, 2 = has it extra / runs short, 1 = coverage sound.
    pub strength: u8,
    /// "confirmed", "unsure" (a year without reconfirming), or "not paired" (came through a group).
    pub trust: String,
    pub via: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mine {
    pub notice: Notice,
    pub lifeline_name: Option<String>,
    pub open: bool,
    pub closed_on: Option<String>,
    pub to: Vec<String>,
    pub matches: Vec<Match>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub mine: Vec<Mine>,
    pub incoming: Vec<Incoming>,
    pub lifelines: Vec<(String, String)>,
    pub speaks_for: Option<String>,
}

pub fn board(conn: &Connection, today: &str) -> CResult<Board> {
    let me = super::identity::me(conn)?;
    let mut mine = vec![];
    if let Some(me) = &me {
        let peers = super::peers::list(conn, today)?;
        let inc = incoming(conn, today)?;
        let map = category_lifelines(conn)?;
        let mut st = conn.prepare("SELECT id, data, closed_on FROM community_request ORDER BY closed_on IS NOT NULL, posted_on DESC")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        for (id, data, closed_on) in rows {
            let Ok(n) = serde_json::from_str::<Notice>(&data) else { continue };
            let to: Vec<String> = conn
                .prepare("SELECT p.name FROM community_request_to t JOIN community_peer p ON p.id = t.peer_id WHERE t.request_id = ?1 ORDER BY p.name COLLATE NOCASE")?
                .query_map([&id], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            let matches = matches_for(&n, &me.household_id, &peers, &inc, &map);
            mine.push(Mine { lifeline_name: n.lifeline.as_deref().map(lifeline_name), open: is_open(&n, today), closed_on, to, matches, notice: n });
        }
    }
    Ok(Board { mine, incoming: incoming(conn, today)?, lifelines: lifeline_names(), speaks_for: me.and_then(|m| m.group_name) })
}

fn matches_for(n: &Notice, me: &str, peers: &[super::peers::PeerView], inc: &[Incoming], map: &BTreeMap<String, Vec<String>>) -> Vec<Match> {
    let mut v: Vec<Match> = vec![];
    let lname = n.lifeline.as_deref().map(lifeline_name);
    let mut push = |m: Match| {
        if let Some(x) = v.iter_mut().find(|x| x.household == m.household) {
            if m.strength > x.strength {
                *x = m;
            }
        } else {
            v.push(m);
        }
    };
    for p in peers.iter().filter(|p| p.revoked_on.is_none()) {
        let Some(r) = &p.received else { continue };
        let s = &r.share;
        let base = |reason: String, strength: u8| Match { household: p.name.clone(), peer_id: Some(p.id.clone()), reason, strength, trust: p.trust.clone(), via: None };
        // Said so, directly or (for the poster) carried back by a group.
        for a in s.answers.iter().flatten().filter(|a| a.request_id == n.id && a.origin == me && !a.withdrawn && answer_genuine(a)) {
            let said = format!("Said they can help{}", a.note.as_ref().map(|x| format!(": {x}")).unwrap_or_default());
            if a.from == p.id {
                push(base(said, 4));
            } else {
                let paired = peers.iter().find(|q| q.id == a.from && q.revoked_on.is_none());
                push(Match {
                    household: a.from_name.clone(),
                    peer_id: paired.map(|q| q.id.clone()),
                    reason: said,
                    strength: 4,
                    trust: paired.map(|q| q.trust.clone()).unwrap_or_else(|| "not paired".into()),
                    via: Some(p.name.clone()),
                });
            }
        }
        let Some(l) = &n.lifeline else { continue };
        let ln = lname.clone().unwrap_or_default();
        let other = if n.kind == "need" { "offer" } else { "need" };
        for i in inc.iter().filter(|i| i.open && i.notice.origin == p.id && i.notice.kind == other && i.notice.lifeline.as_deref() == Some(l)) {
            push(base(format!("{} {}", if other == "offer" { "Offers:" } else { "Asked for:" }, i.notice.what), 3));
        }
        let cov = s.coverage.iter().flatten().find(|c| c.lifeline == ln);
        if n.kind == "need" {
            let extra: Vec<&String> = s.offers.iter().flatten().filter(|c| map.get(*c).is_some_and(|ls| ls.contains(l))).collect();
            if !extra.is_empty() {
                push(base(format!("Has extra: {}", extra.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")), 2));
            }
            if let Some(c) = cov.filter(|c| c.status == "ok") {
                push(base(format!("Their {ln} is sound{}", c.days.map(|d| format!(" ({d:.0} days)")).unwrap_or_default()), 1));
            }
        } else {
            if s.needs.iter().flatten().any(|x| *x == ln) || cov.is_some_and(|c| c.status == "low" || c.status == "out") {
                push(base(format!("Runs short on {ln}"), 2));
            }
        }
    }
    v.sort_by(|a, b| b.strength.cmp(&a.strength).then((a.trust != "confirmed").cmp(&(b.trust != "confirmed"))).then(a.household.cmp(&b.household)));
    v
}

/// Open urgent needs from other households (for the "!" window).
pub fn urgent_needs(conn: &Connection, today: &str) -> CResult<Vec<(String, String)>> {
    Ok(incoming(conn, today)?
        .into_iter()
        .filter(|i| i.open && i.notice.urgent && i.notice.kind == "need" && i.my_answer.as_ref().is_none_or(|a| a.withdrawn))
        .map(|i| (i.notice.origin_name, i.notice.what))
        .collect())
}
