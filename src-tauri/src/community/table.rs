//! The Table (Phase 9; docs/features/exchange-table.md, with the decisions of 2026-11-29 in its §12).
//!
//! ```text
//!  both press Go to the Table ─► nearby finds that one household (Wi-Fi now, Bluetooth next)
//!  seated ─► news swapped both ways at once; each side's prepared lists cross ("They have")
//!         ─► the connection stays open while the Table window is open:
//!              Put      lay something on the table (ours to give, or a request for theirs)
//!              Take     take it back
//!              Answer   yes / no / let's talk it over, item by item, while talking
//!              Say      a sentence on the status line ("What would you need for this?")
//!              Propose  the whole table, as it stands (its digest), with who agreed
//!              Counter  "not like that": the proposal is withdrawn, change something
//!              Decline  no to the proposal, with a reason
//!              Accept   yes to the proposal: agreed; both screens show the same six-digit number
//!              Divide   cut and choose: one household splits a shared lot into two shares
//!              Choose   the other household picks one; it becomes a line like any other
//!              Handed   one line handed over (stock, ledger)
//!              Cancel   before everything is handed over, with a reason
//!              Bye      leaving the table (Seal and part, or Leave without sealing)
//!  every message is sealed for the other household and signed, like the stick's packages
//! ```
//!
//! Both computers apply every message the same way, so both tables always read the same. Who may
//! say yes (decided 2026-11-28 and 2026-11-29): one head at the table may propose or accept what
//! either household prepared; a **big item** (anything not prepared, any loan longer than 30 days)
//! needs every head who decides.
//!
//! Only what a household lays on the table crosses: the words, a kind, a number, a date, and what
//! the receiver should know (expiry, cautions). Never the inventory's ids, how much is on hand, or
//! where anything is kept.

use super::{decide, seal};
use crate::db::{new_id, now_iso};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

/// The five kinds of thing that go on the table (no Agreements: decided 2026-11-29).
pub const KINDS: &[(&str, &str)] = &[
    ("good", "Goods"),
    ("skill", "Skills (teaching)"),
    ("service", "Services (work)"),
    ("loan", "Loans"),
    ("info", "Information"),
];
pub const ANSWERS: &[&str] = &["yes", "no", "talk"];
/// A loan longer than this is a big item: it waits for every head.
pub const LONG_LOAN_DAYS: i64 = 30;
const MAX_SAY: usize = 300;
const KEEP_SAID: usize = 30;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TableItem {
    pub id: String,
    pub kind: String,
    pub what: String,
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    /// It came off a prepared list (agreed beforehand).
    #[serde(default)]
    pub prepared: bool,
    /// Placed by the household that would receive it: a request for something of theirs.
    #[serde(default)]
    pub requested: bool,
    /// A loan's date due back; when a lesson or work is to happen.
    #[serde(default)]
    pub due: Option<String>,
    /// What the receiver should know: expiry, cautions, a look-alike warning; or the information itself.
    #[serde(default)]
    pub details: Option<String>,
    /// For the receiver's "Add to our inventory?": the category number (1 to 9) and subcategory.
    #[serde(default)]
    pub category_code: Option<i64>,
    #[serde(default)]
    pub subcategory: Option<String>,
    #[serde(default)]
    pub expires_on: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    /// "yes", "no" or "talk".
    pub answer: String,
    /// The names of who answered.
    pub by: String,
    /// Yes from one head to something new: the other head still has to agree.
    pub waiting: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub item: TableItem,
    /// The answer of the household that did not place it.
    pub reply: Option<Reply>,
    /// Who laid it down: "ours" or "theirs" (a request is laid on the other side).
    pub placed_by: String,
    pub handed_on: Option<String>,
}

