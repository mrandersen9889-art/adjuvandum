//! Phase 9 tests: two households pair and exchange; a tampered package is refused;
//! nothing item-level leaves; shares go stale at 30 days and are removed at 90;
//! both spouses must agree; the Missing status passes the decision on.

use super::*;
use crate::crypto::DbKey;
use crate::household::{relations, save, PersonInput};
use rusqlite::Connection;

const TODAY: &str = "2026-11-25";

struct House {
    _d: tempfile::TempDir,
    c: Connection,
    husband: String,
    wife: String,
}

fn house(name: &str, husband: &str, wife: &str) -> House {
    let d = tempfile::tempdir().unwrap();
    let c = crate::db::open(&d.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&c).unwrap();
    let mk = |n: &str, sex: &str| {
        save(&c, None, &PersonInput { name: n.into(), birth_date: Some("1985-05-01".into()), sex: Some(sex.into()), head_of_household: true, ..Default::default() }, TODAY).unwrap()
    };
    let (h, w) = (mk(husband, "male"), mk(wife, "female"));
    relations::set(&c, &h, &w, Some("husband"), None, false).unwrap();
    identity::create(&c, name, None).unwrap();
    House { _d: d, c, husband: h, wife: w }
}

impl House {
    fn both(&self) -> Vec<String> {
        vec![self.husband.clone(), self.wife.clone()]
    }
    fn card(&self) -> String {
        serde_json::to_string(&identity::card(&self.c).unwrap()).unwrap()
    }
    fn words(&self) -> String {
        identity::view(&self.c).unwrap().unwrap().fingerprint.join(" ")
    }
    fn id(&self) -> String {
        identity::view(&self.c).unwrap().unwrap().household_id
    }
}

/// For other modules' tests (nearby): a household as (folder, connection, both deciders).
pub(super) fn house_pub(name: &str, husband: &str, wife: &str) -> (tempfile::TempDir, Connection, Vec<String>) {
    let h = house(name, husband, wife);
    let both = h.both();
    (h._d, h.c, both)
}

pub(super) fn paired_pub() -> ((tempfile::TempDir, Connection, Vec<String>), (tempfile::TempDir, Connection, Vec<String>)) {
    let (a, b) = paired();
    let (ab, bb) = (a.both(), b.both());
    ((a._d, a.c, ab), (b._d, b.c, bb))
}

/// Three households, each paired with the other two (seats at one table, 2026-12-01).
#[allow(clippy::type_complexity)]
pub(super) fn three_pub() -> Vec<(tempfile::TempDir, Connection, Vec<String>)> {
    let hs = [house("Smith, Elm St.", "John", "Mary"), house("Jones, Oak Ave.", "Tom", "Ann"), house("Brown, Pine Rd.", "Paul", "Ruth")];
    for i in 0..3 {
        for j in 0..3 {
            if i != j {
                peers::pair(&hs[i].c, &hs[j].card(), &hs[j].words(), &hs[i].both(), TODAY).unwrap();
            }
        }
    }
    hs.into_iter().map(|h| { let b = h.both(); (h._d, h.c, b) }).collect()
}

/// Pair both ways, as two households would in person.
fn paired() -> (House, House) {
    let (a, b) = (house("Smith, Elm St.", "John", "Mary"), house("Jones, Oak Ave.", "Tom", "Ann"));
    peers::pair(&a.c, &b.card(), &b.words(), &a.both(), TODAY).unwrap();
    peers::pair(&b.c, &a.card(), &a.words(), &b.both(), TODAY).unwrap();
    (a, b)
}

#[test]
fn identity_is_stable_and_six_words_long() {
    let a = house("Smith", "John", "Mary");
    let v = identity::view(&a.c).unwrap().unwrap();
    assert_eq!(v.fingerprint.len(), 6);
    assert_eq!(v.household_id.len(), 14, "XXXX-XXXX-XXXX");
    assert_eq!(identity::view(&a.c).unwrap().unwrap(), v, "the same every time");
    assert!(identity::create(&a.c, "Again", None).is_err(), "made once");
}

#[test]
fn pairing_needs_the_right_six_words_and_both_spouses() {
    let (a, b) = (house("Smith", "John", "Mary"), house("Jones", "Tom", "Ann"));
    let wrong = "acid acorn acre acts afar affix";
    assert!(peers::pair(&a.c, &b.card(), wrong, &a.both(), TODAY).unwrap_err().to_string().contains("do not match"));
    let e = peers::pair(&a.c, &b.card(), &b.words(), &[a.husband.clone()], TODAY).unwrap_err().to_string();
    assert!(e.contains("Both John and Mary"), "{e}");
    // Typed in capitals with commas: still the same words.
    let shouted = b.words().to_uppercase().replace(' ', ", ");
    let p = peers::pair(&a.c, &b.card(), &shouted, &a.both(), TODAY).unwrap();
    assert_eq!(p.level, "community");
    assert!(peers::pair(&a.c, &a.card(), &a.words(), &a.both(), TODAY).is_err(), "not with itself");
    // A card altered after signing is refused.
    let mut card: identity::Card = serde_json::from_str(&b.card()).unwrap();
    card.name = "Someone Else".into();
    assert!(peers::pair(&a.c, &serde_json::to_string(&card).unwrap(), &b.words(), &a.both(), TODAY).unwrap_err().to_string().contains("altered"));
}

