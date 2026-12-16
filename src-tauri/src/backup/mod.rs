//! Backups to a stick, the restore drill, and restoring (Phase 10).
//!
//! The session-close copies in `backups\` sit on the same disk as the database, so a
//! lost or broken laptop takes them with it. A backup file made here travels: one file,
//! `*.adjbackup`, that a household keeps on a stick away from the computer.
//!
//! ```text
//! ADJUVANDUM-BACKUP 1\n      the first line names the format
//! { header as JSON }\n        when, which app version, schema, keys.json, length + SHA-256
//! <database bytes>            the SQLCipher file exactly as on disk (already encrypted)
//! ```
//!
//! Nothing in it is readable without the PIN or the recovery key: the database is the
//! encrypted file itself, and keys.json holds only the two sealed copies of its key.
//! Photos the household took and the household's identity key live inside the
//! database, so they travel with it. (The bundled Library and photo library are
//! reinstalled with the app, not backed up.)
//!
//! Checking a backup (the drill) opens a scratch copy with the recovery key, checks
//! every page, and counts what it holds. It never touches the household's live data.
//! Restoring does the same checks first, then keeps the data it replaces in
//! `backups\before-restore\` and puts the backup in its place.

use crate::crypto::{DbKey, KeyFile};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &str = "ADJUVANDUM-BACKUP 1";
pub const EXTENSION: &str = "adjbackup";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    /// When the backup was made (UTC, ISO).
    pub made: String,
    pub app_version: String,
    /// The database's schema number (how many migrations it has had).
    pub schema: usize,
    pub keys: KeyFile,
    pub db_len: u64,
    pub db_sha256: String,
}

/// What a backup holds, for the drill's report and the restore screen.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub made: String,
    pub app_version: String,
    /// "same", "older" (brought up to date on restore) or "newer" (cannot be restored here).
    pub schema: &'static str,
    pub people: i64,
    pub products: i64,
    pub lots: i64,
    pub photos: i64,
    pub guides: i64,
    /// The newest entry in the change history: how current the backup is.
    pub last_change: Option<String>,
    /// Every page decrypted and passed SQLCipher's and SQLite's checks.
    pub sound: bool,
    pub size_bytes: u64,
    /// The household's own name (Village › This household), when it has set one.
    pub household: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("That file is not an Adjuvandum backup.")]
    NotABackup,
    #[error("The backup file is damaged or incomplete (it does not match its own checksum). Try another copy.")]
    Damaged,
    #[error("That recovery key does not open this backup. Use the recovery key that was current when the backup was made.")]
    WrongKey,
    #[error("This backup was made by a newer version of Adjuvandum. Install that version first, then restore.")]
    Newer,
    #[error("The backup opened, but its pages did not pass the check: {0}. Try another copy.")]
    Unsound(String),
    #[error("Could not read or write the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Write the backup file: the encrypted database exactly as it is on disk, and keys.json.
/// The caller holds the database lock, so no write is half done (journal_mode DELETE:
/// every committed change is already in the file).
pub fn write(path: &Path, db: &Path, keys: &KeyFile, schema: usize, made: &str, app_version: &str) -> Result<u64, BackupError> {
    let bytes = fs::read(db)?;
    let header = Header {
        made: made.into(),
        app_version: app_version.into(),
        schema,
        keys: keys.clone(),
        db_len: bytes.len() as u64,
        db_sha256: sha_hex(&bytes),
    };
    let head = serde_json::to_string(&header).map_err(|e| BackupError::Other(e.to_string()))?;
    let tmp = path.with_extension("partial");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(MAGIC.as_bytes())?;
        f.write_all(b"\n")?;
        f.write_all(head.as_bytes())?;
        f.write_all(b"\n")?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(fs::metadata(path)?.len())
}

/// A backup read from disk: its header and the database bytes, checksum verified.
pub struct Opened {
    pub header: Header,
    pub db: Vec<u8>,
}

