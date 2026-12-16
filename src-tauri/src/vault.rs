//! The app's folder on disk (by default %LOCALAPPDATA%\Adjuvandum):
//!
//! ```text
//! adjuvandum.db     the SQLCipher-encrypted database (all household data)
//! keys.json         two sealed copies of the database key (PIN, recovery key)
//! lockout.json      wrong-PIN counter and lockout end time
//! backups\          encrypted copies made when the app closes; newest 7 kept
//! ```
//!
//! None of these files holds readable household data.

use crate::crypto::{CryptoError, KeyFile};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_ATTEMPTS: u32 = 5;
pub const LOCKOUT_SECS: u64 = 5 * 60;
pub const BACKUPS_KEPT: usize = 7;

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("Could not read or write the app's files: {0}")]
    Io(#[from] std::io::Error),
    #[error("keys.json is damaged: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct Vault {
    /// The app's data folder: shared things (the Library's books, a newer USDA table) live here, and so does
    /// the first household.
    dir: PathBuf,
    /// The household being signed in to (author, 2026-12-10: several households on one computer): the data
    /// folder itself for the first household, or households<id> for another. Changed only while locked.
    current: std::sync::RwLock<PathBuf>,
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lockout {
    /// Wrong attempts since the last success or lockout.
    pub failed: u32,
    /// Unix seconds until which unlocking is refused (0 = not locked out).
    pub locked_until: u64,
}

impl Lockout {
    pub fn remaining(&self, now: u64) -> u64 {
        // A wait longer than one lockout means the clock was wrong when it began (set years ahead, then
        // corrected): it ends, so a clock cannot keep the household out of its data (audit, 2026-12-15).
        Some(self.locked_until.saturating_sub(now)).filter(|r| *r <= LOCKOUT_SECS).unwrap_or(0)
    }
    /// Record a wrong PIN or recovery key. The fifth in a row starts a lockout.
    pub fn record_failure(&mut self, now: u64) {
        self.failed += 1;
        if self.failed >= MAX_ATTEMPTS {
            self.failed = 0;
            self.locked_until = now + LOCKOUT_SECS;
        }
    }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Write via a temporary file and rename, so a crash never leaves half a file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum AttemptError {
    #[error("Too many wrong tries. Please wait {} min {} s.", .0 / 60, .0 % 60)]
    LockedOut(u64),
    #[error("That is not correct. {0} tries left before a 5-minute wait.")]
    Wrong(u32),
    #[error("{0}")]
    Crypto(#[from] CryptoError),
    #[error("{0}")]
    Vault(#[from] VaultError),
}

impl Vault {
    pub fn new(dir: PathBuf) -> Result<Self, VaultError> {
        fs::create_dir_all(&dir)?;
        let current = crate::households::current_dir(&dir);
        fs::create_dir_all(&current)?;
        Ok(Self { current: std::sync::RwLock::new(current), dir })
    }
    /// The app's data folder (shared by every household on this computer).
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// The folder of the household being signed in to.
    pub fn home(&self) -> PathBuf {
        self.current.read().map(|d| d.clone()).unwrap_or_else(|_| self.dir.clone())
    }
    /// Sign in to another household on this computer (only while locked: the caller checks).
    pub fn switch_to(&self, home: PathBuf) -> Result<(), VaultError> {
        fs::create_dir_all(&home)?;
        if let Ok(mut c) = self.current.write() {
            *c = home;
        }
        Ok(())
    }
    pub fn db_path(&self) -> PathBuf {
        self.home().join("adjuvandum.db")
    }
    pub fn keys_path(&self) -> PathBuf {
        self.home().join("keys.json")
    }
    fn lockout_path(&self) -> PathBuf {
        self.home().join("lockout.json")
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.home().join("backups")
    }

    /// True once first-time setup has finished.
    pub fn is_set_up(&self) -> bool {
        self.keys_path().exists() && self.db_path().exists()
    }

    pub fn read_keys(&self) -> Result<KeyFile, VaultError> {
        Ok(serde_json::from_slice(&fs::read(self.keys_path())?)?)
    }
    pub fn write_keys(&self, kf: &KeyFile) -> Result<(), VaultError> {
        write_atomic(&self.keys_path(), &serde_json::to_vec_pretty(kf)?)
    }

    pub fn read_lockout(&self) -> Lockout {
        fs::read(self.lockout_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn write_lockout(&self, l: &Lockout) -> Result<(), VaultError> {
        write_atomic(&self.lockout_path(), &serde_json::to_vec(l)?)
    }

    /// Try a secret against keys.json, enforcing the lockout. `try_fn` does the
    /// actual unwrap (PIN or recovery key).
    pub fn attempt<T>(&self, now: u64, try_fn: impl FnOnce(&KeyFile) -> Result<T, CryptoError>) -> Result<T, AttemptError> {
        if let Some(r) = self.locked(now) {
            return Err(r);
        }
        let kf = self.read_keys()?;
        self.attempt_with(now, &kf, try_fn)
    }

    fn locked(&self, now: u64) -> Option<AttemptError> {
        let remaining = self.read_lockout().remaining(now);
        (remaining > 0).then_some(AttemptError::LockedOut(remaining))
    }

    /// The same as `attempt`, against a key file that is not this computer's own (a
    /// backup's). Wrong tries count toward the same lockout. Works before setup too.
    pub fn attempt_with<T>(&self, now: u64, kf: &KeyFile, try_fn: impl FnOnce(&KeyFile) -> Result<T, CryptoError>) -> Result<T, AttemptError> {
        if let Some(r) = self.locked(now) {
            return Err(r);
        }
        let mut lock = self.read_lockout();
        match try_fn(kf) {
            Ok(v) => {
                if lock != Lockout::default() {
                    // The PIN was right: a disk that is full or read-only must not keep the data locked (audit, 2026-12-15).
                    let _ = self.write_lockout(&Lockout::default());
                }
                Ok(v)
            }
            Err(CryptoError::WrongSecret) => {
                lock.record_failure(now);
                self.write_lockout(&lock)?;
                if lock.locked_until > now {
                    Err(AttemptError::LockedOut(lock.remaining(now)))
                } else {
                    Err(AttemptError::Wrong(MAX_ATTEMPTS - lock.failed))
                }
            }
            Err(e) => Err(AttemptError::Crypto(e)),
        }
    }

    /// Copy the (already encrypted) database and keys.json into backups\,
    /// then delete all but the newest BACKUPS_KEPT copies. Call only after the
    /// database connection is closed, so the file on disk is complete.
    pub fn backup(&self, stamp: &str) -> Result<PathBuf, VaultError> {
        let dir = self.backups_dir();
        fs::create_dir_all(&dir)?;
        let base = format!("adjuvandum-{}", stamp.replace(':', "-"));
        let db_copy = dir.join(format!("{base}.db"));
        fs::copy(self.db_path(), &db_copy)?;
        fs::copy(self.keys_path(), dir.join(format!("{base}.keys.json")))?;
        self.prune_backups()?;
        Ok(db_copy)
    }

    fn prune_backups(&self) -> Result<(), VaultError> {
        let mut dbs: Vec<PathBuf> = fs::read_dir(self.backups_dir())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "db"))
            .collect();
        dbs.sort(); // names start with an ISO timestamp, so this is oldest first
        let excess = dbs.len().saturating_sub(BACKUPS_KEPT);
        for old in &dbs[..excess] {
            fs::remove_file(old)?;
            let _ = fs::remove_file(old.with_extension("keys.json"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{new_recovery_key, DbKey, KdfParams};

    fn vault_with_keys() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::new(dir.path().to_path_buf()).unwrap();
        let k = DbKey::generate().unwrap();
        let rec = new_recovery_key().unwrap();
        v.write_keys(&KeyFile::create(&k, "goodpin123", &rec, KdfParams::TEST, KdfParams::TEST).unwrap()).unwrap();
        (dir, v)
    }

    #[test]
    fn five_wrong_tries_lock_for_five_minutes_and_survive_restart() {
        let (dir, v) = vault_with_keys();
        let t0 = 1_000_000;
        for left in (1..=4).rev() {
            let r = v.attempt(t0, |kf| kf.unlock_with_pin("badbadbad"));
            assert!(matches!(r, Err(AttemptError::Wrong(n)) if n == left));
        }
        assert!(matches!(v.attempt(t0, |kf| kf.unlock_with_pin("badbadbad")), Err(AttemptError::LockedOut(300))));

        // Even the right PIN is refused during the lockout, including after a restart.
        let v2 = Vault::new(dir.path().to_path_buf()).unwrap();
        assert!(matches!(v2.attempt(t0 + 299, |kf| kf.unlock_with_pin("goodpin123")), Err(AttemptError::LockedOut(1))));
        // After five minutes it works and the counter resets.
        assert!(v2.attempt(t0 + 300, |kf| kf.unlock_with_pin("goodpin123")).is_ok());
        assert_eq!(v2.read_lockout(), Lockout::default());
    }

    #[test]
    fn a_success_resets_the_counter() {
        let (_d, v) = vault_with_keys();
        let _ = v.attempt(10, |kf| kf.unlock_with_pin("badbadbad"));
        assert!(v.attempt(10, |kf| kf.unlock_with_pin("goodpin123")).is_ok());
        assert_eq!(v.read_lockout().failed, 0);
    }

    #[test]
    fn a_clock_set_back_never_stretches_the_lockout() {
        let (_d, v) = vault_with_keys();
        let ahead = 4_000_000_000; // the clock was years ahead when the fifth wrong try came
        for _ in 0..5 {
            let _ = v.attempt(ahead, |kf| kf.unlock_with_pin("badbadbad"));
        }
        let now = 1_800_000_000; // the clock, corrected
        assert!(v.attempt(now, |kf| kf.unlock_with_pin("goodpin123")).is_ok(), "the wait ends once the clock is put right");
    }

    #[test]
    fn badly_formatted_recovery_key_does_not_count_as_a_try() {
        let (_d, v) = vault_with_keys();
        let r = v.attempt(10, |kf| kf.unlock_with_recovery("not a key"));
        assert!(matches!(r, Err(AttemptError::Crypto(CryptoError::BadRecoveryFormat))));
        assert_eq!(v.read_lockout().failed, 0);
    }

    #[test]
    fn backups_keep_the_newest_seven() {
        let (_d, v) = vault_with_keys();
        fs::write(v.db_path(), b"encrypted bytes").unwrap();
        for day in 1..=10 {
            v.backup(&format!("2026-11-{day:02}T08:00:00Z")).unwrap();
        }
        let mut names: Vec<String> = fs::read_dir(v.backups_dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".db"))
            .collect();
        names.sort();
        assert_eq!(names.len(), 7);
        assert!(names[0].contains("2026-11-04"));
        assert_eq!(fs::read_dir(v.backups_dir()).unwrap().count(), 14, "each backup has its keys.json");
    }
}