#[test]
fn a_missing_spouse_passes_the_decision_to_the_other() {
    let a = house("Smith", "John", "Mary");
    assert_eq!(decide::deciders(&a.c, TODAY).unwrap().people.len(), 2);
    decide::set_missing(&a.c, &a.husband, Some("2026-11-20")).unwrap();
    let d = decide::deciders(&a.c, TODAY).unwrap();
    assert_eq!(d.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Mary"]);
    assert!(d.why.contains("John is missing"), "{}", d.why);
    assert!(decide::check(&a.c, TODAY, &[a.wife.clone()]).is_ok());
    decide::set_missing(&a.c, &a.husband, None).unwrap();
    assert!(decide::check(&a.c, TODAY, &[a.wife.clone()]).is_err(), "found again: both agree once more");
}

#[test]
fn nothing_is_shared_until_turned_on_and_the_exchange_round_trips() {
    let (a, b) = paired();
    let dir = tempfile::tempdir().unwrap();
    // Nothing on: nothing written.
    let s = courier::send(&a.c, dir.path(), TODAY).unwrap();
    assert!(s.written.is_empty());
    assert_eq!(s.nothing_shared, ["Jones, Oak Ave."]);
    peers::set_shares(&a.c, &b.id(), &["coverage".into(), "needs".into(), "skills".into()], &[], &a.both(), TODAY).unwrap();
    assert_eq!(courier::send(&a.c, dir.path(), TODAY).unwrap().written, ["Jones, Oak Ave."]);
    // A third household's stick reader finds nothing for itself.
    let c3 = house("Brown", "Al", "Bea");
    let r3 = courier::receive(&c3.c, dir.path(), TODAY).unwrap();
    assert_eq!((r3.accepted.len(), r3.for_others), (0, 1));
    // Jones receives it; the delivered file is taken off the stick.
    let r = courier::receive(&b.c, dir.path(), TODAY).unwrap();
    assert_eq!(r.accepted, ["Smith, Elm St."]);
    assert_eq!(std::fs::read_dir(dir.path().join(courier::FOLDER)).unwrap().count(), 0);
    let got = peers::get(&b.c, &a.id(), TODAY).unwrap().received.unwrap();
    assert!(got.share.coverage.is_some() && got.share.needs.is_some());
    assert!(got.share.offers.is_none() && got.share.town.is_none() && got.share.employability.is_none(), "only what was turned on");
}

#[test]
fn a_tampered_or_replayed_package_is_refused() {
    let (a, b) = paired();
    peers::set_shares(&a.c, &b.id(), &["coverage".into()], &[], &a.both(), TODAY).unwrap();
    let p = courier::package_for(&a.c, &b.id(), TODAY).unwrap();
    // Flip one character of the sealed contents.
    let mut bad = p.clone();
    let mut ct = bad.ct.into_bytes();
    ct[10] = if ct[10] == b'A' { b'B' } else { b'A' };
    bad.ct = String::from_utf8(ct).unwrap();
    assert!(courier::accept(&b.c, &bad.to_text(), TODAY).unwrap_err().contains("altered"));
    // Changing who it is addressed to breaks the signature too.
    let mut moved = p.clone();
    moved.seq += 100;
    assert!(courier::accept(&b.c, &moved.to_text(), TODAY).unwrap_err().contains("altered"));
    assert_eq!(courier::accept(&b.c, &p.to_text(), TODAY).unwrap(), "Smith, Elm St.");
    assert!(courier::accept(&b.c, &p.to_text(), TODAY).unwrap_err().contains("already received"), "a copy sent again is refused");
    // From a household never paired: refused with its claimed ID.
    let c3 = house("Brown", "Al", "Bea");
    peers::pair(&c3.c, &b.card(), &b.words(), &c3.both(), TODAY).unwrap();
    peers::set_shares(&c3.c, &b.id(), &["coverage".into()], &[], &c3.both(), TODAY).unwrap();
    let from3 = courier::package_for(&c3.c, &b.id(), TODAY).unwrap();
    assert!(courier::accept(&b.c, &from3.to_text(), TODAY).unwrap_err().contains("not paired with"));
}

#[test]
fn no_item_details_or_locations_ever_leave() {
    let (a, b) = paired();
    let all: Vec<String> = share::CATEGORIES.iter().filter(|(k, _)| *k != "town").map(|(k, _)| k.to_string()).collect();
    peers::set_shares(&a.c, &b.id(), &all, &[], &a.both(), TODAY).unwrap();
    // A product stored in a named place.
    let cat: String = a.c.query_row("SELECT id FROM category WHERE code = 1", [], |r| r.get(0)).unwrap();
    a.c.execute(
        "INSERT INTO product (id, category_id, name, unit, created_at, modified_at) VALUES ('p1', ?1, 'Secret Brand Beans', 'can', '2026-01-01', '2026-01-01')",
        [&cat],
    )
    .unwrap();
    let text = serde_json::to_string(&share::build(&a.c, &b.id(), TODAY, "2026-11-25T00:00:00Z").unwrap()).unwrap();
    assert!(!text.contains("Secret Brand Beans"));
    assert!(!text.to_lowercase().contains("basement") && !text.contains("quantity"));
    // The town is refused outside a cooperation.
    assert!(peers::set_shares(&a.c, &b.id(), &["town".into()], &[], &a.both(), TODAY).is_err());
}

#[test]
fn shares_go_stale_at_30_days_and_are_removed_at_90() {
    let (a, b) = paired();
    peers::set_shares(&a.c, &b.id(), &["coverage".into()], &[], &a.both(), TODAY).unwrap();
    let p = courier::package_for(&a.c, &b.id(), TODAY).unwrap();
    courier::accept(&b.c, &p.to_text(), TODAY).unwrap();
    let r = |day: &str| peers::get(&b.c, &a.id(), day).unwrap().received;
    assert!(!r("2026-12-20").unwrap().stale);
    assert!(r("2026-12-26").unwrap().stale, "31 days old");
    peers::list(&b.c, "2027-02-24").unwrap();
    assert!(r("2027-02-24").is_none(), "removed after 90 days");
}

#[test]
fn cooperation_needs_trust_and_is_checked_twice_a_year() {
    let (a, b) = paired();
    let v = peers::set_level(&a.c, &b.id(), "cooperation", &a.both(), TODAY).unwrap();
    assert_eq!(v.level, "cooperation");
    assert!(!v.advice.ready, "help both ways and practice are advised, not required");
    assert!(v.advice.notes.iter().any(|n| n.contains("own family")));
    assert!(!peers::get(&a.c, &b.id(), "2027-05-20").unwrap().close_due);
    assert!(peers::get(&a.c, &b.id(), "2027-05-30").unwrap().close_due, "half a year later: still close?");
    peers::close_check(&a.c, &b.id(), true, &a.both(), "2027-05-30").unwrap();
    assert!(!peers::get(&a.c, &b.id(), "2027-05-30").unwrap().close_due);
    // A year without reconfirming: unsure, and no moving up until reconfirmed.
    let late = "2027-12-01";
    peers::set_level(&a.c, &b.id(), "community", &a.both(), late).unwrap();
    assert_eq!(peers::get(&a.c, &b.id(), late).unwrap().trust, "unsure");
    assert!(peers::set_level(&a.c, &b.id(), "cooperation", &a.both(), late).unwrap_err().to_string().contains("Reconfirm"));
    peers::reconfirm(&a.c, &b.id(), late).unwrap();
    assert!(peers::set_level(&a.c, &b.id(), "cooperation", &a.both(), late).is_ok());
}

#[test]
fn the_aid_ledger_is_seen_by_both_and_only_the_writer_changes_it() {
    let (a, b) = paired();
    let loan = ledger::add(&a.c, &ledger::AidInput {
        peer_id: b.id(),
        direction: "given".into(),
        kind: "loan".into(),
        what: "Generator".into(),
        on_date: "2026-11-20".into(),
        return_due: Some("2026-11-24".into()),
        ..Default::default()
    })
    .unwrap();
    peers::set_shares(&a.c, &b.id(), &["ledger".into()], &[], &a.both(), TODAY).unwrap();
    courier::accept(&b.c, &courier::package_for(&a.c, &b.id(), TODAY).unwrap().to_text(), TODAY).unwrap();
    let theirs = ledger::list(&b.c, None, TODAY).unwrap();
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0].direction, "received", "seen from Jones's side");
    assert!(!theirs[0].ours && theirs[0].overdue);
    assert!(ledger::returned(&b.c, &loan, TODAY).is_err(), "only the writer marks it returned");
    ledger::returned(&a.c, &loan, TODAY).unwrap();
    assert!(!ledger::list(&a.c, None, TODAY).unwrap()[0].overdue);
}