/// One entry of a prepared list, as it crosses when the households sit down ("They have").
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListEntry {
    pub id: String,
    pub kind: String,
    pub what: String,
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub details: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lists {
    /// What they could bring, lend, do or promise.
    pub offers: Vec<ListEntry>,
    /// What they mean to ask for.
    pub needs: Vec<ListEntry>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// "ours" or "theirs".
    pub by_side: String,
    pub by: String,
    pub digest: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Agreed {
    pub number: String,
    pub digest: String,
    pub our_by: String,
    pub their_by: String,
    /// The day it was agreed (the accepting household's date, the same on both sides).
    pub on: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub side: String,
    pub text: String,
}

/// Cut and choose (author, 2026-12-01; Nordstrom, *Introduction to Game Theory*, §1.1.1): when two
/// households split one thing they share (a deer, a cord of wood), one divides it into two shares and
/// the other chooses. The divider has every reason to make the shares equal, so neither can call the
/// result unfair. The choice becomes an ordinary line: whoever holds the lot gives the other its share.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Division {
    pub id: String,
    /// The shared lot: "the buck we took together", "the cord of oak".
    pub what: String,
    pub shares: [String; 2],
    /// Who divided: "ours" or "theirs" on this computer (set when it arrives; the other side chooses).
    #[serde(default)]
    pub divided_by: String,
    /// The names of who divided.
    pub by: String,
    /// The divider has the lot now; otherwise the chooser has it.
    pub divider_holds: bool,
    #[serde(default)]
    pub chosen: Option<usize>,
    #[serde(default)]
    pub chosen_by: Option<String>,
}

/// What crosses the table, sealed.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(tag = "m", rename_all = "lowercase")]
pub enum Msg {
    Lists { lists: Lists },
    Put { item: TableItem },
    Take { id: String },
    Answer { id: String, reply: Reply },
    Say { text: String },
    Propose { digest: String, by: String },
    Counter,
    Decline { reason: String },
    Accept { digest: String, by: String, on: String },
    Handed { id: String, on: String },
    Divide { division: Division },
    Choose { id: String, pick: usize, by: String },
    Cancel { reason: String },
    /// Agreed, but nothing handed over yet: back to an open table to change something
    /// (author, 2026-11-30). Either household may; the agreement is withdrawn on both computers.
    Reopen { reason: String },
    /// Who goes? at a meeting (author, 2026-12-01; the volunteer's dilemma): "we'll go" for an errand
    /// that serves the whole street, or no longer going. Sent to every household at the table.
    Goes { errand: String, by: String, going: bool },
    Bye,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TableView {
    pub peer_id: String,
    pub peer: String,
    #[serde(skip)]
    pub me_id: String,
    /// "looking", "seated", "left" (they left), "closed" (we left, or the search ended).
    pub phase: String,
    pub note: Option<String>,
    /// Their news arrived when we sat down.
    pub news: bool,
    /// How the two computers are joined: "Wi-Fi" or "Bluetooth" (for the Bluetooth test, 2026-12-01).
    pub link: Option<String>,
    /// What we give (laid down by us, or asked for by them).
    pub ours: Vec<Placed>,
    /// What they give.
    pub theirs: Vec<Placed>,
    /// Their prepared lists, sent when we sat down.
    pub their_lists: Lists,
    /// Cut and choose: lots being divided, and those already chosen (their line is on the table).
    pub divisions: Vec<Division>,
    pub proposal: Option<Proposal>,
    pub countered: bool,
    pub agreed: Option<Agreed>,
    pub cancelled: Option<String>,
    /// The status line's sentences, newest last.
    pub said: Vec<Said>,
    /// "draft", "proposed_by_you", "proposed_by_them", "countered", "agreed", "completed", "cancelled".
    pub status: String,
    /// Who changed what, and when (kept with the record when agreed).
    pub history: Vec<String>,
    /// The agreement last withdrawn by Reopen (its digest), so its saved record is withdrawn too.
    #[serde(skip)]
    pub reopened: Option<String>,
    /// Who goes?: errands a household at this table has said it will go on (side, errand, names).
    #[serde(default)]
    pub goes: Vec<Going>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Going {
    /// "ours" or "theirs".
    pub side: String,
    pub errand: String,
    pub by: String,
}

/// One side of a message: ours or theirs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Ours,
    Theirs,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Ours => "ours",
            Side::Theirs => "theirs",
        }
    }
}

fn amount(i: &TableItem) -> String {
    match (i.quantity, i.unit.as_deref()) {
        (Some(q), Some(u)) if !u.is_empty() => format!("{} {u} ", trim_num(q)),
        (Some(q), _) => format!("{} ", trim_num(q)),
        _ => String::new(),
    }
}