/// Read a backup file. Also accepts a session-close copy (`adjuvandum-<when>.db` with
/// its `.keys.json` beside it), so the copies in `backups\` can be restored too.
pub fn read(path: &Path) -> Result<Opened, BackupError> {
    let raw = fs::read(path)?;
    if !raw.starts_with(MAGIC.as_bytes()) {
        return read_session_copy(path, raw);
    }
    let after_magic = MAGIC.len() + 1;
    let nl = raw[after_magic..].iter().position(|&b| b == b'\n').ok_or(BackupError::NotABackup)? + after_magic;
    let header: Header = serde_json::from_slice(&raw[after_magic..nl]).map_err(|_| BackupError::NotABackup)?;
    let db = raw[nl + 1..].to_vec();
    if db.len() as u64 != header.db_len || sha_hex(&db) != header.db_sha256 {
        return Err(BackupError::Damaged);
    }
    Ok(Opened { header, db })
}

fn read_session_copy(path: &Path, db: Vec<u8>) -> Result<Opened, BackupError> {
    let keys_path = path.with_extension("keys.json");
    if path.extension().is_none_or(|x| x != "db") || !keys_path.is_file() {
        return Err(BackupError::NotABackup);
    }
    let keys: KeyFile = serde_json::from_slice(&fs::read(keys_path)?).map_err(|_| BackupError::NotABackup)?;
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // adjuvandum-2026-12-02T09-38-43Z: put the time's colons back.
    let made = name.strip_prefix("adjuvandum-").map(|s| {
        let (d, t) = s.split_once('T').unwrap_or((s, ""));
        if t.is_empty() { d.to_string() } else { format!("{d}T{}", t.replace('-', ":")) }
    });
    Ok(Opened {
        header: Header {
            made: made.unwrap_or(name),
            app_version: "?".into(),
            schema: 0,
            keys,
            db_len: db.len() as u64,
            db_sha256: sha_hex(&db),
        },
        db,
    })
}

/// Open a scratch copy of the database read-only with its key, check every page, and
/// count what it holds. `scratch` is a path in the app's own folder; it is removed after.
pub fn inspect(opened: &Opened, key: &DbKey, scratch: &Path, current_schema: usize) -> Result<Summary, BackupError> {
    fs::write(scratch, &opened.db)?;
    let out = (|| {
        let conn = Connection::open_with_flags(scratch, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map_err(|e| BackupError::Other(e.to_string()))?;
        conn.execute_batch(&format!("PRAGMA key = \"{}\";", key.sqlcipher_pragma_value().as_str()))
            .map_err(|e| BackupError::Other(e.to_string()))?;
        if conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err() {
            return Err(BackupError::WrongKey);
        }
        conn.execute_batch("PRAGMA temp_store = MEMORY;").map_err(|e| BackupError::Other(e.to_string()))?;
        let schema = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
        let schema_word = match schema.cmp(&current_schema) {
            std::cmp::Ordering::Equal => "same",
            std::cmp::Ordering::Less => "older",
            std::cmp::Ordering::Greater => "newer",
        };
        // SQLCipher checks each page's authentication code; SQLite checks the structure.
        let mut problems: Vec<String> = Vec::new();
        if let Ok(mut st) = conn.prepare("PRAGMA cipher_integrity_check") {
            if let Ok(rows) = st.query_map([], |r| r.get::<_, String>(0)) {
                problems.extend(rows.flatten());
            }
        }
        let quick: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).unwrap_or_else(|e| e.to_string());
        if quick != "ok" {
            problems.push(quick);
        }
        let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        Ok(Summary {
            made: opened.header.made.clone(),
            app_version: opened.header.app_version.clone(),
            schema: schema_word,
            people: count("SELECT count(*) FROM person"),
            products: count("SELECT count(*) FROM product"),
            lots: count("SELECT count(*) FROM lot"),
            photos: count("SELECT count(*) FROM photo"),
            guides: count("SELECT count(*) FROM guide WHERE origin = 'household'"),
            last_change: conn.query_row("SELECT max(occurred_at) FROM change_log", [], |r| r.get(0)).unwrap_or(None),
            sound: problems.is_empty(),
            size_bytes: opened.db.len() as u64,
            household: conn
                .query_row("SELECT name FROM community_self WHERE id = 1", [], |r| r.get::<_, String>(0))
                .ok()
                .filter(|n| !n.trim().is_empty()),
        })
        .and_then(|s| if s.sound { Ok(s) } else { Err(BackupError::Unsound(problems.join("; "))) })
    })();
    let _ = fs::remove_file(scratch);
    out
}