#[test]
fn revoking_stops_sharing_at_once_and_one_decider_may_do_it() {
    let (a, b) = paired();
    peers::set_shares(&a.c, &b.id(), &["coverage".into()], &[], &a.both(), TODAY).unwrap();
    let v = peers::revoke(&a.c, &b.id(), &a.wife, TODAY).unwrap();
    assert!(v.revoked_on.is_some() && v.shares.is_empty());
    let dir = tempfile::tempdir().unwrap();
    assert!(courier::send(&a.c, dir.path(), TODAY).unwrap().written.is_empty());
    // A package from a revoked household is refused.
    peers::set_shares(&b.c, &a.id(), &["coverage".into()], &[], &b.both(), TODAY).unwrap();
    let p = courier::package_for(&b.c, &a.id(), TODAY).unwrap();
    assert!(courier::accept(&a.c, &p.to_text(), TODAY).unwrap_err().contains("revoked"));
}

#[test]
fn the_household_key_file_restores_the_same_household() {
    let a = house("Smith", "John", "Mary");
    let rec = crate::crypto::new_recovery_key().unwrap();
    let file = identity::key_file(&a.c, &rec).unwrap();
    let fresh = house("Placeholder", "X", "Y");
    // A different install with its own identity but no pairings may take the restored one.
    assert!(identity::restore_key(&fresh.c, &file, "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HHHH").is_err(), "wrong recovery key");
    let v = identity::restore_key(&fresh.c, &file, &rec.to_lowercase()).unwrap();
    assert_eq!(v.household_id, a.id());
    assert_eq!(v.fingerprint, identity::view(&a.c).unwrap().unwrap().fingerprint);
}

#[test]
fn person_tags_tell_apart_people_of_the_same_name() {
    let (t1, t2) = (share::person_tag("a"), share::person_tag("b"));
    assert_eq!(t1.len(), 4);
    assert_ne!(t1, t2);
    assert_eq!(share::person_tag("a"), t1, "stable");
}