pub fn trim_num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        format!("{x:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl TableView {
    pub fn new(me_id: &str, peer_id: &str, peer: &str) -> TableView {
        TableView {
            peer_id: peer_id.into(),
            peer: peer.into(),
            me_id: me_id.into(),
            phase: "looking".into(),
            note: None,
            news: false,
            link: None,
            ours: vec![],
            theirs: vec![],
            their_lists: Lists::default(),
            divisions: vec![],
            proposal: None,
            countered: false,
            agreed: None,
            cancelled: None,
            said: vec![],
            status: "draft".into(),
            history: vec![],
            reopened: None,
            goes: vec![],
        }
    }

    /// Agreed, not cancelled, and nothing has changed hands (information is "given" the moment it
    /// is agreed, so it does not count): the table can still be reopened.
    pub fn can_reopen(&self) -> bool {
        self.agreed.is_some() && self.cancelled.is_none() && self.ours.iter().chain(self.theirs.iter()).all(|p| p.item.kind == "info" || p.handed_on.is_none())
    }

    fn who(&self, s: Side) -> String {
        match s {
            Side::Ours => "You".into(),
            Side::Theirs => self.peer.clone(),
        }
    }

    fn line(&mut self, s: Side, text: String) {
        self.said.push(Said { side: s.word().into(), text: text.clone() });
        if self.said.len() > KEEP_SAID {
            self.said.remove(0);
        }
        self.history.push(format!("{} {}", now_iso(), text));
    }

    fn find(&self, id: &str) -> Option<&Placed> {
        self.ours.iter().chain(self.theirs.iter()).find(|p| p.item.id == id)
    }

    fn find_mut(&mut self, id: &str) -> Option<&mut Placed> {
        self.ours.iter_mut().chain(self.theirs.iter_mut()).find(|p| p.item.id == id)
    }

    /// The same digest on both computers for the same table.
    pub fn digest(&self) -> String {
        digest_of(&self.me_id, &self.peer_id, &self.ours, &self.theirs)
    }

    fn changed(&mut self) {
        // Anything changed after a proposal withdraws it: the other side sees "Countered".
        if self.proposal.take().is_some() {
            self.countered = true;
        }
    }

    /// The same on both computers: a message from one side changes the table the same way.
    pub fn apply(&mut self, from: Side, m: &Msg) {
        let who = self.who(from);
        let open = self.agreed.is_none() && self.cancelled.is_none();
        match m {
            Msg::Lists { lists } => {
                if from == Side::Theirs {
                    self.their_lists = lists.clone();
                }
            }
            // A chosen share cannot be changed afterwards: that is what keeps cut and choose fair.
            Msg::Put { item } if open && self.divisions.iter().any(|d| d.id == item.id) => {}
            Msg::Put { item } if open => {
                // Ours to give, unless it is a request for something of theirs.
                let giver = if item.requested { other(from) } else { from };
                let text = if let Some(p) = self.find_mut(&item.id) {
                    if p.placed_by != from.word() {
                        return;
                    }
                    // Changed (a number, the words): any earlier answer no longer holds.
                    let before = format!("{}{}", amount(&p.item), p.item.what);
                    *p = Placed { item: item.clone(), reply: None, placed_by: from.word().into(), handed_on: None };
                    format!("{who} changed {before} to {}{}.", amount(item), item.what)
                } else {
                    let p = Placed { item: item.clone(), reply: None, placed_by: from.word().into(), handed_on: None };
                    match giver {
                        Side::Ours => self.ours.push(p),
                        Side::Theirs => self.theirs.push(p),
                    }
                    if item.requested {
                        format!("{who} asked for {}{}.", amount(item), item.what)
                    } else {
                        format!("{who} put {}{} on the table.", amount(item), item.what)
                    }
                };
                self.changed();
                self.line(from, text);
            }
            // The lot is shared, so either household may withdraw a division (and its line).
            Msg::Take { id } if open && self.divisions.iter().any(|d| d.id == *id) => {
                let what = self.divisions.iter().find(|d| d.id == *id).map(|d| d.what.clone()).unwrap_or_default();
                self.divisions.retain(|d| d.id != *id);
                self.ours.retain(|p| p.item.id != *id);
                self.theirs.retain(|p| p.item.id != *id);
                self.changed();
                self.line(from, format!("{who} withdrew the division of {what}."));
            }
            Msg::Take { id } if open => {
                let Some(p) = self.find(id) else { return };
                if p.placed_by != from.word() {
                    return;
                }
                let text = format!("{who} took {}{} off the table.", amount(&p.item), p.item.what);
                self.ours.retain(|p| p.item.id != *id);
                self.theirs.retain(|p| p.item.id != *id);
                self.changed();
                self.line(from, text);
            }
            // An answer is always to something the other side laid down.
            Msg::Answer { id, reply } if open => {
                let from_w = from.word();
                let Some(p) = self.find_mut(id) else { return };
                if p.placed_by == from_w {
                    return;
                }
                p.reply = Some(reply.clone());
                let what = p.item.what.clone();
                let word = match reply.answer.as_str() {
                    "yes" if reply.waiting => "yes (the other head still has to agree)".to_string(),
                    "yes" => "yes".to_string(),
                    "no" => "no".to_string(),
                    _ => "let's talk it over".to_string(),
                };
                self.line(from, format!("{} said {word} to {what}.", reply.by));
            }
            Msg::Say { text } => {
                let t: String = text.chars().take(MAX_SAY).collect();
                self.line(from, format!("{who}: {t}"));
            }
            Msg::Divide { division } if open => {
                let d = division;
                if d.what.trim().is_empty() || d.shares.iter().any(|s| s.trim().is_empty()) || self.find(&d.id).is_some() {
                    return;
                }
                // Dividing again replaces our own division, until it is chosen.
                if let Some(old) = self.divisions.iter().find(|x| x.id == d.id) {
                    if old.chosen.is_some() || old.divided_by != from.word() {
                        return;
                    }
                }
                self.divisions.retain(|x| x.id != d.id);
                let mut d = d.clone();
                d.divided_by = from.word().into();
                d.chosen = None;
                d.chosen_by = None;
                let chooser = self.who(other(from));
                let text = format!("{} divided {} into two shares for {chooser} to choose: (1) {}; (2) {}.", d.by, d.what, d.shares[0], d.shares[1]);
                self.divisions.push(d);
                self.changed();
                self.line(from, text);
            }
            Msg::Choose { id, pick, by } if open => {
                let Some(d) = self.divisions.iter_mut().find(|d| d.id == *id) else { return };
                // Only the household that did not divide chooses, and only once.
                if d.chosen.is_some() || d.divided_by == from.word() || *pick > 1 {
                    return;
                }
                d.chosen = Some(*pick);
                d.chosen_by = Some(by.clone());
                let d = d.clone();
                let divider = other(from);
                let holder = if d.divider_holds { divider } else { from };
                let receiver = other(holder);
                let got = if receiver == from { *pick } else { 1 - *pick };
                // The same words on both computers (names, not "you"), so both digests agree.
                let note = format!(
                    "Cut and choose: {} divided {}, and {by} chose. The other share stays with the giver: {}.",
                    d.by, d.what, d.shares[1 - got]
                );
                let item = TableItem { id: d.id.clone(), kind: "good".into(), what: format!("{}: {}", d.what, d.shares[got]), details: Some(note), ..Default::default() };
                // The receiver has already said yes: it divided, or it chose.
                let yes = Reply { answer: "yes".into(), by: if receiver == from { by.clone() } else { d.by.clone() }, waiting: false };
                let p = Placed { item, reply: Some(yes), placed_by: holder.word().into(), handed_on: None };
                match holder {
                    Side::Ours => self.ours.push(p),
                    Side::Theirs => self.theirs.push(p),
                }
                self.changed();
                self.line(from, format!("{by} chose share {} of {}: {}.", pick + 1, d.what, d.shares[*pick]));
            }
            Msg::Propose { .. } if open && self.divisions.iter().any(|d| d.chosen.is_none()) => {
                self.line(from, format!("{who} proposed while a share was still to be chosen. Choose first, then propose again."));
            }
            Msg::Propose { digest, by } if open => {
                if *digest != self.digest() {
                    self.line(from, format!("{who} proposed a different table from the one on this screen. Ask them to propose again."));
                    return;
                }
                self.proposal = Some(Proposal { by_side: from.word().into(), by: by.clone(), digest: digest.clone() });
                self.countered = false;
                self.line(from, format!("{by} proposed this exchange."));
            }
            Msg::Counter if open => {
                if self.proposal.take().is_some() {
                    self.countered = true;
                    self.line(from, format!("{who} countered: change what is on the table, then propose again."));
                }
            }
            Msg::Decline { reason } if open => {
                if self.proposal.take().is_some() {
                    let r = reason.trim();
                    self.line(from, if r.is_empty() { format!("{who} declined the proposal.") } else { format!("{who} declined the proposal: {r}") });
                }
            }
            Msg::Accept { digest, by, on } if open => {
                let Some(p) = self.proposal.clone() else { return };
                if p.by_side == from.word() || p.digest != *digest || *digest != self.digest() {
                    return;
                }
                let (our_by, their_by) = match from {
                    Side::Ours => (by.clone(), p.by.clone()),
                    Side::Theirs => (p.by.clone(), by.clone()),
                };
                self.agreed = Some(Agreed { number: number_of(digest), digest: digest.clone(), our_by, their_by, on: on.clone() });
                // Information is given the moment it is agreed: it is on both screens already.
                for l in self.ours.iter_mut().chain(self.theirs.iter_mut()).filter(|l| l.item.kind == "info") {
                    l.handed_on = Some(on.clone());
                }
                self.line(from, format!("{by} accepted. Agreed: both screens show {}.", number_of(digest)));
            }
            Msg::Handed { id, on } => {
                if self.agreed.is_none() || self.cancelled.is_some() {
                    return;
                }
                let list = match from {
                    Side::Ours => &mut self.ours,
                    Side::Theirs => &mut self.theirs,
                };
                if let Some(p) = list.iter_mut().find(|p| p.item.id == *id) {
                    p.handed_on = Some(on.clone());
                    let what = format!("{}{}", amount(&p.item), p.item.what);
                    self.line(from, format!("{who} handed over {what}."));
                }
            }
            Msg::Reopen { reason } => {
                if !self.can_reopen() {
                    return;
                }
                let a = self.agreed.take().expect("agreed");
                self.reopened = Some(a.digest);
                self.proposal = None;
                self.countered = true;
                for p in self.ours.iter_mut().chain(self.theirs.iter_mut()).filter(|p| p.item.kind == "info") {
                    p.handed_on = None;
                }
                let r = reason.trim();
                self.line(
                    from,
                    if r.is_empty() {
                        format!("{who} reopened the table to change something. The agreement ({}) is withdrawn: propose again when ready.", a.number)
                    } else {
                        format!("{who} reopened the table to change something: {r}. The agreement ({}) is withdrawn: propose again when ready.", a.number)
                    },
                );
            }
            Msg::Cancel { reason } => {
                if self.agreed.is_some() && self.cancelled.is_none() && !self.complete() {
                    self.cancelled = Some(reason.clone());
                    self.line(from, format!("{who} cancelled the exchange: {reason}"));
                }
            }
            // Not a term of the exchange: errands are said aloud, open or agreed, and change no digest.
            Msg::Goes { errand, by, going } => {
                let e: String = errand.trim().chars().take(MAX_SAY).collect();
                if e.is_empty() {
                    return;
                }
                self.goes.retain(|g| !(g.side == from.word() && g.errand.eq_ignore_ascii_case(&e)));
                if *going {
                    self.goes.push(Going { side: from.word().into(), errand: e.clone(), by: by.clone() });
                    self.line(from, format!("{by} will go: {e}."));
                } else {
                    self.line(from, format!("{who} will not go after all: {e}."));
                }
            }
            Msg::Bye => {
                self.phase = if from == Side::Theirs { "left".into() } else { "closed".into() };
                self.note = Some(if from == Side::Theirs { format!("{} left the table.", self.peer) } else { "You left the table.".into() });
            }
            _ => {}
        }
        self.status = self.status_now();
    }

    /// Every line handed over.
    pub fn complete(&self) -> bool {
        self.agreed.is_some() && self.ours.iter().chain(self.theirs.iter()).all(|p| p.handed_on.is_some())
    }

    fn status_now(&self) -> String {
        if self.cancelled.is_some() {
            "cancelled"
        } else if self.complete() {
            "completed"
        } else if self.agreed.is_some() {
            "agreed"
        } else if let Some(p) = &self.proposal {
            if p.by_side == "ours" { "proposed_by_you" } else { "proposed_by_them" }
        } else if self.countered {
            "countered"
        } else {
            "draft"
        }
        .into()
    }
}

