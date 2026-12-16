//! Keys and secrets.
//!
//! How the pieces fit:
//!
//! ```text
//!  PIN ───── Argon2id ──► PIN key ─────────┐
//!                                          ├─ each one unlocks ─► database key ─► SQLCipher
//!  Recovery key ── Argon2id ──► rec. key ──┘
//! ```
//!
//! * The **database key** is 32 random bytes made once, at first setup. SQLCipher
//!   encrypts the whole database file with it. Nobody ever sees or types it.
//! * It is stored twice in `keys.json`, each copy sealed ("wrapped") with
//!   XChaCha20-Poly1305: once under a key derived from the PIN, once under a key
//!   derived from the printed recovery key. Either one can unwrap it.
//! * Argon2id is deliberately slow and memory-hungry, so someone who copies the
//!   files cannot try PINs quickly.
//! * Because the database key never changes, the PIN can be changed and a fresh
//!   recovery key printed at any time without re-encrypting the database.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use data_encoding::{BASE32_NOPAD, BASE64};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

pub const MIN_PIN_CHARS: usize = 8;
const RECOVERY_BYTES: usize = 20; // 160 bits -> 32 base32 characters
const AAD_PIN: &[u8] = b"adjuvandum/v1/pin";
const AAD_RECOVERY: &[u8] = b"adjuvandum/v1/recovery";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("That PIN or recovery key is not correct.")]
    WrongSecret,
    #[error("The PIN must be at least {MIN_PIN_CHARS} characters.")]
    PinTooShort,
    #[error("That recovery key is not in the right format. It has 8 groups of 4 letters and numbers.")]
    BadRecoveryFormat,
    #[error("Key setup failed: {0}")]
    Internal(String),
}

/// The secret that actually encrypts the database. Wiped from memory when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DbKey([u8; 32]);

impl DbKey {
    pub fn generate() -> Result<Self, CryptoError> {
        let mut k = [0u8; 32];
        random(&mut k)?;
        Ok(Self(k))
    }
    /// The form SQLCipher accepts for a raw 256-bit key: x'<64 hex digits>'.
    pub fn sqlcipher_pragma_value(&self) -> Zeroizing<String> {
        let mut s = String::with_capacity(67);
        s.push_str("x'");
        for b in self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s.push('\'');
        Zeroizing::new(s)
    }
}

/// Argon2id cost settings. Stored with each wrapped key so they can be raised
/// later without breaking older files.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl KdfParams {
    /// About half a second on a typical laptop, 64 MiB of memory per guess.
    pub const PIN: KdfParams = KdfParams { m_kib: 64 * 1024, t: 3, p: 1 };
    /// The recovery key is already 160 random bits, so a lighter setting is enough.
    pub const RECOVERY: KdfParams = KdfParams { m_kib: 19 * 1024, t: 2, p: 1 };
    /// Tiny settings so the automated tests run quickly. Never used by the app.
    #[cfg(test)]
    pub const TEST: KdfParams = KdfParams { m_kib: 64, t: 1, p: 1 };
}

/// One sealed copy of the database key.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WrappedKey {
    pub kdf: KdfParams,
    pub salt: String,
    pub nonce: String,
    pub sealed: String,
}

/// Contents of keys.json. Holds no household data: only the two sealed copies.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyFile {
    pub version: u32,
    pub pin: WrappedKey,
    pub recovery: WrappedKey,
}

fn random(buf: &mut [u8]) -> Result<(), CryptoError> {
    getrandom::getrandom(buf).map_err(|e| CryptoError::Internal(e.to_string()))
}

fn derive(secret: &[u8], salt: &[u8], kdf: KdfParams) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(32))
        .map_err(|e| CryptoError::Internal(e.to_string()))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(secret, salt, out.as_mut())
        .map_err(|e| CryptoError::Internal(e.to_string()))?;
    Ok(out)
}

