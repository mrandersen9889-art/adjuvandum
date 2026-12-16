//! The sealed package: one format for every way of exchange (file, QR, Wi-Fi, Bluetooth).
//!
//! ```text
//!  header  = "adjx1" / from / to / number / made / one-time public key / nonce
//!  key     = HKDF( X25519(one-time secret, recipient's key) )      only the recipient can open it
//!  sealed  = XChaCha20-Poly1305(key, nonce, share, header as AAD)  any change is detected
//!  sig     = Ed25519(sender, header + sealed)                      proves who sent it
//! ```
//!
//! A courier carrying the file can neither read it nor change it unnoticed.

use super::{b64, bad, unb64, CResult};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey as BoxPublic, StaticSecret};
use zeroize::Zeroizing;

use super::identity::Keys;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Package {
    pub adjx: u32,
    pub from: String,
    pub to: String,
    pub seq: i64,
    pub made: String,
    pub epk: String,
    pub nonce: String,
    pub ct: String,
    pub sig: String,
}

/// Why a package was refused, in words for the household.
#[derive(Debug, PartialEq)]
pub enum Refused {
    NotForUs,
    Damaged,
    /// The signature does not match: altered on the way, or not from who it says.
    Altered,
}

impl Package {
    fn header(&self) -> String {
        format!("adjx1\n{}\n{}\n{}\n{}\n{}\n{}", self.from, self.to, self.seq, self.made, self.epk, self.nonce)
    }
    fn signed(&self) -> String {
        format!("{}\n{}", self.header(), self.ct)
    }
    pub fn parse(text: &str) -> CResult<Package> {
        let p: Package = serde_json::from_str(text.trim()).map_err(|_| bad("That is not an Adjuvandum package."))?;
        if p.adjx != 1 {
            return Err(bad("That package is from a newer version of Adjuvandum. Update this copy first."));
        }
        Ok(p)
    }
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).expect("json")
    }
}

fn package_key(shared: &[u8; 32], epk: &[u8; 32], to_box: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(epk);
    salt[32..].copy_from_slice(to_box);
    let hk = Hkdf::<Sha256>::new(Some(&salt), shared);
    let mut k = Zeroizing::new([0u8; 32]);
    hk.expand(b"adjuvandum/v1/package", k.as_mut()).expect("32 bytes");
    k
}

/// Seal `plain` from this household to another.
pub fn seal(me: &Keys, from: &str, to: &str, to_box: &[u8; 32], seq: i64, made: &str, plain: &[u8]) -> CResult<Package> {
    let mut eph = Zeroizing::new([0u8; 32]);
    let mut nonce = [0u8; 24];
    getrandom::getrandom(eph.as_mut()).map_err(|e| bad(&e.to_string()))?;
    getrandom::getrandom(&mut nonce).map_err(|e| bad(&e.to_string()))?;
    let eph = StaticSecret::from(*eph);
    let epk = BoxPublic::from(&eph).to_bytes();
    let shared = eph.diffie_hellman(&BoxPublic::from(*to_box));
    let key = package_key(shared.as_bytes(), &epk, to_box);
    let mut p = Package { adjx: 1, from: from.into(), to: to.into(), seq, made: made.into(), epk: b64(&epk), nonce: b64(&nonce), ct: String::new(), sig: String::new() };
    let ct = XChaCha20Poly1305::new(key.as_ref().into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad: p.header().as_bytes() })
        .map_err(|_| bad("Sealing the package failed."))?;
    p.ct = b64(&ct);
    p.sig = b64(&me.sign.sign(p.signed().as_bytes()).to_bytes());
    Ok(p)
}

/// Check the sender's signature, then open the package with this household's key.
pub fn open(me: &Keys, my_id: &str, from_sign: &[u8; 32], p: &Package) -> Result<Zeroizing<Vec<u8>>, Refused> {
    if p.to != my_id {
        return Err(Refused::NotForUs);
    }
    let vk = VerifyingKey::from_bytes(from_sign).map_err(|_| Refused::Damaged)?;
    let sig: [u8; 64] = unb64(&p.sig).ok().and_then(|s| s.try_into().ok()).ok_or(Refused::Damaged)?;
    vk.verify(p.signed().as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| Refused::Altered)?;
    let epk: [u8; 32] = unb64(&p.epk).ok().and_then(|s| s.try_into().ok()).ok_or(Refused::Damaged)?;
    let nonce = unb64(&p.nonce).map_err(|_| Refused::Damaged)?;
    if nonce.len() != 24 {
        return Err(Refused::Damaged);
    }
    let ct = unb64(&p.ct).map_err(|_| Refused::Damaged)?;
    let shared = me.boxk.diffie_hellman(&BoxPublic::from(epk));
    let key = package_key(shared.as_bytes(), &epk, &me.box_pk());
    XChaCha20Poly1305::new(key.as_ref().into())
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: p.header().as_bytes() })
        .map(Zeroizing::new)
        .map_err(|_| Refused::Altered)
}