fn other(s: Side) -> Side {
    match s {
        Side::Ours => Side::Theirs,
        Side::Theirs => Side::Ours,
    }
}

/// The frozen record: the lines by who gives them, with household IDs, not "ours" and "theirs".
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Record {
    pub households: [String; 2],
    pub lines: Vec<RecordLine>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct RecordLine {
    pub giver: String,
    pub item: TableItem,
}

pub fn record_of(me: &str, peer: &str, ours: &[Placed], theirs: &[Placed]) -> Record {
    let mut hh = [me.to_string(), peer.to_string()];
    hh.sort();
    let mut lines: Vec<RecordLine> = ours
        .iter()
        .map(|p| RecordLine { giver: me.into(), item: p.item.clone() })
        .chain(theirs.iter().map(|p| RecordLine { giver: peer.into(), item: p.item.clone() }))
        .map(|mut l| {
            // Who placed it and whether it was prepared are not part of what was agreed.
            l.item.prepared = false;
            l.item.requested = false;
            l
        })
        .collect();
    lines.sort_by(|a, b| a.item.id.cmp(&b.item.id));
    Record { households: hh, lines }
}

pub fn digest_of(me: &str, peer: &str, ours: &[Placed], theirs: &[Placed]) -> String {
    let r = record_of(me, peer, ours, theirs);
    let mut h = Sha256::new();
    h.update(b"adjuvandum/v1/table");
    h.update(serde_json::to_vec(&r).expect("json"));
    data_encoding::HEXLOWER.encode(&h.finalize())
}

/// "482 913": the number both screens show when the exchange is agreed.
pub fn number_of(digest: &str) -> String {
    let d = data_encoding::HEXLOWER.decode(digest.as_bytes()).unwrap_or_default();
    let n = if d.len() >= 4 { u32::from_be_bytes(d[..4].try_into().unwrap()) % 1_000_000 } else { 0 };
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Check what this household lays down before it goes out.
pub fn check_item(item: &TableItem) -> Result<TableItem, String> {
    if !KINDS.iter().any(|(k, _)| *k == item.kind) {
        return Err(format!("Unknown kind of item: {}", item.kind));
    }
    let what = item.what.trim();
    if what.is_empty() {
        return Err("Write a few words saying what it is.".into());
    }
    if item.quantity.is_some_and(|q| !(q > 0.0)) {
        return Err(format!("How many {what}? Give a number above zero, or leave it empty."));
    }
    if let Some(d) = &item.due {
        crate::inventory::parse_date(d).map_err(|_| format!("The date for {what} is not a date."))?;
    }
    if item.kind == "loan" && item.due.is_none() {
        return Err(format!("When should {what} come back? A loan needs a date due back."));
    }
    Ok(TableItem { id: if item.id.is_empty() { new_id() } else { item.id.clone() }, what: what.to_string(), ..item.clone() })
}

/// Our answer to one of their items, with the rule for who may say yes.
pub fn reply(conn: &Connection, item: &TableItem, answer: &str, agreed: &[String], today: &str) -> Result<Reply, String> {
    if !ANSWERS.contains(&answer) {
        return Err("Answer yes, no, or let's talk it over.".into());
    }
    let d = decide::deciders(conn, today).map_err(|e| e.to_string())?;
    let names: Vec<String> = d.people.iter().filter(|p| agreed.contains(&p.id)).map(|p| p.name.clone()).collect();
    if names.is_empty() {
        return Err(tick_first(&d));
    }
    let all = names.len() == d.people.len();
    // Only yes binds the household; no and let's talk can come from either head.
    let waiting = answer == "yes" && is_big(item, today) && !all;
    Ok(Reply { answer: answer.into(), by: names.join(" and "), waiting })
}

/// The names of the heads ticked at the table (who divides or chooses).
pub fn ticked(conn: &Connection, agreed: &[String], today: &str) -> Result<String, String> {
    let d = decide::deciders(conn, today).map_err(|e| e.to_string())?;
    let names: Vec<String> = d.people.iter().filter(|p| agreed.contains(&p.id)).map(|p| p.name.clone()).collect();
    if names.is_empty() {
        return Err(tick_first(&d));
    }
    Ok(names.join(" and "))
}

/// Check a division before it goes out.
pub fn check_division(what: &str, shares: &[String], divider_holds: bool, by: String) -> Result<Division, String> {
    let what = what.trim();
    if what.is_empty() {
        return Err("Write a few words saying what is being divided.".into());
    }
    let [a, b] = shares else { return Err("Divide it into two shares.".into()) };
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() || b.is_empty() {
        return Err("Write what is in each share.".into());
    }
    if a.eq_ignore_ascii_case(b) {
        return Err("Write the two shares differently, so the choice is clear (for example, \"left half\" and \"right half\").".into());
    }
    Ok(Division { id: new_id(), what: what.into(), shares: [a.into(), b.into()], divided_by: "ours".into(), by, divider_holds, chosen: None, chosen_by: None })
}

fn tick_first(d: &decide::Deciders) -> String {
    if d.people.len() == 2 {
        format!("Tick your name first: {} or {}.", d.people[0].name, d.people[1].name)
    } else {
        format!("{} needs to tick their name first.", d.people.first().map(|p| p.name.as_str()).unwrap_or("A head of the household"))
    }
}

/// A big item (decided 2026-11-29): anything not prepared beforehand, and any loan longer than 30 days.
pub fn is_big(item: &TableItem, today: &str) -> bool {
    if !item.prepared {
        return true;
    }
    if item.kind == "loan" {
        if let (Ok(t), Some(Ok(d))) = (crate::inventory::parse_date(today), item.due.as_deref().map(crate::inventory::parse_date)) {
            return (d - t).whole_days() > LONG_LOAN_DAYS;
        }
    }
    false
}

/// Who may propose or accept the whole table: one head, unless something on it is big.
pub fn approve(conn: &Connection, view: &TableView, agreed: &[String], today: &str) -> Result<String, String> {
    let d = decide::deciders(conn, today).map_err(|e| e.to_string())?;
    let big: Vec<&str> = view.ours.iter().chain(view.theirs.iter()).filter(|p| is_big(&p.item, today)).map(|p| p.item.what.as_str()).collect();
    if !big.is_empty() {
        return decide::check(conn, today, agreed).map_err(|e| format!("{} Something on the table is new or a long loan ({}), so every head agrees.", e, big.join(", ")));
    }
    let names: Vec<String> = d.people.iter().filter(|p| agreed.contains(&p.id)).map(|p| p.name.clone()).collect();
    if names.is_empty() {
        return Err(tick_first(&d));
    }
    Ok(names.join(" and "))
}

/// What only this household knows about one of its lines: never sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Private {
    pub product_id: Option<String>,
    pub floor_reason: Option<String>,
}

/// Between the screen and the open connection.
pub enum Input {
    /// From this household's screen.
    Ui(Msg),
    /// From the other computer: a sealed message, or a sign of life.
    Peer(String),
    Alive,
    /// The connection ended.
    Gone(String),
}

/// One table, while its window is open.
pub struct Table {
    pub peer_id: String,
    pub view: Mutex<TableView>,
    /// Our lines' inventory items and floor reasons, by line id.
    pub private: Mutex<HashMap<String, Private>>,
    /// Their signed proposal or acceptance, exactly as it arrived (kept with the record).
    pub their_seal: Mutex<Option<String>>,
    tx: Sender<Input>,
    rx: Mutex<Option<Receiver<Input>>>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Table({})", self.peer_id)
    }
}