#[test]
fn the_attention_list_names_overdue_loans_and_stale_shares() {
    let (a, b) = paired();
    ledger::add(&a.c, &ledger::AidInput {
        peer_id: b.id(),
        direction: "given".into(),
        kind: "loan".into(),
        what: "ladder".into(),
        on_date: "2026-11-01".into(),
        return_due: Some("2026-11-10".into()),
        ..Default::default()
    })
    .unwrap();
    let at = crate::attention::attention(&a.c, TODAY).unwrap();
    assert!(at.caution.iter().any(|x| x.kind == "community" && x.title == "Jones, Oak Ave. has our ladder"), "{:?}", at.caution);
    peers::set_shares(&b.c, &a.id(), &["coverage".into()], &[], &b.both(), TODAY).unwrap();
    courier::accept(&a.c, &courier::package_for(&b.c, &a.id(), TODAY).unwrap().to_text(), TODAY).unwrap();
    let later = crate::attention::attention(&a.c, "2027-01-05").unwrap();
    assert!(later.caution.iter().any(|x| x.title == "Swap news with Jones, Oak Ave. again"));
}

#[test]
fn the_stick_keeps_only_the_newest_package_and_clears_old_copies() {
    let (a, b) = paired();
    peers::set_shares(&a.c, &b.id(), &["coverage".into()], &[], &a.both(), TODAY).unwrap();
    let dir = tempfile::tempdir().unwrap();
    // A copy saved by hand to the stick's top folder earlier, then two sends.
    std::fs::write(dir.path().join("To Jones.adjx"), courier::package_for(&a.c, &b.id(), TODAY).unwrap().to_text()).unwrap();
    courier::send(&a.c, dir.path(), TODAY).unwrap();
    courier::send(&a.c, dir.path(), TODAY).unwrap();
    assert_eq!(walk(dir.path()).iter().filter(|f| f.ends_with(".adjx")).count(), 1, "only the newest package from us to Jones");
    // Smith reads the stick: its own package is waiting for Jones, not counted as someone else's.
    let r = courier::receive(&a.c, dir.path(), TODAY).unwrap();
    assert_eq!((r.waiting.clone(), r.for_others), (vec!["Jones, Oak Ave.".to_string()], 0));
    // Jones receives it; a stale copy left behind later is cleared quietly, not refused.
    let p = courier::package_for(&a.c, &b.id(), TODAY).unwrap();
    std::fs::write(dir.path().join("old.adjx"), p.to_text()).unwrap();
    courier::accept(&b.c, &p.to_text(), TODAY).unwrap();
    let r = courier::receive(&b.c, dir.path(), TODAY).unwrap();
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    // Both the hand-left copy and the earlier package from the send are older than what Jones has.
    assert_eq!(r.cleared, 2);
    assert!(!dir.path().join("old.adjx").exists());
}

fn walk(d: &std::path::Path) -> Vec<String> {
    let mut v = vec![];
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(walk(&p));
        } else {
            v.push(p.display().to_string());
        }
    }
    v
}

#[test]
fn swap_news_works_whoever_goes_first() {
    let (a, b) = paired();
    for (h, other) in [(&a, b.id()), (&b, a.id())] {
        peers::set_shares(&h.c, &other, &["coverage".into(), "ledger".into()], &[], &h.both(), TODAY).unwrap();
    }
    let (fa, fb, stick) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Jones goes first this time: nothing waiting, leaves news for Smith.
    let r1 = courier::swap(&b.c, fb.path(), Some(stick.path()), TODAY).unwrap();
    assert!(r1.received.is_empty());
    assert_eq!(r1.left, ["Smith, Elm St."]);
    // Smith: gets Jones's news and leaves its own.
    let r2 = courier::swap(&a.c, fa.path(), Some(stick.path()), TODAY).unwrap();
    assert_eq!(r2.received, ["Jones, Oak Ave."]);
    assert_eq!(r2.left, ["Jones, Oak Ave."]);
    // Jones again: gets Smith's news. No refusals anywhere.
    let r3 = courier::swap(&b.c, fb.path(), Some(stick.path()), TODAY).unwrap();
    assert_eq!(r3.received, ["Smith, Elm St."]);
    assert!(r1.refused.is_empty() && r2.refused.is_empty() && r3.refused.is_empty());
    // The same package went to Smith's sharing folder too: it stays there for any other way out.
    assert_eq!(walk(fa.path()).iter().filter(|f| f.ends_with(".adjx")).count(), 1);
}

#[test]
fn meeting_finds_the_other_households_card_on_the_stick() {
    let (a, b) = (house("Smith, Elm St.", "John", "Mary"), house("Jones, Oak Ave.", "Tom", "Ann"));
    let stick = tempfile::tempdir().unwrap();
    courier::put_card(&a.c, stick.path()).unwrap();
    assert!(courier::cards_in(&a.c, stick.path(), false).unwrap().is_empty(), "never our own card");
    courier::put_card(&b.c, stick.path()).unwrap();
    let found = courier::cards_in(&a.c, stick.path(), false).unwrap();
    assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Jones, Oak Ave."]);
    assert!(!found[0].paired);
    assert_eq!(walk(stick.path()).iter().filter(|f| f.ends_with(".adjcard")).count(), 2, "a stick keeps both cards");
    // Pairing reads the card kept in the database, not a file.
    let text = courier::card_text(&a.c, &found[0].path).unwrap();
    peers::pair(&a.c, &text, &b.words(), &a.both(), TODAY).unwrap();
    assert!(courier::kept_cards(&a.c).unwrap()[0].paired);
}

