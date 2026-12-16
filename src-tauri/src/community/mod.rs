//! Phase 9: the Community layer (spec: "Community layer (decided)"; docs/phase9-intake.md).
//!
//! ```text
//!  identity ── this household's keys, ID, six words, card, key file
//!  decide ──── who must agree (both spouses; else the next in succession); Missing status
//!  peers ───── pairing in person, Community / Cooperation, trust, still close?, revoke
//!  share ───── what goes out, per category and level (never items or locations)
//!  seal ────── the sealed, signed package every way of exchange carries
//!  courier ─── file exchange on a USB stick or SD card
//!  nearby ──── Swap news nearby and Meet nearby over the local network (Bluetooth next)
//!  ledger ──── the aid ledger, no balances
//!  simulate ── the village Monte Carlo: who lasts alone, who lasts together
//!  requests ── needs and offers, "we can help", passing along for a group, the matches
//!  visit ───── Prepare for a visit: what would go out, what to block, the list for the Table
//!  table ───── the Table: what crosses while two households sit together (live, sealed)
//!  exchange ── the Table at home: You have, locks, the floor, the preview, the agreed record
//! ```
//!
//! Households are equal peers: there is no server and no coordinator.

#[cfg(windows)]
pub mod bluetooth;
pub mod courier;
pub mod decide;
pub mod exchange;
pub mod identity;
pub mod ledger;
pub mod nearby;
pub mod peers;
pub mod requests;
pub mod seal;
pub mod share;
pub mod simulate;
pub mod table;
pub mod visit;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

use crate::inventory::InvError;
use data_encoding::BASE64;

pub type CResult<T> = Result<T, InvError>;

pub fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

pub fn b64(b: &[u8]) -> String {
    BASE64.encode(b)
}

pub fn unb64(s: &str) -> CResult<Vec<u8>> {
    BASE64.decode(s.as_bytes()).map_err(|_| bad("That file is damaged."))
}