impl Table {
    pub fn new(me_id: &str, peer_id: &str, peer: &str) -> Table {
        let (tx, rx) = channel();
        Table {
            peer_id: peer_id.into(),
            view: Mutex::new(TableView::new(me_id, peer_id, peer)),
            private: Mutex::new(HashMap::new()),
            their_seal: Mutex::new(None),
            tx,
            rx: Mutex::new(Some(rx)),
        }
    }
    pub fn view(&self) -> TableView {
        self.view.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn seated(&self) -> bool {
        self.view().phase == "seated"
    }
    /// Send something from the screen. Refused unless both are seated.
    pub fn send(&self, m: Msg) -> Result<(), String> {
        if !self.seated() {
            return Err(match self.view().phase.as_str() {
                "looking" => "They are not at the table yet.".to_string(),
                _ => "The table is closed.".to_string(),
            });
        }
        self.tx.send(Input::Ui(m)).map_err(|_| "The table is closed.".to_string())
    }
    pub fn private_of(&self, id: &str) -> Private {
        self.private.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned().unwrap_or_default()
    }
    pub fn set_private(&self, id: &str, p: Private) {
        self.private.lock().unwrap_or_else(|e| e.into_inner()).insert(id.into(), p);
    }
    pub(super) fn sender(&self) -> Sender<Input> {
        self.tx.clone()
    }
    pub(super) fn take_receiver(&self) -> Option<Receiver<Input>> {
        self.rx.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
    pub fn set(&self, f: impl FnOnce(&mut TableView)) -> TableView {
        let mut v = self.view.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut v);
        v.clone()
    }
}

/// Seal one message for the other household. The number counts up within this sitting.
pub fn seal_msg(conn: &Connection, peer: &str, n: i64, m: &Msg) -> Result<String, String> {
    let me = super::identity::require_me(conn).map_err(|e| e.to_string())?;
    let to_box: Vec<u8> = conn
        .query_row("SELECT box_pk FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [peer], |r| r.get(0))
        .map_err(|_| "That household is not paired, or was revoked.".to_string())?;
    let to_box: [u8; 32] = to_box.try_into().map_err(|_| "That pairing is damaged; pair again.".to_string())?;
    let plain = serde_json::to_vec(m).expect("json");
    Ok(seal::seal(&me.keys, &me.household_id, peer, &to_box, n, &now_iso(), &plain).map_err(|e| e.to_string())?.to_text())
}

/// Open one message from the other household; refuse anything out of order or not from them.
pub fn open_msg(conn: &Connection, peer: &str, last: i64, text: &str) -> Result<(i64, Msg), String> {
    let me = super::identity::require_me(conn).map_err(|e| e.to_string())?;
    let p = seal::Package::parse(text).map_err(|_| "A message at the table was altered or damaged on the way. It was refused.".to_string())?;
    if p.from != peer {
        return Err("A message at the table did not come from the household sitting there. It was refused.".into());
    }
    if p.seq <= last {
        return Err("A message at the table came twice or out of order. It was refused.".into());
    }
    let sign: Vec<u8> = conn.query_row("SELECT sign_pk FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [peer], |r| r.get(0)).map_err(|_| "That household is not paired, or was revoked.".to_string())?;
    let sign: [u8; 32] = sign.try_into().map_err(|_| "That pairing is damaged; pair again.".to_string())?;
    let plain = seal::open(&me.keys, &me.household_id, &sign, &p).map_err(|_| "A message at the table was altered or not really from them. It was refused.".to_string())?;
    let m: Msg = serde_json::from_slice(&plain).map_err(|_| "A message at the table could not be read.".to_string())?;
    Ok((p.seq, m))
}

/// Several households at one table (author, 2026-11-30 and 2026-12-01). Every computer connects to
/// every other (a full mesh): each pair has its own sealed, signed table, record and closing number, so
/// no household sees or relays another pair's business. A Fellowship table seats up to 9 households;
/// a Village meeting more. Only paired households can sit together; others at the meeting are counted.
pub struct Seats {
    pub me_id: String,
    /// "table" (one household), "fellowship" (up to 9) or "village" (a meeting).
    pub kind: String,
    /// Households invited (empty: any paired household that comes to the table).
    pub invited: Vec<String>,
    pub max: usize,
    tables: Mutex<Vec<std::sync::Arc<Table>>>,
    focus: Mutex<Option<String>>,
    /// Households heard at the table that are not paired with this one (Village meeting).
    pub unpaired: Mutex<std::collections::BTreeSet<String>>,
}

impl std::fmt::Debug for Seats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Seats({}, {} at the table)", self.kind, self.all().len())
    }
}

pub const FELLOWSHIP_MAX: usize = 9;
/// A Village meeting: as many as run without lag (to be measured, then set; Bluetooth reaches only a few).
pub const VILLAGE_MAX: usize = 40;

impl Seats {
    pub fn new(me_id: &str, kind: &str, invited: Vec<String>) -> Seats {
        let max = match kind {
            "table" => 1,
            "fellowship" => FELLOWSHIP_MAX - 1,
            _ => VILLAGE_MAX - 1,
        };
        Seats { me_id: me_id.into(), kind: kind.into(), invited, max, tables: Mutex::new(vec![]), focus: Mutex::new(None), unpaired: Mutex::new(Default::default()) }
    }
    pub fn all(&self) -> Vec<std::sync::Arc<Table>> {
        self.tables.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn get(&self, peer: &str) -> Option<std::sync::Arc<Table>> {
        self.all().into_iter().find(|t| t.peer_id == peer)
    }
    /// Open a place for this household (looking until it sits down), within the invitation and the limit.
    pub fn seat(&self, peer: &str, name: &str) -> Result<std::sync::Arc<Table>, String> {
        if let Some(t) = self.get(peer) {
            return Ok(t);
        }
        if !self.invited.is_empty() && !self.invited.iter().any(|i| i == peer) {
            return Err(format!("{name} came to the table, but was not invited to this one."));
        }
        let mut ts = self.tables.lock().unwrap_or_else(|e| e.into_inner());
        if ts.len() >= self.max {
            return Err(format!("{name} came, but the table is full ({} households).", self.max + 1));
        }
        let t = std::sync::Arc::new(Table::new(&self.me_id, peer, name));
        ts.push(t.clone());
        drop(ts);
        let mut f = self.focus.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_none() {
            *f = Some(peer.into());
        }
        Ok(t)
    }
    /// The household the screen is dealing with now: every table command acts on it.
    pub fn focus(&self, peer: &str) -> Result<(), String> {
        if self.get(peer).is_none() {
            return Err("That household is not at the table.".into());
        }
        *self.focus.lock().unwrap_or_else(|e| e.into_inner()) = Some(peer.into());
        Ok(())
    }
    pub fn focused(&self) -> Option<std::sync::Arc<Table>> {
        let f = self.focus.lock().unwrap_or_else(|e| e.into_inner()).clone();
        f.and_then(|p| self.get(&p)).or_else(|| self.all().into_iter().next())
    }
    pub fn remove(&self, peer: &str) {
        self.tables.lock().unwrap_or_else(|e| e.into_inner()).retain(|t| t.peer_id != peer);
    }
    pub fn seated(&self) -> Vec<std::sync::Arc<Table>> {
        self.all().into_iter().filter(|t| t.seated()).collect()
    }
}