/// Review finding 6: a card received into this computer's folder moves into the encrypted
/// database, and the plain file is deleted; our own card stays readable until pairing.
#[test]
fn received_cards_are_kept_encrypted_and_the_plain_file_is_deleted() {
    let (a, b) = (house("Smith, Elm St.", "John", "Mary"), house("Jones, Oak Ave.", "Tom", "Ann"));
    let folder = tempfile::tempdir().unwrap();
    courier::put_card(&a.c, folder.path()).unwrap();
    courier::put_card(&b.c, folder.path()).unwrap();
    let found = courier::cards_in(&a.c, folder.path(), true).unwrap();
    assert_eq!(found.len(), 1);
    let left = walk(folder.path());
    assert_eq!(left.iter().filter(|f| f.ends_with(".adjcard")).count(), 1, "only our own card is left");
    assert!(left.iter().any(|f| f.contains("Smith")));
    assert_eq!(courier::kept_cards(&a.c).unwrap().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Jones, Oak Ave."]);
    // A card that is not one, or our own, is refused.
    assert!(courier::keep_card(&a.c, "not a card").is_err());
    let ours = serde_json::to_string(&crate::community::identity::card(&a.c).unwrap()).unwrap();
    assert!(courier::keep_card(&a.c, &ours).is_err());
    assert!(courier::card_text(&a.c, "/somewhere/x.adjcard").is_err(), "pairing never reads a file path");
}

#[test]
fn a_loaned_item_shows_on_loan_and_the_borrower_marks_it_arrived() {
    let (a, b) = paired();
    let cat: String = a.c.query_row("SELECT id FROM category WHERE code = 8", [], |r| r.get(0)).unwrap();
    a.c.execute("INSERT INTO product (id, category_id, name, unit, created_at, modified_at) VALUES ('hammer', ?1, 'Claw hammer', 'each', '2026-01-01', '2026-01-01')", [&cat]).unwrap();
    a.c.execute("INSERT INTO lot (id, product_id, quantity, acquired_on, created_at, modified_at) VALUES ('h1', 'hammer', 2, '2026-01-01', '2026-01-01', '2026-01-01')", []).unwrap();
    let on_hand = || -> f64 { a.c.query_row("SELECT SUM(on_hand) FROM lot_on_hand WHERE product_id = 'hammer'", [], |r| r.get(0)).unwrap() };
    let id = ledger::add(&a.c, &ledger::AidInput {
        peer_id: b.id(),
        direction: "given".into(),
        kind: "loan".into(),
        product_id: Some("hammer".into()),
        on_date: TODAY.into(),
        return_due: Some("2026-12-05".into()),
        ..Default::default()
    })
    .unwrap();
    // Out of our hands, out of the count: 2 owned, 1 lent, 1 counted.
    assert_eq!(on_hand(), 1.0);
    let used: i64 = a.c.query_row("SELECT COUNT(*) FROM stock_reduction WHERE reason = 'used'", [], |r| r.get(0)).unwrap();
    assert_eq!(used, 0, "lending is not use");
    let out = ledger::loans_for(&a.c, "hammer", TODAY).unwrap();
    assert_eq!((out.len(), out[0].peer.as_str()), (1, "Jones, Oak Ave."));
    assert_eq!(ledger::loans_out(&a.c).unwrap().get("hammer").unwrap(), &["1 to Jones, Oak Ave."], "marked on the Inventory list");
    for (h, other) in [(&a, b.id()), (&b, a.id())] {
        peers::set_shares(&h.c, &other, &["ledger".into()], &[], &h.both(), TODAY).unwrap();
    }
    courier::accept(&b.c, &courier::package_for(&a.c, &b.id(), TODAY).unwrap().to_text(), TODAY).unwrap();
    let theirs = &ledger::list(&b.c, None, TODAY).unwrap()[0];
    assert_eq!(theirs.what, "Claw hammer");
    assert!(theirs.product_id.is_none(), "the borrower never learns which inventory record it is");
    assert!(ledger::arrived(&a.c, &id, TODAY).is_err(), "the lender doesn't mark it arrived");
    ledger::arrived(&b.c, &id, TODAY).unwrap();
    courier::accept(&a.c, &courier::package_for(&b.c, &a.id(), TODAY).unwrap().to_text(), TODAY).unwrap();
    assert_eq!(ledger::loans_for(&a.c, "hammer", TODAY).unwrap()[0].arrived_on.as_deref(), Some(TODAY));
    ledger::returned(&a.c, &id, "2026-12-01").unwrap();
    assert!(ledger::loans_for(&a.c, "hammer", TODAY).unwrap().is_empty(), "back home");
    assert_eq!(on_hand(), 2.0, "back in the count, in the same lot");
    // A gift from the inventory leaves for good; removing a mistaken entry puts it back.
    let gift = ledger::add(&a.c, &ledger::AidInput {
        peer_id: b.id(), direction: "given".into(), kind: "gift".into(), product_id: Some("hammer".into()), quantity: Some(2.0), on_date: TODAY.into(), ..Default::default()
    })
    .unwrap();
    assert_eq!(on_hand(), 0.0);
    assert!(ledger::add(&a.c, &ledger::AidInput {
        peer_id: b.id(), direction: "given".into(), kind: "loan".into(), product_id: Some("hammer".into()), on_date: TODAY.into(), ..Default::default()
    })
    .is_err(), "can't lend what isn't here");
    ledger::remove(&a.c, &gift).unwrap();
    assert_eq!(on_hand(), 2.0);
}

#[test]
fn every_pairing_word_is_one_unbroken_word() {
    // "yo-yo" is shown as "yoyo"; typed either way it matches.
    assert_eq!(identity::normalize_words("Yo-Yo acid, ACORN acre. acts afar"), ["yoyo", "acid", "acorn", "acre", "acts", "afar"]);
}

// ------------------------------------------------------------------ stage 2: requests

fn swap(from: &House, to: &House) {
    courier::accept(&to.c, &courier::package_for(&from.c, &to.id(), TODAY).unwrap().to_text(), TODAY).unwrap();
}

fn need(h: &House, to: &[String], relay_ok: bool) -> String {
    requests::post(
        &h.c,
        &requests::PostInput { kind: "need".into(), lifeline: Some("food_water_shelter".into()), what: "Water for 4 people, 3 days".into(), urgent: true, relay_ok, to: to.to_vec(), ..Default::default() },
        &h.both(),
        TODAY,
    )
    .unwrap()
}

#[test]
fn a_need_reaches_the_chosen_household_and_the_match_shows_on_both_sides() {
    let (a, b) = paired();
    let id = need(&a, &[b.id()], false);
    // Nothing else is shared, yet the request travels to the household it was posted to.
    swap(&a, &b);
    let inc = requests::incoming(&b.c, TODAY).unwrap();
    assert_eq!(inc.len(), 1);
    assert_eq!(inc[0].notice.what, "Water for 4 people, 3 days");
    assert!(inc[0].open && inc[0].poster_paired && inc[0].notice.via.is_none());
    assert_eq!(requests::urgent_needs(&b.c, TODAY).unwrap().len(), 1, "an urgent need shows in the ! window");
    requests::answer(&b.c, &id, Some("Two cases on the porch"), false, TODAY).unwrap();
    assert!(requests::urgent_needs(&b.c, TODAY).unwrap().is_empty(), "answered: no longer flagged");
    swap(&b, &a);
    let board = requests::board(&a.c, TODAY).unwrap();
    let m = &board.mine[0].matches[0];
    assert_eq!((m.household.as_str(), m.strength, m.trust.as_str()), ("Jones, Oak Ave.", 4, "confirmed"));
    assert!(m.reason.contains("Two cases"));
    // Closed: the others see it closed on the next swap.
    requests::close(&a.c, &id, TODAY).unwrap();
    swap(&a, &b);
    assert!(!requests::incoming(&b.c, TODAY).unwrap()[0].open);
    assert!(requests::answer(&b.c, &id, None, false, TODAY).is_err(), "no answering a closed request");
}

#[test]
fn a_request_needs_both_deciders_and_an_altered_one_is_ignored() {
    let (a, b) = paired();
    let input = requests::PostInput { kind: "offer".into(), what: "Firewood".into(), to: vec![b.id()], ..Default::default() };
    assert!(requests::post(&a.c, &input, &[a.husband.clone()], TODAY).unwrap_err().to_string().contains("agree"));
    requests::post(&a.c, &input, &a.both(), TODAY).unwrap();
    let mut s = share::build(&a.c, &b.id(), TODAY, "2026-11-25T00:00:00Z").unwrap();
    s.requests.as_mut().unwrap()[0].what = "Firewood and a chainsaw".into();
    assert!(!requests::notice_genuine(&s.requests.as_ref().unwrap()[0]), "a changed request fails its signature");
}

#[test]
fn a_group_household_passes_a_request_along_with_the_signature_kept() {
    // Smith and Jones each know the parish household, but not each other.
    let a = house("Smith", "John", "Mary");
    let b = house("Jones", "Tom", "Ann");
    let g = house("St. Joseph's", "Joe", "Rita");
    identity::update(&g.c, "St. Joseph's", Some("St. Joseph Parish")).unwrap();
    for (x, y) in [(&a, &g), (&b, &g)] {
        peers::pair(&x.c, &y.card(), &y.words(), &x.both(), TODAY).unwrap();
        peers::pair(&y.c, &x.card(), &x.words(), &y.both(), TODAY).unwrap();
    }
    let not_ok = need(&a, &[g.id()], false);
    let id = need(&a, &[g.id()], true);
    swap(&a, &g);
    assert!(requests::relay(&g.c, &not_ok, true, TODAY).unwrap_err().to_string().contains("did not allow"));
    requests::relay(&g.c, &id, true, TODAY).unwrap();
    swap(&g, &b);
    let inc = requests::incoming(&b.c, TODAY).unwrap();
    assert_eq!(inc.len(), 1, "only the one Smith allowed to be passed along");
    assert_eq!(inc[0].notice.origin_name, "Smith");
    assert_eq!(inc[0].notice.via.as_deref(), Some("St. Joseph's"));
    assert!(!inc[0].poster_paired);
    // Jones answers; the parish carries the answer back to Smith.
    requests::answer(&b.c, &id, None, false, TODAY).unwrap();
    swap(&b, &g);
    swap(&g, &a);
    let m = &requests::board(&a.c, TODAY).unwrap().mine.into_iter().find(|x| x.notice.id == id).unwrap().matches[0];
    assert_eq!((m.household.as_str(), m.trust.as_str(), m.via.as_deref()), ("Jones", "not paired", Some("St. Joseph's")));
}

// ------------------------------------------------------------------ stage 2: village reports and simulation

#[test]
fn the_village_reports_use_what_each_household_shares() {
    let (a, b) = paired();
    // Alone, the village reports say so and point to pairing.
    let lone = house("Brown", "Al", "Bea");
    let r = crate::reports::build::build(&lone.c, "village_coverage", TODAY).unwrap();
    assert!(r.exceptions[0].contains("No household is paired yet"));
    peers::set_shares(&b.c, &a.id(), &["coverage".into(), "needs".into()], &[], &b.both(), TODAY).unwrap();
    swap(&b, &a);
    let got = peers::get(&a.c, &b.id(), TODAY).unwrap().received.unwrap().share;
    assert_eq!(got.people, Some(2), "the head count travels with coverage, never names");
    let r = crate::reports::build::build(&a.c, "village_coverage", TODAY).unwrap();
    let t = r.sections[0].table.as_ref().unwrap();
    assert_eq!(t.columns[1..3], ["Smith, Elm St.".to_string(), "Jones, Oak Ave.".to_string()]);
    for key in ["village_gaps", "village_fill", "village_solidarity", "village_swot", "village_sim", "village_principles"] {
        let r = crate::reports::build::build(&a.c, key, TODAY).unwrap();
        assert!(!r.how_to_read.is_empty(), "{key}");
    }
    let s = crate::reports::build::build(&a.c, "village_solidarity", TODAY).unwrap();
    assert!(s.sources.iter().any(|x| x.contains("Quadragesimo Anno")));
    assert!(s.sections[0].title.starts_with("Subsidiarity"));
}

#[test]
fn paired_households_are_their_own_nodes_on_the_social_map() {
    let (a, b) = paired();
    let m = crate::people::socialmap::map(&a.c, TODAY).unwrap();
    let n = m.nodes.iter().find(|n| n.kind == "household").expect("Jones on the map");
    assert_eq!((n.name.as_str(), n.circle.as_str(), n.trust.as_deref()), ("Jones, Oak Ave.", "Neighbors", Some("yes")));
    peers::set_level(&a.c, &b.id(), "cooperation", &a.both(), TODAY).unwrap();
    let m = crate::people::socialmap::map(&a.c, TODAY).unwrap();
    let n = m.nodes.iter().find(|n| n.kind == "household").unwrap();
    assert_eq!(n.circle, "Close friends", "the fellowship sits with close friends");
    // Dragged and remembered apart from people; Tidy up puts it back.
    crate::people::socialmap::set_position(&a.c, &n.id, 40.0, -20.0).unwrap();
    let m = crate::people::socialmap::map(&a.c, TODAY).unwrap();
    assert_eq!(m.nodes.iter().find(|n| n.kind == "household").unwrap().x, Some(40.0));
    crate::people::socialmap::tidy(&a.c).unwrap();
    assert!(crate::people::socialmap::map(&a.c, TODAY).unwrap().nodes.iter().find(|n| n.kind == "household").unwrap().x.is_none());
    // Revoked: off the map.
    peers::revoke(&a.c, &b.id(), &a.husband, TODAY).unwrap();
    assert!(!crate::people::socialmap::map(&a.c, TODAY).unwrap().nodes.iter().any(|n| n.kind == "household"));
}

#[test]
fn swap_news_carries_requests_even_with_nothing_else_shared() {
    // Hand-test 2026-11-27: news went only one way when one side had nothing turned on.
    let (a, b) = paired();
    let id = need(&a, &[b.id()], false);
    let dir = tempfile::tempdir().unwrap();
    let r = courier::swap(&a.c, dir.path(), None, TODAY).unwrap();
    assert_eq!(r.left, vec!["Jones, Oak Ave.".to_string()], "the request alone is reason to leave a package");
    courier::swap(&b.c, dir.path(), None, TODAY).unwrap();
    assert_eq!(requests::incoming(&b.c, TODAY).unwrap()[0].notice.id, id);
    // Jones shares nothing, but its answer still travels back.
    requests::answer(&b.c, &id, None, false, TODAY).unwrap();
    let r = courier::swap(&b.c, dir.path(), None, TODAY).unwrap();
    assert_eq!(r.left, vec!["Smith, Elm St.".to_string()]);
    courier::swap(&a.c, dir.path(), None, TODAY).unwrap();
    assert_eq!(requests::board(&a.c, TODAY).unwrap().mine[0].matches[0].strength, 4);
}

fn item(kind: &str, what: &str) -> visit::VisitItem {
    visit::VisitItem { kind: kind.into(), what: what.into(), ..Default::default() }
}

#[test]
fn prepare_shows_everything_that_could_go_out_and_blocking_turns_it_off() {
    let (a, b) = paired();
    let v = visit::view(&a.c, &b.id(), TODAY).unwrap();
    assert!(v.fresh, "never prepared, nothing on: the screen starts with everything ticked");
    assert_eq!(v.categories.len(), share::CATEGORIES.len(), "every category is shown, on or not");
    assert!(v.categories.iter().all(|c| !c.shared && !c.lines.is_empty()));
    let town = v.categories.iter().find(|c| c.id == "town").unwrap();
    assert!(!town.allowed, "the town only within the Fellowship");
    // Both agree: everything but the skills (blocked).
    let cats: Vec<String> = v.categories.iter().filter(|c| c.allowed && c.id != "skills").map(|c| c.id.clone()).collect();
    assert!(visit::agree(&a.c, &b.id(), &cats, &[], &[], "", &[a.husband.clone()], TODAY).is_err(), "both heads must agree");
    let v = visit::agree(&a.c, &b.id(), &cats, &[], &[item("bring", "Two dozen eggs")], "", &a.both(), TODAY).unwrap();
    assert!(!v.fresh && !v.changed_since && v.agreed_by.is_some());
    assert!(!v.categories.iter().find(|c| c.id == "skills").unwrap().shared);
    swap(&a, &b);
    let got = peers::get(&b.c, &a.id(), TODAY).unwrap().received.unwrap().share;
    assert!(got.coverage.is_some() && got.skills.is_none(), "the blocked category does not go out");
}

#[test]
fn the_visit_list_is_a_draft_until_the_heads_agree_again() {
    let (a, b) = paired();
    let v = visit::save_draft(&a.c, &b.id(), &[item("ask", "Help splitting wood"), item("talk", "A drill in spring")], "Bring the saw back", TODAY).unwrap();
    assert_eq!(v.items.len(), 2);
    assert!(v.agreed_at.is_none() && v.categories.iter().all(|c| !c.shared), "a draft changes nothing that is shared");
    let v = visit::agree(&a.c, &b.id(), &["coverage".into()], &[], &v.items, &v.notes, &a.both(), TODAY).unwrap();
    assert!(!v.changed_since);
    // Saved again unchanged: still agreed.
    let v = visit::save_draft(&a.c, &b.id(), &v.items, &v.notes, TODAY).unwrap();
    assert!(!v.changed_since);
    let mut list = v.items.clone();
    list[0].what = "Help splitting and stacking wood".into();
    let v = visit::save_draft(&a.c, &b.id(), &list, &v.notes, TODAY).unwrap();
    assert!(v.changed_since, "an item changed after agreeing");
    assert!(visit::save_draft(&a.c, &b.id(), &[item("gossip", "x")], "", TODAY).is_err());
    assert!(visit::save_draft(&a.c, &b.id(), &[item("bring", "  ")], "", TODAY).is_err());
}

#[test]
fn prepare_lists_loans_out_and_open_requests_between_us() {
    let (a, b) = paired();
    ledger::add(&a.c, &ledger::AidInput { peer_id: b.id(), direction: "given".into(), kind: "loan".into(), what: "Chainsaw".into(), on_date: TODAY.into(), return_due: Some("2026-11-20".into()), ..Default::default() }).unwrap();
    need(&a, &[b.id()], false);
    let v = visit::view(&a.c, &b.id(), TODAY).unwrap();
    assert_eq!(v.loans.len(), 1);
    assert!(v.loans[0].overdue && v.loans[0].direction == "given");
    assert_eq!(v.requests.len(), 1);
    assert_eq!(v.requests[0].side, "ours");
    swap(&a, &b);
    let v = visit::view(&b.c, &a.id(), TODAY).unwrap();
    assert!(v.requests.iter().any(|r| r.side == "theirs" && r.urgent));
    assert_eq!(v.their_news_days, Some(0));
}

#[test]
fn a_thing_to_bring_comes_from_the_inventory_and_shows_how_many_we_have_now() {
    use crate::inventory::{create_entry, reduce, LotInput, ProductInput};
    let (a, b) = paired();
    let lot = LotInput { quantity: 3.0, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
    let saw = create_entry(&a.c, &ProductInput { name: "Bow saw".into(), category_id: "ca000000-0000-4000-8000-000000000001".into(), ..Default::default() }, Some(&lot), &[]).unwrap();
    let thing = visit::VisitItem { kind: "bring".into(), what: "Bow saw".into(), product_id: Some(saw.clone()), quantity: Some(2.0), ..Default::default() };
    let v = visit::save_draft(&a.c, &b.id(), &[thing, item("talk", "A drill in spring")], "", TODAY).unwrap();
    assert_eq!((v.items[0].on_hand, v.items[0].quantity), (Some(3.0), Some(2.0)));
    assert_eq!(v.items[1].on_hand, None, "words only: nothing from the inventory");
    // The inventory changes; the list shows it the next time it is opened, without saving again.
    reduce(&a.c, &saw, 2.0, "used", TODAY, None, None).unwrap();
    let v = visit::view(&a.c, &b.id(), TODAY).unwrap();
    assert_eq!(v.items[0].on_hand, Some(1.0));
    // Saving it back unchanged is not a change to what was agreed.
    let v = visit::agree(&a.c, &b.id(), &[], &[], &v.items, "", &a.both(), TODAY).unwrap();
    let v = visit::save_draft(&a.c, &b.id(), &v.items, "", TODAY).unwrap();
    assert!(!v.changed_since);
    let mut bad = v.items.clone();
    bad[0].quantity = Some(0.0);
    assert!(visit::save_draft(&a.c, &b.id(), &bad, "", TODAY).is_err());
}