fn wrap(db_key: &DbKey, secret: &[u8], aad: &[u8], kdf: KdfParams) -> Result<WrappedKey, CryptoError> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    random(&mut salt)?;
    random(&mut nonce)?;
    let kek = derive(secret, &salt, kdf)?;
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let sealed = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &db_key.0, aad })
        .map_err(|e| CryptoError::Internal(e.to_string()))?;
    Ok(WrappedKey {
        kdf,
        salt: BASE64.encode(&salt),
        nonce: BASE64.encode(&nonce),
        sealed: BASE64.encode(&sealed),
    })
}

/// Seal any 32-byte secret under the recovery key (Phase 9: the household key file).
/// The recovery key is normalized first, so it may be typed any way the unlock screen accepts.
pub fn seal_with_recovery(secret32: &[u8; 32], recovery_typed: &str, aad: &[u8]) -> Result<WrappedKey, CryptoError> {
    let rec = normalize_recovery_key(recovery_typed)?;
    wrap(&DbKey(*secret32), rec.as_bytes(), aad, KdfParams::RECOVERY)
}

/// Open a secret sealed by [`seal_with_recovery`].
pub fn open_with_recovery(w: &WrappedKey, recovery_typed: &str, aad: &[u8]) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let rec = normalize_recovery_key(recovery_typed)?;
    let k = unwrap(w, rec.as_bytes(), aad)?;
    Ok(Zeroizing::new(k.0))
}

fn unwrap(w: &WrappedKey, secret: &[u8], aad: &[u8]) -> Result<DbKey, CryptoError> {
    let bad = |_| CryptoError::Internal("keys.json is damaged".into());
    let salt = BASE64.decode(w.salt.as_bytes()).map_err(bad)?;
    let nonce = BASE64.decode(w.nonce.as_bytes()).map_err(bad)?;
    let sealed = BASE64.decode(w.sealed.as_bytes()).map_err(bad)?;
    if nonce.len() != 24 {
        return Err(CryptoError::Internal("keys.json is damaged".into()));
    }
    let kek = derive(secret, &salt, w.kdf)?;
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(XNonce::from_slice(&nonce), Payload { msg: &sealed, aad })
            .map_err(|_| CryptoError::WrongSecret)?,
    );
    let key: [u8; 32] = plain.as_slice().try_into().map_err(|_| CryptoError::WrongSecret)?;
    Ok(DbKey(key))
}

pub fn validate_pin(pin: &str) -> Result<(), CryptoError> {
    if pin.chars().count() < MIN_PIN_CHARS {
        return Err(CryptoError::PinTooShort);
    }
    Ok(())
}

/// A printable recovery key: 8 groups of 4 characters, e.g. `K7QM-2XRA-...`.
pub fn new_recovery_key() -> Result<Zeroizing<String>, CryptoError> {
    let mut raw = Zeroizing::new([0u8; RECOVERY_BYTES]);
    random(raw.as_mut())?;
    let enc = Zeroizing::new(BASE32_NOPAD.encode(raw.as_ref()));
    let groups: Vec<&str> = enc.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap()).collect();
    Ok(Zeroizing::new(groups.join("-")))
}

/// Accepts the key however it was typed: any case, with or without dashes or
/// spaces, and with 0/1/8 typed in place of the look-alike letters O/I/B.
pub fn normalize_recovery_key(typed: &str) -> Result<Zeroizing<String>, CryptoError> {
    let s: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            '0' => 'O',
            '1' => 'I',
            '8' => 'B',
            other => other,
        })
        .collect();
    let s = Zeroizing::new(s);
    match BASE32_NOPAD.decode(s.as_bytes()) {
        Ok(bytes) if bytes.len() == RECOVERY_BYTES => Ok(s),
        _ => Err(CryptoError::BadRecoveryFormat),
    }
}

impl KeyFile {
    pub fn create(db_key: &DbKey, pin: &str, recovery: &str, pin_kdf: KdfParams, rec_kdf: KdfParams) -> Result<Self, CryptoError> {
        validate_pin(pin)?;
        let rec = normalize_recovery_key(recovery)?;
        Ok(Self {
            version: 1,
            pin: wrap(db_key, pin.as_bytes(), AAD_PIN, pin_kdf)?,
            recovery: wrap(db_key, rec.as_bytes(), AAD_RECOVERY, rec_kdf)?,
        })
    }