/// Where the household's data goes before a restore replaces it: kept, never pruned.
pub fn before_restore_dir(backups: &Path) -> PathBuf {
    backups.join("before-restore")
}

/// A household's data that a restore replaced, kept in `backups\before-restore\`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeptCopy {
    /// The file name without `.db`: the time it was replaced (UTC, colons as dashes).
    pub stamp: String,
    /// The same time as ISO, for showing.
    pub replaced: String,
    pub size_bytes: u64,
}

/// Every copy a restore set aside, newest first. Only those with their keys are listed.
pub fn kept_copies(backups: &Path) -> Vec<KeptCopy> {
    let dir = before_restore_dir(backups);
    let mut out: Vec<KeptCopy> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "db" {
                return None;
            }
            let stamp = p.file_stem()?.to_string_lossy().into_owned();
            if !dir.join(format!("{stamp}.keys.json")).is_file() {
                return None;
            }
            let (d, t) = stamp.split_once('T').unwrap_or((&stamp, ""));
            let replaced = if t.is_empty() { d.to_string() } else { format!("{d}T{}", t.replace('-', ":")) };
            Some(KeptCopy { size_bytes: e.metadata().ok()?.len(), replaced, stamp })
        })
        .collect();
    out.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    out
}

/// The path of a kept copy's database. Refuses anything but a plain name in that folder.
pub fn kept_path(backups: &Path, stamp: &str) -> Result<PathBuf, BackupError> {
    let missing = || BackupError::Other("That kept copy was not found.".into());
    if stamp.is_empty() || stamp.contains(['/', '\\', ':']) || stamp.contains("..") {
        return Err(missing());
    }
    let p = before_restore_dir(backups).join(format!("{stamp}.db"));
    if p.is_file() { Ok(p) } else { Err(missing()) }
}

/// Once a kept copy is back in place its files leave before-restore (the data it
/// replaced is kept there instead, under a new time).
pub fn forget_kept(backups: &Path, stamp: &str) -> Result<(), BackupError> {
    let p = kept_path(backups, stamp)?;
    fs::remove_file(&p)?;
    let _ = fs::remove_file(p.with_extension("keys.json"));
    Ok(())
}

/// Put a checked backup in place of the household's data. The data it replaces (if any)
/// moves to `backups\before-restore\<stamp>.db` with its keys, so nothing is lost. The
/// database must be closed. `keys` is the backup's key file with the new PIN set.
pub fn put_in_place(vault: &crate::vault::Vault, opened: &Opened, keys: &KeyFile, stamp: &str) -> Result<(), BackupError> {
    let stamp = stamp.replace(':', "-");
    if vault.db_path().exists() || vault.keys_path().exists() {
        let keep = before_restore_dir(&vault.backups_dir());
        fs::create_dir_all(&keep)?;
        if vault.db_path().exists() {
            fs::rename(vault.db_path(), keep.join(format!("{stamp}.db")))?;
        }
        if vault.keys_path().exists() {
            fs::rename(vault.keys_path(), keep.join(format!("{stamp}.keys.json")))?;
        }
    }
    // The database first, keys.json last: is_set_up() needs both, so an interruption
    // leaves "setup" showing and the restore can simply be run again.
    let tmp = vault.db_path().with_extension("restoring");
    fs::write(&tmp, &opened.db)?;
    fs::rename(&tmp, vault.db_path())?;
    vault.write_keys(keys).map_err(|e| BackupError::Other(e.to_string()))?;
    Ok(())
}

/// True when two paths are on the same drive (C: and C:), so a backup there would be
/// lost with the computer.
pub fn same_drive(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_uppercase());
    root(a).is_some() && root(a) == root(b)
}

#[cfg(test)]
mod tests;