    pub fn unlock_with_pin(&self, pin: &str) -> Result<DbKey, CryptoError> {
        unwrap(&self.pin, pin.as_bytes(), AAD_PIN)
    }

    pub fn unlock_with_recovery(&self, typed: &str) -> Result<DbKey, CryptoError> {
        let rec = normalize_recovery_key(typed)?;
        unwrap(&self.recovery, rec.as_bytes(), AAD_RECOVERY)
    }

    pub fn set_pin(&mut self, db_key: &DbKey, new_pin: &str, kdf: KdfParams) -> Result<(), CryptoError> {
        validate_pin(new_pin)?;
        self.pin = wrap(db_key, new_pin.as_bytes(), AAD_PIN, kdf)?;
        Ok(())
    }

    /// Replaces the recovery key. Any older printout stops working.
    pub fn set_recovery(&mut self, db_key: &DbKey, recovery: &str, kdf: KdfParams) -> Result<(), CryptoError> {
        let rec = normalize_recovery_key(recovery)?;
        self.recovery = wrap(db_key, rec.as_bytes(), AAD_RECOVERY, kdf)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: KdfParams = KdfParams::TEST;

    fn setup() -> (DbKey, KeyFile, String) {
        let k = DbKey::generate().unwrap();
        let rec = new_recovery_key().unwrap().to_string();
        let kf = KeyFile::create(&k, "correct horse 9!", &rec, T, T).unwrap();
        (k, kf, rec)
    }

    #[test]
    fn pin_and_recovery_both_unlock_the_same_key() {
        let (k, kf, rec) = setup();
        assert_eq!(kf.unlock_with_pin("correct horse 9!").unwrap().0, k.0);
        assert_eq!(kf.unlock_with_recovery(&rec).unwrap().0, k.0);
    }

    #[test]
    fn wrong_pin_is_rejected() {
        let (_, kf, _) = setup();
        assert!(matches!(kf.unlock_with_pin("correct horse 9?"), Err(CryptoError::WrongSecret)));
    }

    #[test]
    fn pin_must_be_eight_characters_of_any_kind() {
        assert_eq!(validate_pin("abc!123"), Err(CryptoError::PinTooShort));
        assert!(validate_pin("abc!1234").is_ok());
        assert!(validate_pin("12345678").is_ok());
        assert!(validate_pin("ÉtéÉté!!").is_ok());
    }

    #[test]
    fn recovery_key_tolerates_typing_variations() {
        let (_, kf, rec) = setup();
        let sloppy = rec.to_lowercase().replace('-', " ").replace('o', "0").replace('i', "1");
        assert!(kf.unlock_with_recovery(&sloppy).is_ok());
        assert_eq!(rec.len(), 39, "8 groups of 4 plus 7 dashes");
        assert!(matches!(kf.unlock_with_recovery("ABCD-EFGH"), Err(CryptoError::BadRecoveryFormat)));
    }

    #[test]
    fn changing_pin_keeps_the_same_database_key() {
        let (k, mut kf, rec) = setup();
        kf.set_pin(&k, "a brand new pin", T).unwrap();
        assert!(kf.unlock_with_pin("correct horse 9!").is_err());
        assert_eq!(kf.unlock_with_pin("a brand new pin").unwrap().0, k.0);
        assert!(kf.unlock_with_recovery(&rec).is_ok());
    }

    #[test]
    fn new_recovery_key_retires_the_old_one() {
        let (k, mut kf, old) = setup();
        let new = new_recovery_key().unwrap();
        kf.set_recovery(&k, &new, T).unwrap();
        assert!(kf.unlock_with_recovery(&old).is_err());
        assert!(kf.unlock_with_recovery(&new).is_ok());
    }

    #[test]
    fn tampered_keyfile_is_rejected() {
        let (_, mut kf, _) = setup();
        let mut bytes = BASE64.decode(kf.pin.sealed.as_bytes()).unwrap();
        bytes[0] ^= 1;
        kf.pin.sealed = BASE64.encode(&bytes);
        assert!(kf.unlock_with_pin("correct horse 9!").is_err());
    }
}
