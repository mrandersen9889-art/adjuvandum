//! Commands: the complete list of things the interface can ask the backend to do.
//!
//! The Svelte side calls these by name through Tauri's `invoke`. Anything not
//! listed here is out of the interface's reach. Each command is `async` so that
//! slow work (Argon2id takes about half a second on purpose) runs off the window's
//! thread and the window never freezes.

use crate::crypto::{self, DbKey, KdfParams, KeyFile};
use crate::db;
use crate::vault::{unix_now, Vault};
use rusqlite::Connection;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;
use zeroize::Zeroizing;

/// Everything the backend holds while the app runs.
pub struct AppState {
    pub vault: Vault,
    pub session: Mutex<Session>,
    pub pin_kdf: KdfParams,
    pub recovery_kdf: KdfParams,
    /// Where the built-in photo library and manuals are installed (bundled resources).
    pub photo_dir: Option<PathBuf>,
    pub manual_dir: Option<PathBuf>,
    /// Swap news nearby / Meet nearby, while its window is open (Phase 9).
    pub nearby: Mutex<Option<crate::community::nearby::Handle>>,
    /// The Table, while its window is open: the connection and the table itself.
    /// The Table: one household, or several (seats), each pair on its own sealed table.
    pub table: Mutex<Option<(crate::community::nearby::Handle, std::sync::Arc<crate::community::table::Seats>)>>,
    /// Kids' mode (Phase 10): the child whose page is showing. While set, every command
    /// but the kids' own is refused; leaving needs the PIN.
    pub kids: Mutex<Option<String>>,
    /// Adding the Library's books, or copying them to a stick, while it runs:
    /// (books done, books to do, the title being copied). Read by the screen only then.
    pub books_progress: std::sync::Arc<Mutex<Option<(usize, usize, String)>>>,
    /// Moving a household to a new device (src/moving.rs), while its window is open.
    pub moving: Mutex<Option<crate::moving::Handle>>,
    pub move_progress: crate::moving::Shared,
    /// What the second window ("aside", audit A1) shows: one request at a time, as the main window sent it.
    pub aside: Mutex<Option<serde_json::Value>>,
}

#[derive(Default)]
pub struct Session {
    /// Open, unlocked database. `None` means locked.
    conn: Option<Connection>,
    /// First-time setup in progress: nothing is written until the recovery key is confirmed.
    pending_setup: Option<(DbKey, KeyFile)>,
    /// A replacement recovery key waiting to be confirmed: only its wrapped part, so confirming
    /// keeps whatever PIN is current then (review finding 4).
    pending_recovery: Option<crypto::WrappedKey>,
    /// The database was unlocked at some point this session, so back it up on exit.
    opened: bool,
    /// The practice household (src/practice.rs), in memory, used instead of the real one while open.
    practice: Option<Connection>,
}

impl AppState {
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            session: Mutex::new(Session::default()),
            pin_kdf: KdfParams::PIN,
            recovery_kdf: KdfParams::RECOVERY,
            photo_dir: None,
            manual_dir: None,
            nearby: Mutex::new(None),
            table: Mutex::new(None),
            kids: Mutex::new(None),
            books_progress: Default::default(),
            moving: Mutex::new(None),
            move_progress: Default::default(),
            aside: Mutex::new(None),
        }
    }

    /// Where the Library's books may be: installed with the app (or the project's data folder
    /// while developing), then the books the household added (<data folder>manuals).
    pub fn manual_dirs(&self) -> Vec<PathBuf> {
        let added = self.vault.dir().join("manuals");
        let mut dirs: Vec<PathBuf> = self.manual_dir.iter().filter(|d| **d != added).cloned().collect();
        dirs.push(added);
        dirs
    }

    fn lock_session(&self) -> std::sync::MutexGuard<'_, Session> {
        // A panic elsewhere must not leave the app permanently unusable.
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Called once as the app exits, and before another household is chosen at sign-in (each household's
    /// session-close copy goes to its own backups\): close the database, then copy it.
    pub fn shutdown(&self) {
        let mut s = self.lock_session();
        let opened = s.opened;
        s.practice = None;
        s.conn = None; // closing the connection finishes writing the file
        s.opened = false;
        drop(s);
        if opened && self.vault.is_set_up() {
            if let Err(e) = self.vault.backup(&db::now_iso()) {
                eprintln!("Session-close backup failed: {e}");
            }
        }
    }

    fn open_db(&self, key: &DbKey) -> Result<(), String> {
        let conn = db::open(&self.vault.db_path(), key).map_err(err)?;
        // Bring the seed catalog up to date (does nothing if this version is already in).
        crate::catalog::sync(&conn).map_err(err)?;
        crate::templates::sync(&conn).map_err(err)?;
        // Seed guides and the library's search index (does nothing if nothing changed).
        crate::knowledge::sync(&conn).map_err(err)?;
        let mut s = self.lock_session();
        s.conn = Some(conn);
        s.opened = true;
        Ok(())
    }

    fn kid(&self) -> Option<String> {
        self.kids.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        if self.kid().is_some() {
            return Err("Kids' mode is on. A grown-up's PIN leaves it.".into());
        }
        self.with_db_any(f)
    }

    /// The database even in kids' mode: only the kids' own commands use this.
    fn with_db_any<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        let s = self.lock_session();
        s.conn.as_ref().ok_or("The app is locked. Unlock it first.")?;
        f(s.practice.as_ref().or(s.conn.as_ref()).expect("checked above"))
    }

    /// Refuse what reaches outside the app or the real household's files while practicing.
    fn not_in_practice(&self) -> Result<(), String> {
        if self.lock_session().practice.is_some() {
            return Err("Not in the practice household: leave practice first (the banner at the top).".into());
        }
        Ok(())
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// "setup" (first launch), "locked", or "unlocked".
    pub phase: &'static str,
    /// Seconds left in a wrong-PIN lockout, 0 if none.
    pub lockout_seconds: u64,
    /// Kids' mode is on for this household member (the window shows only their page).
    pub kids: Option<String>,
    /// The practice household is open (src/practice.rs): a banner shows on every screen.
    pub practice: bool,
}

fn status_of(state: &AppState) -> Status {
    let phase = if !state.vault.is_set_up() {
        "setup"
    } else if state.lock_session().conn.is_some() {
        "unlocked"
    } else {
        "locked"
    };
    Status {
        phase,
        lockout_seconds: state.vault.read_lockout().remaining(unix_now()),
        kids: if phase == "unlocked" { state.kid() } else { None },
        practice: phase == "unlocked" && state.lock_session().practice.is_some(),
    }
}

/// Open the practice household (author, 2026-12-07): made up, in memory, never saved.
#[tauri::command]
pub async fn practice_start(state: State<'_, AppState>, today: String) -> Result<Status, String> {
    if state.lock_session().conn.is_none() {
        return Err("The app is locked. Unlock it first.".into());
    }
    if state.kid().is_some() {
        return Err("Kids' mode is on. A grown-up's PIN leaves it.".into());
    }
    let conn = crate::practice::open(&today)?;
    state.lock_session().practice = Some(conn);
    Ok(status_of(&state))
}

/// Leave the practice household: it is dropped, and the real household is back.
#[tauri::command]
pub async fn practice_end(state: State<'_, AppState>) -> Result<Status, String> {
    state.lock_session().practice = None;
    Ok(status_of(&state))
}

#[tauri::command]
pub async fn status(state: State<'_, AppState>) -> Result<Status, String> {
    Ok(status_of(&state))
}

/// Setup step 1: choose a PIN. Returns the new recovery key to show and print.
#[tauri::command]
pub async fn begin_setup(state: State<'_, AppState>, pin: String) -> Result<String, String> {
    let pin = Zeroizing::new(pin);
    if state.vault.is_set_up() {
        return Err("This computer is already set up.".into());
    }
    crypto::validate_pin(&pin).map_err(err)?;
    let key = DbKey::generate().map_err(err)?;
    let rec = crypto::new_recovery_key().map_err(err)?;
    let kf = KeyFile::create(&key, &pin, &rec, state.pin_kdf, state.recovery_kdf).map_err(err)?;
    state.lock_session().pending_setup = Some((key, kf));
    Ok(rec.to_string())
}

/// Setup step 2: the recovery key was saved and confirmed. Create the database.
#[tauri::command]
pub async fn finish_setup(state: State<'_, AppState>) -> Result<Status, String> {
    let (key, kf) = state.lock_session().pending_setup.take().ok_or("Setup was not started.")?;
    // Create the database first, keys.json last: is_set_up() needs both, so an
    // interrupted setup simply starts over.
    let path = state.vault.db_path();
    let _ = std::fs::remove_file(&path);
    {
        let conn = db::open(&path, &key).map_err(err)?;
        db::initialize(&conn).map_err(err)?;
    }
    state.vault.write_keys(&kf).map_err(err)?;
    state.open_db(&key)?;
    let _ = crate::households::set_last(state.vault.dir(), &state.vault.home());
    Ok(status_of(&state))
}

#[tauri::command]
pub async fn cancel_setup(state: State<'_, AppState>) -> Result<(), String> {
    state.lock_session().pending_setup = None;
    Ok(())
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, pin: String) -> Result<Status, String> {
    let pin = Zeroizing::new(pin);
    let key = state.vault.attempt(unix_now(), |kf| kf.unlock_with_pin(&pin)).map_err(err)?;
    state.open_db(&key)?;
    let _ = crate::households::set_last(state.vault.dir(), &state.vault.home());
    Ok(status_of(&state))
}

// ------------------------------------------------------------ several households on one computer (2026-12-10)

/// Only while nothing is open: no household unlocked, no setup half done.
fn signed_out(state: &AppState) -> Result<(), String> {
    let s = state.lock_session();
    if s.conn.is_some() || s.pending_setup.is_some() {
        return Err("Lock the app first: another household can be chosen only at sign-in.".into());
    }
    Ok(())
}

/// The sign-in screen's list: the households shown, and the one it is on.
#[tauri::command]
pub async fn sign_in_households(state: State<'_, AppState>) -> Result<crate::households::SignIn, String> {
    Ok(crate::households::sign_in(state.vault.dir(), &state.vault.home()))
}

/// Choose a household from the list.
#[tauri::command]
pub async fn household_choose(state: State<'_, AppState>, id: String) -> Result<Status, String> {
    signed_out(&state)?;
    let dir = crate::households::choose(state.vault.dir(), &id)?;
    state.shutdown();
    state.vault.switch_to(dir).map_err(err)?;
    Ok(status_of(&state))
}

/// A household not on the list, by its name.
#[tauri::command]
pub async fn household_choose_by_name(state: State<'_, AppState>, name: String) -> Result<Status, String> {
    signed_out(&state)?;
    let (_, dir) = crate::households::choose_by_name(state.vault.dir(), &name)?;
    state.shutdown();
    state.vault.switch_to(dir).map_err(err)?;
    Ok(status_of(&state))
}

/// Add a household on this computer: it is set up next, with its own PIN and recovery key.
#[tauri::command]
pub async fn household_add(state: State<'_, AppState>, label: String, listed: bool) -> Result<Status, String> {
    signed_out(&state)?;
    let (_, dir) = crate::households::add(state.vault.dir(), &label, listed)?;
    state.shutdown();
    state.vault.switch_to(dir).map_err(err)?;
    Ok(status_of(&state))
}

/// Setup of an added household cancelled: back to the last household signed in to.
#[tauri::command]
pub async fn household_back(state: State<'_, AppState>) -> Result<Status, String> {
    state.lock_session().pending_setup = None;
    signed_out(&state)?;
    let root = state.vault.dir().to_path_buf();
    let here = crate::households::sign_in(&root, &state.vault.home()).current.id;
    crate::households::discard_unset(&root, &here)?;
    state.vault.switch_to(crate::households::current_dir(&root)).map_err(err)?;
    Ok(status_of(&state))
}

// ------------------------------------------------------------ moving to a new device (2026-12-10, src/moving.rs)

fn move_notify(app: &tauri::AppHandle) -> std::sync::Arc<dyn Fn(&crate::moving::Progress) + Send + Sync> {
    let app = app.clone();
    std::sync::Arc::new(move |p: &crate::moving::Progress| {
        use tauri::Emitter;
        let _ = app.emit("move-progress", p);
    })
}

fn incoming_path(state: &AppState) -> PathBuf {
    state.vault.dir().join(format!("incoming.{}", backup::EXTENSION))
}
fn outgoing_path(state: &AppState) -> PathBuf {
    state.vault.dir().join(format!("outgoing.{}", backup::EXTENSION))
}

fn stop_moving(state: &AppState) {
    if let Some(h) = state.moving.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
    let _ = std::fs::remove_file(outgoing_path(state));
}

/// The new computer (sign-in › Upload Data from Old Device): wait for the old one. Returns the code to show.
#[tauri::command]
pub async fn move_receive_start(app: tauri::AppHandle, state: State<'_, AppState>, way: crate::moving::Way) -> Result<String, String> {
    signed_out(&state)?;
    stop_moving(&state);
    let into = incoming_path(&state);
    let _ = std::fs::remove_file(&into);
    let code = crate::moving::new_code();
    let h = crate::moving::receive(way, code.clone(), into, state.move_progress.clone(), move_notify(&app), crate::community::nearby::GROUP, crate::moving::PORT, crate::moving::OPEN_FOR)?;
    *state.moving.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    Ok(code)
}

/// The old computer (Settings › Move to a new device): make the household's backup file and send it to the
/// computer showing this code.
#[tauri::command]
pub async fn move_send_start(app: tauri::AppHandle, state: State<'_, AppState>, way: crate::moving::Way, code: String) -> Result<(), String> {
    state.not_in_practice()?;
    stop_moving(&state);
    let file = outgoing_path(&state);
    let keys = state.vault.read_keys().map_err(err)?;
    let db_path = state.vault.db_path();
    state.with_db(|c| {
        let schema = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map_err(err)? as usize;
        backup::write(&file, &db_path, &keys, schema, &db::now_iso(), env!("CARGO_PKG_VERSION")).map_err(err)?;
        Ok(())
    })?;
    match crate::moving::send(way, &code, file, state.move_progress.clone(), move_notify(&app), crate::community::nearby::GROUP, crate::moving::PORT, crate::moving::OPEN_FOR) {
        Ok(h) => {
            *state.moving.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(outgoing_path(&state));
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn move_progress(state: State<'_, AppState>) -> Result<crate::moving::Progress, String> {
    Ok(state.move_progress.lock().unwrap_or_else(|e| e.into_inner()).clone())
}

/// Close the window: nothing listens after this, and the old computer's sent file is removed.
#[tauri::command]
pub async fn move_stop(state: State<'_, AppState>) -> Result<(), String> {
    stop_moving(&state);
    Ok(())
}

/// The new computer: open the moved household (received, or a file from a USB stick) with its PIN from the old
/// device, or with its recovery key and a new PIN. A computer already in use gets it as another household beside
/// its own (several households, plan 7); nothing here is replaced.
#[tauri::command]
pub async fn move_open(state: State<'_, AppState>, path: Option<String>, secret: String, new_pin: Option<String>) -> Result<Status, String> {
    signed_out(&state)?;
    let secret = Zeroizing::new(secret);
    let new_pin = new_pin.map(Zeroizing::new);
    if let Some(p) = &new_pin {
        crypto::validate_pin(p).map_err(err)?;
    }
    let path = path.map(PathBuf::from).unwrap_or_else(|| incoming_path(&state));
    let opened = backup::read(&path).map_err(err)?;
    let key = state
        .vault
        .attempt_with(unix_now(), &opened.header.keys, |kf| if new_pin.is_some() { kf.unlock_with_recovery(&secret) } else { kf.unlock_with_pin(&secret) })
        .map_err(err)?;
    let summary = backup::inspect(&opened, &key, &state.vault.dir().join("restore.scratch"), db::schema_version()).map_err(err)?;
    if summary.schema == "newer" {
        return Err(backup::BackupError::Newer.to_string());
    }
    let mut keys = opened.header.keys.clone();
    if let Some(p) = &new_pin {
        keys.set_pin(&key, p, state.pin_kdf).map_err(err)?;
    }
    stop_moving(&state);
    let root = state.vault.dir().to_path_buf();
    if state.vault.is_set_up() {
        // Beside the household already here: its own folder, under the name it had (or one near it).
        let base = summary.household.clone().unwrap_or_else(|| "Moved household".into());
        let mut made = None;
        for n in 1..50 {
            let label = if n == 1 { base.clone() } else { format!("{base} ({n})") };
            if let Ok((_, dir)) = crate::households::add(&root, &label, true) {
                made = Some(dir);
                break;
            }
        }
        let dir = made.ok_or("Could not add the household on this computer.")?;
        state.shutdown();
        state.vault.switch_to(dir).map_err(err)?;
    } else if let Some(name) = &summary.household {
        let _ = crate::households::rename(&root, &state.vault.home(), name, true);
    }
    backup::put_in_place(&state.vault, &opened, &keys, &db::now_iso()).map_err(err)?;
    state.open_db(&key)?;
    let _ = crate::households::set_last(&root, &state.vault.home());
    if path == incoming_path(&state) {
        let _ = std::fs::remove_file(&path);
    }
    state.with_db(|c| db::log_change(c, "backup", None, "restored", &format!("Moved here from another device (its data as of {})", summary.made)).map_err(err))?;
    Ok(status_of(&state))
}

/// The old computer, after the move, when the household chooses not to keep a copy: its PIN again, then this
/// household's data is removed from this computer (other households here are untouched).
#[tauri::command]
pub async fn move_remove_here(app: tauri::AppHandle, state: State<'_, AppState>, pin: String) -> Result<Status, String> {
    state.not_in_practice()?;
    let pin = Zeroizing::new(pin);
    state.vault.attempt(unix_now(), |kf| kf.unlock_with_pin(&pin)).map_err(err)?;
    stop_moving(&state);
    state.lock_all();
    close_table_window(&app);
    {
        let mut s = state.lock_session();
        s.opened = false; // no session-close copy of a household that has left
    }
    let root = state.vault.dir().to_path_buf();
    let home = state.vault.home();
    crate::households::forget(&root, &home)?;
    state.vault.switch_to(crate::households::current_dir(&root)).map_err(err)?;
    // The main window goes to sign-in (or setup, when no household is left), as when Windows locks.
    use tauri::Emitter;
    let _ = app.emit("app-locked", status_of(&state));
    Ok(status_of(&state))
}

/// Settings › This household on this computer: the name shown at sign-in, and whether it is listed.
#[tauri::command]
pub async fn household_rename(state: State<'_, AppState>, label: String, listed: bool) -> Result<crate::households::Shown, String> {
    if state.lock_session().conn.is_none() {
        return Err("The app is locked. Unlock it first.".into());
    }
    crate::households::rename(state.vault.dir(), &state.vault.home(), &label, listed)
}

/// Forgotten PIN: unlock with the printed recovery key and choose a new PIN.
/// The recovery key itself stays valid.
#[tauri::command]
pub async fn recover(state: State<'_, AppState>, recovery_key: String, new_pin: String) -> Result<Status, String> {
    let (rec, new_pin) = (Zeroizing::new(recovery_key), Zeroizing::new(new_pin));
    crypto::validate_pin(&new_pin).map_err(err)?;
    let key = state.vault.attempt(unix_now(), |kf| kf.unlock_with_recovery(&rec)).map_err(err)?;
    let mut kf = state.vault.read_keys().map_err(err)?;
    kf.set_pin(&key, &new_pin, state.pin_kdf).map_err(err)?;
    state.vault.write_keys(&kf).map_err(err)?;
    state.open_db(&key)?;
    let _ = crate::households::set_last(state.vault.dir(), &state.vault.home());
    state.with_db(|c| db::log_change(c, "security", None, "updated", "PIN reset using the recovery key").map_err(err))?;
    Ok(status_of(&state))
}

#[tauri::command]
pub async fn lock(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Status, String> {
    state.lock_all();
    close_table_window(&app);
    Ok(status_of(&state))
}

/// Locked by Windows itself (sleep, standby, Windows key + L): the same as pressing Lock, and the
/// main window is told so it shows the unlock screen (author, 2026-12-04, review finding 1).
pub fn lock_from_system(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let state = app.state::<AppState>();
    if state.lock_session().conn.is_none() {
        return; // already locked, or not set up yet
    }
    state.lock_all();
    close_table_window(app);
    let _ = app.emit("app-locked", status_of(&state));
}

/// The Table's own window, and the second window (aside), go with the lock.
fn close_table_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    for label in ["table", "aside"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.destroy();
        }
    }
}

impl AppState {
    /// Lock everything: the Table and Meet nearby stop (Wi-Fi and Bluetooth with them), kids'
    /// mode ends (unlocking needs the PIN), and the database closes.
    pub fn lock_all(&self) {
        self.stop_links();
        *self.kids.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let mut s = self.lock_session();
        s.conn = None;
        s.practice = None;
        // A new recovery key not yet confirmed is dropped: the old printout keeps working.
        s.pending_recovery = None;
    }

    /// Stop the Table and Meet nearby: their connections, Wi-Fi and Bluetooth.
    pub fn stop_links(&self) {
        self.close_table();
        if let Some(h) = self.nearby.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.stop();
        }
    }
}

#[tauri::command]
pub async fn change_pin(state: State<'_, AppState>, current: String, new_pin: String) -> Result<(), String> {
    state.not_in_practice()?;
    state.change_pin(&Zeroizing::new(current), &Zeroizing::new(new_pin))
}

/// Step 1 of replacing the recovery key: confirm the PIN, get a new key to print.
/// Nothing changes until `confirm_new_recovery_key`.
#[tauri::command]
pub async fn begin_new_recovery_key(state: State<'_, AppState>, pin: String) -> Result<String, String> {
    state.not_in_practice()?;
    state.begin_new_recovery_key(&Zeroizing::new(pin))
}

/// Step 2: the new key was printed and confirmed. The old printout stops working.
#[tauri::command]
pub async fn confirm_new_recovery_key(state: State<'_, AppState>) -> Result<(), String> {
    state.not_in_practice()?;
    state.confirm_new_recovery_key()
}

impl AppState {
    fn change_pin(&self, current: &str, new_pin: &str) -> Result<(), String> {
        self.with_db(|_| Ok(()))?; // must be unlocked
        crypto::validate_pin(new_pin).map_err(err)?;
        let key = self.vault.attempt(unix_now(), |kf| kf.unlock_with_pin(current)).map_err(err)?;
        let mut kf = self.vault.read_keys().map_err(err)?;
        kf.set_pin(&key, new_pin, self.pin_kdf).map_err(err)?;
        self.vault.write_keys(&kf).map_err(err)?;
        self.with_db(|c| db::log_change(c, "security", None, "updated", "PIN changed").map_err(err))
    }

    fn begin_new_recovery_key(&self, pin: &str) -> Result<String, String> {
        self.with_db(|_| Ok(()))?;
        let key = self.vault.attempt(unix_now(), |kf| kf.unlock_with_pin(pin)).map_err(err)?;
        let rec = crypto::new_recovery_key().map_err(err)?;
        let mut kf = self.vault.read_keys().map_err(err)?;
        kf.set_recovery(&key, &rec, self.recovery_kdf).map_err(err)?;
        self.lock_session().pending_recovery = Some(kf.recovery);
        Ok(rec.to_string())
    }

    fn confirm_new_recovery_key(&self) -> Result<(), String> {
        self.with_db(|_| Ok(()))?; // must be unlocked
        let recovery = self.lock_session().pending_recovery.take().ok_or("No new recovery key is waiting.")?;
        // The key file as it is now (the PIN may have changed since step 1): only the recovery part is replaced.
        let mut kf = self.vault.read_keys().map_err(err)?;
        kf.recovery = recovery;
        self.vault.write_keys(&kf).map_err(err)?;
        self.with_db(|c| db::log_change(c, "security", None, "updated", "New recovery key issued; the previous one no longer works").map_err(err))
    }
}

#[tauri::command]
pub async fn cancel_new_recovery_key(state: State<'_, AppState>) -> Result<(), String> {
    state.lock_session().pending_recovery = None;
    Ok(())
}

#[tauri::command]
pub async fn recent_changes(state: State<'_, AppState>, limit: Option<u32>) -> Result<Vec<db::ChangeRow>, String> {
    state.with_db(|c| db::change_log(c, limit).map_err(err))
}

/// Write the change history to a CSV file the user chose in the Save dialog.
#[tauri::command]
pub async fn export_change_log(state: State<'_, AppState>, path: String) -> Result<usize, String> {
    let path = PathBuf::from(path);
    state.with_db(|c| {
        let rows = db::change_log(c, None).map_err(err)?;
        let n = crate::export::write_csv(
            &path,
            &["occurred_at", "entity", "entity_id", "action", "summary"],
            rows.into_iter().map(|r| vec![r.occurred_at, r.entity, r.entity_id.unwrap_or_default(), r.action, r.summary]),
        )
        .map_err(err)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        db::log_change(c, "change_log", None, "exported", &format!("Change history exported to CSV ({name}, {n} rows)")).map_err(err)?;
        Ok(n)
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub build_date: &'static str,
    pub data_dir: String,
    pub backups_dir: String,
}

/// The author's donation page (author, 2026-12-04). The app never fetches it: pressing the link
/// on About hands this one fixed address to the household's web browser, and nothing else.
pub const DONATION_PAGE: &str = "https://www.buymeacoffee.com/peterlongo";

#[tauri::command]
pub async fn open_donation_page() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", DONATION_PAGE])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Could not open the web browser: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    Ok(AppInfo {
        name: "Adjuvandum",
        version: env!("CARGO_PKG_VERSION"),
        build_date: env!("ADJ_BUILD_DATE"),
        data_dir: state.vault.dir().display().to_string(),
        backups_dir: state.vault.backups_dir().display().to_string(),
    })
}

// ------------------------------------------------------------- Phase 10: backup and restore

use crate::backup;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupState {
    /// When a backup file was last made, and where it went.
    pub last_made: Option<String>,
    pub last_place: Option<String>,
    /// When a backup was last checked with the recovery key (the drill).
    pub last_drill: Option<String>,
    pub drill_summary: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMade {
    pub path: String,
    pub size_bytes: u64,
    /// Set when the file landed on the same drive as the app's data.
    pub same_drive: bool,
}

fn meta(c: &Connection, key: &str) -> Option<String> {
    c.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0)).ok()
}
fn set_meta(c: &Connection, key: &str, value: &str) -> Result<(), String> {
    c.execute("INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [key, value])
        .map(|_| ())
        .map_err(err)
}

#[tauri::command]
pub async fn backup_state(state: State<'_, AppState>) -> Result<BackupState, String> {
    state.with_db(|c| {
        Ok(BackupState {
            last_made: meta(c, "backup_last_made"),
            last_place: meta(c, "backup_last_place"),
            last_drill: meta(c, "backup_last_drill"),
            drill_summary: meta(c, "backup_drill_summary"),
        })
    })
}

/// Settings › Make a backup: one encrypted file, to a stick.
#[tauri::command]
pub async fn make_backup(state: State<'_, AppState>, path: String) -> Result<BackupMade, String> {
    state.not_in_practice()?;
    let target = PathBuf::from(&path);
    let made = db::now_iso();
    let keys = state.vault.read_keys().map_err(err)?;
    let db_path = state.vault.db_path();
    let size = state.with_db(|c| {
        // Holding the database lock: no change is half written while the file is copied.
        let schema = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map_err(err)? as usize;
        let size = backup::write(&target, &db_path, &keys, schema, &made, env!("CARGO_PKG_VERSION")).map_err(err)?;
        set_meta(c, "backup_last_made", &made)?;
        set_meta(c, "backup_last_place", &path)?;
        db::log_change(c, "backup", None, "created", &format!("Backup made: {path}")).map_err(err)?;
        Ok(size)
    })?;
    Ok(BackupMade { path, size_bytes: size, same_drive: backup::same_drive(&target, state.vault.dir()) })
}

fn open_backup(state: &AppState, path: &str, recovery: &str) -> Result<(backup::Opened, DbKey), String> {
    let opened = backup::read(std::path::Path::new(path)).map_err(err)?;
    let key = state
        .vault
        .attempt_with(unix_now(), &opened.header.keys, |kf| kf.unlock_with_recovery(recovery))
        .map_err(|e| match e {
            crate::vault::AttemptError::Wrong(n) => format!("{} {n} tries left before a 5-minute wait.", backup::BackupError::WrongKey),
            other => other.to_string(),
        })?;
    Ok((opened, key))
}

/// Before a restore: what the backup holds and whose it is, so the screen can ask plainly
/// before anything is replaced. Nothing is written (not even the drill record).
#[tauri::command]
pub async fn preview_backup(state: State<'_, AppState>, path: String, recovery: String) -> Result<backup::Summary, String> {
    let recovery = Zeroizing::new(recovery);
    let (opened, key) = open_backup(&state, &path, &recovery)?;
    backup::inspect(&opened, &key, &state.vault.dir().join("preview.scratch"), db::schema_version()).map_err(err)
}

/// The household's data that restores set aside (backups\before-restore), newest first.
#[tauri::command]
pub async fn kept_copies(state: State<'_, AppState>) -> Result<Vec<backup::KeptCopy>, String> {
    Ok(backup::kept_copies(&state.vault.backups_dir()))
}

/// Open a kept copy with the PIN or recovery key it had before it was replaced.
fn open_kept(state: &AppState, stamp: &str, secret: &str) -> Result<(backup::Opened, DbKey), String> {
    let path = backup::kept_path(&state.vault.backups_dir(), stamp).map_err(err)?;
    let opened = backup::read(&path).map_err(err)?;
    let key = state
        .vault
        .attempt_with(unix_now(), &opened.header.keys, |kf| kf.unlock_with_pin(secret).or_else(|e| kf.unlock_with_recovery(secret).map_err(|_| e)))
        .map_err(|e| match e {
            crate::vault::AttemptError::Wrong(n) => format!(
                "That does not open this copy. Use the PIN (or recovery key) it had before the restore. {n} tries left before a 5-minute wait."
            ),
            other => other.to_string(),
        })?;
    Ok((opened, key))
}

/// Bring back, step 1: whose data a kept copy is and what it holds. Nothing changes.
#[tauri::command]
pub async fn check_kept(state: State<'_, AppState>, stamp: String, secret: String) -> Result<backup::Summary, String> {
    let secret = Zeroizing::new(secret);
    let (opened, key) = open_kept(&state, &stamp, &secret)?;
    backup::inspect(&opened, &key, &state.vault.dir().join("preview.scratch"), db::schema_version()).map_err(err)
}

/// Bring back, step 2: put a kept copy back in place. The data here now is kept in its
/// turn (before-restore, under today's time), so this can be undone the same way. The
/// copy keeps its own PIN and recovery key.
#[tauri::command]
pub async fn bring_back_kept(state: State<'_, AppState>, stamp: String, secret: String) -> Result<Status, String> {
    state.not_in_practice()?;
    let secret = Zeroizing::new(secret);
    let (opened, key) = open_kept(&state, &stamp, &secret)?;
    let summary = backup::inspect(&opened, &key, &state.vault.dir().join("restore.scratch"), db::schema_version()).map_err(err)?;
    if summary.schema == "newer" {
        return Err(backup::BackupError::Newer.to_string());
    }
    {
        let mut s = state.lock_session();
        s.conn = None;
        s.pending_setup = None;
    }
    let keys = opened.header.keys.clone();
    backup::put_in_place(&state.vault, &opened, &keys, &db::now_iso()).map_err(err)?;
    backup::forget_kept(&state.vault.backups_dir(), &stamp).map_err(err)?;
    state.open_db(&key)?;
    state.with_db(|c| {
        db::log_change(c, "backup", None, "restored", &format!("Brought back the data a restore replaced on {}", summary.made)).map_err(err)
    })?;
    Ok(status_of(&state))
}

/// The restore drill: open a backup with the recovery key in a scratch copy, check every
/// page, and say what it holds. The household's own data is not touched.
#[tauri::command]
pub async fn check_backup(state: State<'_, AppState>, path: String, recovery: String) -> Result<backup::Summary, String> {
    let recovery = Zeroizing::new(recovery);
    let (opened, key) = open_backup(&state, &path, &recovery)?;
    let scratch = state.vault.dir().join("drill.scratch");
    let s = backup::inspect(&opened, &key, &scratch, db::schema_version()).map_err(err)?;
    // Unlocked (Settings): remember the drill. On the unlock screen there is nowhere to write it.
    let _ = state.with_db(|c| {
        let line = format!(
            "Backup of {} checked: {} people, {} items, {} lots, {} photos; sound",
            &s.made[..s.made.len().min(10)], s.people, s.products, s.lots, s.photos
        );
        set_meta(c, "backup_last_drill", &db::now_iso())?;
        set_meta(c, "backup_drill_summary", &line)?;
        db::log_change(c, "backup", None, "checked", &line).map_err(err)
    });
    Ok(s)
}

/// Restore from a backup (setup or unlock screen): the recovery key that was current when
/// the backup was made, and a new PIN. The data it replaces is kept in backups\before-restore.
#[tauri::command]
pub async fn restore_backup(state: State<'_, AppState>, path: String, recovery: String, new_pin: String) -> Result<Status, String> {
    state.not_in_practice()?;
    let (recovery, new_pin) = (Zeroizing::new(recovery), Zeroizing::new(new_pin));
    crypto::validate_pin(&new_pin).map_err(err)?;
    let (opened, key) = open_backup(&state, &path, &recovery)?;
    let scratch = state.vault.dir().join("restore.scratch");
    let summary = backup::inspect(&opened, &key, &scratch, db::schema_version()).map_err(err)?;
    if summary.schema == "newer" {
        return Err(backup::BackupError::Newer.to_string());
    }
    let mut keys = opened.header.keys.clone();
    keys.set_pin(&key, &new_pin, state.pin_kdf).map_err(err)?;
    // Close the database if it is open; keep any pending setup from writing over the restore.
    {
        let mut s = state.lock_session();
        s.conn = None;
        s.pending_setup = None;
    }
    backup::put_in_place(&state.vault, &opened, &keys, &db::now_iso()).map_err(err)?;
    state.open_db(&key)?;
    state.with_db(|c| {
        db::log_change(c, "backup", None, "restored", &format!("Restored from the backup made {}; new PIN set", summary.made)).map_err(err)
    })?;
    Ok(status_of(&state))
}

// ------------------------------------------------------------- Phase 10: newer public data

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataUpdates {
    /// The Foundation Foods release in use now, and the one built into this version.
    pub usda_in_use: String,
    pub usda_built_in: String,
    /// A newer table saved by a check, used from the next start.
    pub usda_waiting: Option<String>,
    pub last_checked: Option<String>,
    pub last_report: Option<crate::updates::UsdaReport>,
    pub radio_downloaded_on: Option<String>,
    /// Every check, newest first (the last 30): USDA and radio, with what came of it.
    pub history: Vec<CheckRecord>,
}

/// One press of Check for newer data or Download radio data, and what came of it.
#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CheckRecord {
    pub on: String,
    /// "USDA foods" or "Radio stations".
    pub source: String,
    /// updated, up_to_date, partly (some sources kept their old data), format_changed
    /// (old data kept) or failed (could not connect; old data kept).
    pub status: String,
    pub message: String,
}

const CHECKS_KEPT: usize = 30;

fn record_check(c: &Connection, on: &str, source: &str, status: &str, message: &str) -> Result<(), String> {
    let mut list: Vec<CheckRecord> = meta(c, "update_checks").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    list.insert(0, CheckRecord { on: on.into(), source: source.into(), status: status.into(), message: message.into() });
    list.truncate(CHECKS_KEPT);
    set_meta(c, "update_checks", &serde_json::to_string(&list).map_err(err)?)?;
    crate::db::log_change(c, "household_setting", None, "saved", &format!("{source} check: {status}")).map_err(err)
}

fn data_updates(state: &AppState, c: &Connection) -> DataUpdates {
    let in_use = crate::usda::release();
    let waiting = std::fs::read_to_string(crate::usda::downloaded_path(state.vault.dir()))
        .ok()
        .and_then(|t| crate::usda::release_of(&t))
        .filter(|r| *r != in_use && r.as_str() > crate::usda::BUILT_IN_RELEASE);
    DataUpdates {
        usda_in_use: in_use,
        usda_built_in: crate::usda::BUILT_IN_RELEASE.to_string(),
        usda_waiting: waiting,
        last_checked: meta(c, "usda_last_checked"),
        last_report: meta(c, "usda_last_report").and_then(|s| serde_json::from_str(&s).ok()),
        radio_downloaded_on: c.query_row("SELECT value FROM household_setting WHERE key = 'radio_downloaded_on'", [], |r| r.get(0)).ok(),
        history: meta(c, "update_checks").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
    }
}

#[tauri::command]
pub async fn data_updates_state(state: State<'_, AppState>) -> Result<DataUpdates, String> {
    state.with_db(|c| Ok(data_updates(&state, c)))
}

/// Settings › Newer public data › Check for newer data: pressed by the household only.
/// Asks USDA for the newest Foundation Foods; if newer, downloads it, checks its layout,
/// builds the table and reports how it moves the household's items. A newer table is
/// saved beside the database (public data, nothing of the household's) and used from
/// the next start. A changed layout keeps the old table and says so.
#[tauri::command]
pub async fn check_newer_data(state: State<'_, AppState>, today: String) -> Result<DataUpdates, String> {
    // Compare against whatever is newest here: in use, or already waiting for a restart.
    let current = {
        let w = std::fs::read_to_string(crate::usda::downloaded_path(state.vault.dir())).ok().and_then(|t| crate::usda::release_of(&t));
        let in_use = crate::usda::release();
        w.filter(|w| *w > in_use).unwrap_or(in_use)
    };
    let cur = current.clone();
    let fetched = match tauri::async_runtime::spawn_blocking(move || crate::updates::fetch_usda(&cur)).await.map_err(|e| e.to_string())? {
        Ok(f) => f,
        Err(e) => {
            let m = err(e);
            let _ = state.with_db(|c| record_check(c, &today, "USDA foods", "failed", &format!("{m} The food data you have stays in use.")));
            return Err(m);
        }
    };
    let dir = state.vault.dir().to_path_buf();
    state.with_db(|c| {
        let (report, text) = crate::updates::prepare(c, &current, &fetched).map_err(err)?;
        if let Some(text) = text {
            let p = crate::usda::downloaded_path(&dir);
            std::fs::create_dir_all(p.parent().expect("folder")).map_err(err)?;
            let part = p.with_extension("partial");
            std::fs::write(&part, text).map_err(err)?;
            std::fs::rename(&part, &p).map_err(err)?;
        }
        set_meta(c, "usda_last_checked", &today)?;
        set_meta(c, "usda_last_report", &serde_json::to_string(&report).map_err(err)?)?;
        record_check(c, &today, "USDA foods", &report.status, &report.message)?;
        Ok(data_updates(&state, c))
    })
}

// ------------------------------------------------------------- Phase 10: motion and sound

/// Is Windows battery saver on? Asked when the window opens or comes back into view,
/// never on a timer. Motion and action sounds rest while it is (spec, "Motion and sound").
#[tauri::command]
pub async fn power_saver() -> Result<bool, String> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        // SAFETY: GetSystemPowerStatus only writes into the struct we pass.
        if unsafe { GetSystemPowerStatus(&mut s) }.is_ok() {
            return Ok(s.SystemStatusFlag == 1);
        }
    }
    Ok(false)
}

// ------------------------------------------------------------- Phase 10: kids' mode

use crate::kids;

/// Open the Kids' corner for all the household's children under 14 (sidebar button).
#[tauri::command]
pub async fn kids_start(app: tauri::AppHandle, state: State<'_, AppState>, today: String) -> Result<Status, String> {
    let names = state.with_db(|c| {
        let ids = kids::children(c, &today).map_err(err)?;
        ids.iter().map(|id| kids::check_child(c, id, &today).map(|(n, _)| n).map_err(err)).collect::<Result<Vec<_>, _>>()
    })?;
    if names.is_empty() {
        return Err(format!(
            "No one in the household is under {}. Kids' corner shows children under {} whose birth date is on the Household page.",
            kids::UNDER,
            kids::UNDER
        ));
    }
    state.with_db(|c| db::log_change(c, "kids", None, "opened", &format!("Kids' corner opened for {}", names.join(", "))).map_err(err))?;
    // A child must not reach the Table or Meet nearby: both stop, and the Table's window closes.
    state.stop_links();
    close_table_window(&app);
    *state.kids.lock().unwrap_or_else(|e| e.into_inner()) = Some("all".into());
    Ok(status_of(&state))
}

fn kids_or_refuse(state: &AppState) -> Result<(), String> {
    state.kid().map(|_| ()).ok_or_else(|| "Kids' corner is not open.".to_string())
}

#[tauri::command]
pub async fn kids_page(state: State<'_, AppState>, today: String) -> Result<Vec<kids::KidsPage>, String> {
    kids_or_refuse(&state)?;
    state.with_db_any(|c| kids::pages(c, &today).map_err(err))
}

/// A child marks one of their own chores done (check_child: only a child under 14).
#[tauri::command(rename_all = "camelCase")]
pub async fn kids_chore_done(state: State<'_, AppState>, person_id: String, task_id: String, today: String) -> Result<Vec<kids::KidsPage>, String> {
    kids_or_refuse(&state)?;
    state.with_db_any(|c| {
        kids::chore_done(c, &person_id, &task_id, &today).map_err(err)?;
        kids::pages(c, &today).map_err(err)
    })
}

#[tauri::command(rename_all = "camelCase")]
pub async fn kids_practiced(state: State<'_, AppState>, person_id: String, skill: String, today: String) -> Result<Vec<kids::KidsPage>, String> {
    kids_or_refuse(&state)?;
    state.with_db_any(|c| {
        kids::practiced(c, &person_id, &skill, &today).map_err(err)?;
        kids::pages(c, &today).map_err(err)
    })
}

/// Leave kids' mode: a grown-up's PIN (wrong tries count toward the lockout).
#[tauri::command]
pub async fn kids_leave(state: State<'_, AppState>, pin: String) -> Result<Status, String> {
    let pin = Zeroizing::new(pin);
    kids_or_refuse(&state)?;
    state.vault.attempt(unix_now(), |kf| kf.unlock_with_pin(&pin)).map_err(err)?;
    *state.kids.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(status_of(&state))
}

// ------------------------------------------------------------- Phase 1: inventory
//
// `today` is the household's local date (YYYY-MM-DD), sent by the interface,
// so burn rates and ages follow the household's calendar, not UTC.

use crate::household::{self, PersonInput};
use crate::inventory::{self, views, LotInput, ProductInput, Split};

// ------------------------------------------------------------ Inventory › Meals (author, 2026-12-05)

use crate::inventory::meals;

#[tauri::command]
pub async fn meals_view(state: State<'_, AppState>, date: String, today: String) -> Result<meals::MealsView, String> {
    state.with_db(|c| meals::view(c, &date, &today).map_err(err))
}

#[tauri::command]
pub async fn meal_preview(state: State<'_, AppState>, parts: Vec<meals::PartInput>, person_ids: Vec<String>, today: String) -> Result<meals::Plate, String> {
    state.with_db(|c| meals::preview(c, &parts, &person_ids, &today).map_err(err))
}

#[tauri::command]
pub async fn meal_save(state: State<'_, AppState>, id: Option<String>, input: meals::MealInput) -> Result<String, String> {
    state.with_db(|c| meals::save(c, id.as_deref(), &input).map_err(err))
}

#[tauri::command]
pub async fn meal_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| meals::delete(c, &id).map_err(err))
}

#[tauri::command]
pub async fn meal_log(state: State<'_, AppState>, input: meals::LogInput) -> Result<String, String> {
    state.with_db(|c| meals::log(c, &input).map_err(err))
}

#[tauri::command]
pub async fn meal_undo(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| meals::undo(c, &id).map_err(err))
}

#[tauri::command]
pub async fn meals_week(state: State<'_, AppState>, today: String) -> Result<meals::Stretch, String> {
    state.with_db(|c| meals::week(c, &today).map_err(err))
}

#[tauri::command]
pub async fn meal_logged(state: State<'_, AppState>, id: String) -> Result<meals::Logged, String> {
    state.with_db(|c| meals::logged(c, &id).map_err(err))
}

#[tauri::command]
pub async fn meal_modify(state: State<'_, AppState>, id: String, input: meals::LogInput) -> Result<String, String> {
    state.with_db(|c| meals::modify(c, &id, &input).map_err(err))
}

// ------------------------------------------------------------ Inventory › Fuel & Heating (author, 2026-12-05)

#[tauri::command]
pub async fn stoves_set_elevation(state: State<'_, AppState>, feet: Option<f64>) -> Result<(), String> {
    state.with_db(|c| crate::inventory::stoves::set_own_elevation(c, feet).map_err(err))
}

#[tauri::command]
pub async fn stoves_view(state: State<'_, AppState>) -> Result<crate::inventory::stoves::StovesView, String> {
    state.with_db(|c| crate::inventory::stoves::view(c).map_err(err))
}

#[tauri::command]
pub async fn stove_save(state: State<'_, AppState>, id: Option<String>, input: crate::inventory::stoves::StoveInput) -> Result<String, String> {
    state.with_db(|c| crate::inventory::stoves::save(c, id.as_deref(), &input).map_err(err))
}

/// Fuel & Heating › Burners › Add (author, 2026-12-10): a new stove, heater or light becomes an Inventory product.
#[tauri::command]
pub async fn burner_add(state: State<'_, AppState>, input: crate::inventory::stoves::StoveInput, today: String) -> Result<String, String> {
    state.with_db(|c| crate::inventory::stoves::add_as_product(c, &input, &today).map_err(err))
}

/// The safe combination for a burner before it is saved (the screens prompt on an unsafe one).
#[tauri::command]
pub async fn burner_safety(burner: crate::inventory::safety::Burner) -> Result<crate::inventory::safety::Verdict, String> {
    Ok(crate::inventory::safety::check(&burner))
}

/// Add-on packs (author, 2026-12-07): read a pack file the person chose, never anything else.
fn read_pack(path: &str) -> Result<Vec<u8>, String> {
    let p = std::path::Path::new(path);
    let len = std::fs::metadata(p).map_err(|_| "That file cannot be opened. Choose it again.".to_string())?.len();
    if len > crate::inventory::addons::MAX_BYTES {
        return Err("The file is too large to be an Adjuvandum pack.".into());
    }
    std::fs::read(p).map_err(|_| "That file cannot be read. Choose it again.".into())
}

#[tauri::command]
pub async fn addon_preview(state: State<'_, AppState>, path: String) -> Result<crate::inventory::addons::Preview, String> {
    let bytes = read_pack(&path)?;
    state.with_db(|c| crate::inventory::addons::preview(c, &bytes).map_err(err))
}

#[tauri::command]
pub async fn addon_add(state: State<'_, AppState>, path: String, sha256: String) -> Result<crate::inventory::addons::PackInfo, String> {
    let bytes = read_pack(&path)?;
    state.with_db(|c| crate::inventory::addons::add(c, &bytes, &sha256).map_err(err))
}

#[tauri::command]
pub async fn addon_remove(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::inventory::addons::remove(c, &id).map_err(err))
}

#[tauri::command]
pub async fn stove_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::inventory::stoves::delete(c, &id).map_err(err))
}

/// Fuel & Heating (author, 2026-12-10): a burner In use or Stored, and how long it runs a day.
#[tauri::command]
pub async fn burner_set_use(state: State<'_, AppState>, id: String, stored: bool, minutes: Option<f64>, hours: Option<f64>) -> Result<(), String> {
    state.with_db(|c| crate::inventory::stoves::set_use(c, &id, stored, minutes, hours).map_err(err))
}

/// Fuel & Heating › 3. Stock and Use (author, 2026-12-13): a burner's fuel, where it runs and its setting.
#[tauri::command]
pub async fn burner_combine(
    state: State<'_, AppState>,
    id: String,
    row_id: String,
    place: Option<String>,
    setting: Option<String>,
    accept_risk: bool,
) -> Result<crate::inventory::safety::Verdict, String> {
    state.with_db(|c| crate::inventory::stoves::set_combo(c, &id, &row_id, place.as_deref(), setting.as_deref(), accept_risk).map_err(err))
}

/// Meals › 2. Burner (author, 2026-12-13): the fuel a meal's minutes on the flame take.
#[tauri::command]
pub async fn cook_fuel(state: State<'_, AppState>, id: String, minutes: f64) -> Result<crate::inventory::stoves::CookFuel, String> {
    state.with_db(|c| crate::inventory::stoves::cook_fuel(c, &id, minutes).map_err(err))
}

/// Fuel & Heating › 1. Fuel (author, 2026-12-13): fuel added here is an Inventory product too.
#[tauri::command]
pub async fn fuel_add(state: State<'_, AppState>, input: crate::inventory::stoves::FuelInput, today: String) -> Result<String, String> {
    state.with_db(|c| crate::inventory::stoves::add_fuel(c, &input, &today).map_err(err))
}

// ------------------------------------------------------------ Inventory › Water (author, 2026-11-30)

#[tauri::command]
pub async fn water_view(state: State<'_, AppState>, today: String) -> Result<crate::inventory::water::WaterView, String> {
    state.with_db(|c| crate::inventory::water::view(c, &today).map_err(err))
}

#[tauri::command]
pub async fn water_add(state: State<'_, AppState>, input: crate::inventory::water::AddWater) -> Result<String, String> {
    state.with_db(|c| crate::inventory::water::add(c, &input).map_err(err))
}

#[tauri::command]
pub async fn water_refilled(state: State<'_, AppState>, lot: String, on: String) -> Result<(), String> {
    state.with_db(|c| crate::inventory::water::refilled(c, &lot, &on).map_err(err))
}

#[tauri::command]
pub async fn water_set_filled(state: State<'_, AppState>, lot: String, gallons_each: f64) -> Result<(), String> {
    state.with_db(|c| crate::inventory::water::set_filled(c, &lot, gallons_each).map_err(err))
}

#[tauri::command]
pub async fn water_source_save(state: State<'_, AppState>, id: Option<String>, input: crate::inventory::water::SourceInput) -> Result<String, String> {
    state.with_db(|c| crate::inventory::water::save_source(c, id.as_deref(), &input).map_err(err))
}

#[tauri::command]
pub async fn water_source_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::inventory::water::delete_source(c, &id).map_err(err))
}

/// Library › Skills and roles: a page for each role, with its ladder (author, 2026-11-30).
#[tauri::command]
pub async fn role_pages(state: State<'_, AppState>) -> Result<Vec<crate::careers::pages::RolePage>, String> {
    state.with_db(|c| crate::careers::pages::pages(c).map_err(err))
}

// ------------------------------------------------------------ Inventory › Radio (author, 2026-11-30)

#[tauri::command]
pub async fn radio_view(state: State<'_, AppState>) -> Result<crate::radio::RadioView, String> {
    state.with_db(|c| crate::radio::view(c).map_err(err))
}

/// Pressed by the household (author, 2026-11-30). Each try is recorded in the update
/// history (Settings › Newer public data), including one that could not connect.
#[tauri::command]
pub async fn radio_download(state: State<'_, AppState>, today: String) -> Result<crate::radio::RadioView, String> {
    let (lat, lon, st) = state.with_db(|c| crate::radio::home_for_download(c).map_err(err))?;
    let d = match tauri::async_runtime::spawn_blocking(crate::radio::fetch_all).await.map_err(|e| e.to_string())? {
        Ok(d) => d,
        Err(e) => {
            let m = err(e);
            let _ = state.with_db(|c| record_check(c, &today, "Radio stations", "failed", &format!("{m} The stations you had are kept.")));
            return Err(m);
        }
    };
    keep_radio_near_home(&state, (lat, lon), st.as_deref(), &d, &today, "Downloaded", "Radio stations")
}

/// The files, from the internet or a stick: keep what is near home and record it in the update history.
fn keep_radio_near_home(
    state: &State<'_, AppState>,
    (lat, lon): (f64, f64),
    st: Option<&str>,
    d: &crate::radio::Downloads,
    today: &str,
    how: &str,
    what: &str,
) -> Result<crate::radio::RadioView, String> {
    let mut found = crate::radio::near((lat, lon), st, &d.noaa, &d.airports, &d.freqs);
    found.broadcast = crate::radio::near_broadcast((lat, lon), &d.am, &d.fm);
    state.with_db(|c| {
        let kept = crate::radio::store_from(c, &found, today, d.size(), how).map_err(err)?;
        let v = crate::radio::view(c).map_err(err)?;
        let note = v.download_note.clone().unwrap_or_default();
        record_check(c, today, what, if kept.is_empty() { "updated" } else { "partly" }, &note)?;
        Ok(v)
    })
}

/// Radio files by stick, on a computer WITH internet (author, 2026-12-04): download the same five public
/// files and write them, as they came, to the chosen stick. This computer's own stations do not change.
/// Pressed by the household only (the radio download's internet exception, CLAUDE.md).
#[tauri::command]
pub async fn radio_save_to_stick(folder: String, today: String) -> Result<String, String> {
    let d = tauri::async_runtime::spawn_blocking(crate::radio::fetch_all).await.map_err(|e| e.to_string())?.map_err(err)?;
    let dir = crate::radio::write_stick(std::path::Path::new(&folder), &d, &today).map_err(err)?;
    Ok(format!(
        "Saved the radio files (about {:.0} MB) to {}. On the computer without internet: Inventory › Radio › Load radio files from a stick.",
        d.size() as f64 / 1e6,
        dir.display()
    ))
}

/// Radio files by stick, on a computer WITHOUT internet: read them and keep what is near this home, as a
/// download would. Nothing is fetched.
#[tauri::command]
pub async fn radio_load_from_stick(state: State<'_, AppState>, folder: String, today: String) -> Result<crate::radio::RadioView, String> {
    let (lat, lon, st) = state.with_db(|c| crate::radio::home_for_download(c).map_err(err))?;
    let d = tauri::async_runtime::spawn_blocking(move || crate::radio::read_stick(std::path::Path::new(&folder)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)?;
    keep_radio_near_home(&state, (lat, lon), st.as_deref(), &d, &today, "Loaded from a stick", "Radio stations (from a stick)")
}

/// Mark a broadcast station from the state's EAS plan (LP-1, PEP...), or clear the mark.
#[tauri::command]
pub async fn radio_mark_eas(state: State<'_, AppState>, call: String, role: Option<String>) -> Result<crate::radio::RadioView, String> {
    state.with_db(|c| {
        crate::radio::mark_eas(c, &call, role.as_deref()).map_err(err)?;
        crate::radio::view(c).map_err(err)
    })
}

#[tauri::command]
pub async fn radio_gear_save(state: State<'_, AppState>, id: Option<String>, input: crate::radio::GearInput) -> Result<String, String> {
    state.with_db(|c| crate::radio::save_gear(c, id.as_deref(), &input).map_err(err))
}

#[tauri::command]
pub async fn radio_gear_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::radio::delete_gear(c, &id).map_err(err))
}

#[tauri::command]
pub async fn radio_custom_save(state: State<'_, AppState>, service: String, freq: f64, label: String, notes: Option<String>) -> Result<String, String> {
    state.with_db(|c| crate::radio::save_custom(c, &service, freq, &label, notes.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn radio_custom_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::radio::delete_custom(c, &id).map_err(err))
}

#[tauri::command]
pub async fn radio_set_county(state: State<'_, AppState>, same: String) -> Result<(), String> {
    state.with_db(|c| crate::radio::set_county(c, &same).map_err(err))
}

// ------------------------------------------------------------ Reports › Stewardship (author, 2026-11-30)

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StewardState {
    pub period_kind: String,
    pub next_from: String,
    pub next_to: String,
    pub open_count: Option<crate::stewardship::Count>,
    pub open_differences: Vec<crate::stewardship::OpenDifference>,
    pub reasons: Vec<(String, String)>,
    pub emergency: bool,
}

#[tauri::command]
pub async fn steward_state(state: State<'_, AppState>, today: String) -> Result<StewardState, String> {
    use crate::stewardship as st;
    state.with_db(|c| {
        let (kind, from, to) = st::next_period(c, &today).map_err(err)?;
        let open_count = match st::open_count(c).map_err(err)? {
            Some(id) => Some(st::count(c, &id, &today).map_err(err)?),
            None => None,
        };
        Ok(StewardState {
            period_kind: kind,
            next_from: from,
            next_to: to,
            open_count,
            open_differences: st::open_differences(c).map_err(err)?,
            reasons: st::COUNT_REASONS.iter().map(|(k, w)| (k.to_string(), w.to_string())).collect(),
            emergency: crate::emergency::is_active(c),
        })
    })
}

#[tauri::command]
pub async fn steward_set_period(state: State<'_, AppState>, kind: String) -> Result<(), String> {
    state.with_db(|c| crate::stewardship::set_period_kind(c, &kind).map_err(err))
}

#[tauri::command]
pub async fn steward_start_count(state: State<'_, AppState>, location: Option<String>, vital_only: bool, today: String) -> Result<String, String> {
    state.with_db(|c| crate::stewardship::start_count(c, location.as_deref(), vital_only, &today).map_err(err))
}

#[tauri::command]
pub async fn steward_set_counted(state: State<'_, AppState>, line: String, counted: Option<f64>, reason: Option<String>) -> Result<(), String> {
    state.with_db(|c| crate::stewardship::set_counted(c, &line, counted, reason.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn steward_post_count(state: State<'_, AppState>, id: String, agreed: Vec<String>, today: String) -> Result<String, String> {
    state.with_db(|c| crate::stewardship::post_count(c, &id, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn steward_cancel_count(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::stewardship::cancel_count(c, &id).map_err(err))
}

#[tauri::command]
pub async fn steward_settle(state: State<'_, AppState>, line: String, reason: String, agreed: Vec<String>, today: String) -> Result<String, String> {
    state.with_db(|c| crate::stewardship::settle(c, &line, &reason, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn steward_close(state: State<'_, AppState>, agreed: Vec<String>, note: Option<String>, today: String) -> Result<String, String> {
    state.with_db(|c| crate::stewardship::close(c, &agreed, note.as_deref(), &today).map_err(err))
}

#[tauri::command]
pub async fn categories(state: State<'_, AppState>) -> Result<Vec<views::Category>, String> {
    state.with_db(|c| views::categories(c).map_err(err))
}

#[tauri::command]
pub async fn template_fields(state: State<'_, AppState>, category_id: String, subcategory_id: Option<String>) -> Result<Vec<crate::templates::FieldDef>, String> {
    state.with_db(|c| crate::templates::fields_for(c, &category_id, subcategory_id.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String, kinds: Vec<String>) -> Result<Vec<views::Hit>, String> {
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    state.with_db(|c| views::search(c, &query, &kinds, 8).map_err(err))
}

#[tauri::command]
pub async fn catalog_entry(state: State<'_, AppState>, id: String) -> Result<views::CatalogEntry, String> {
    state.with_db(|c| views::catalog_entry(c, &id).map_err(err))
}

#[tauri::command]
pub async fn products(state: State<'_, AppState>, category_id: Option<String>, query: Option<String>, today: String) -> Result<Vec<views::ProductRow>, String> {
    state.with_db(|c| views::products(c, category_id.as_deref(), query.as_deref(), &today).map_err(err))
}

#[tauri::command]
pub async fn product_detail(state: State<'_, AppState>, id: String, today: String) -> Result<views::ProductDetail, String> {
    state.with_db(|c| views::product_detail(c, &id, &today).map_err(err))
}

/// Create New Entry and Quick save: the product, then its lots split across locations.
#[tauri::command]
pub async fn create_entry(state: State<'_, AppState>, product: ProductInput, lot: Option<LotInput>, splits: Vec<Split>) -> Result<String, String> {
    state.with_db(|c| inventory::create_entry(c, &product, lot.as_ref(), &splits).map_err(err))
}

#[tauri::command]
pub async fn update_product(state: State<'_, AppState>, id: String, product: ProductInput) -> Result<(), String> {
    state.with_db(|c| views::update_product(c, &id, &product).map_err(err))
}

#[tauri::command]
pub async fn add_lots(state: State<'_, AppState>, product_id: String, lot: LotInput, splits: Vec<Split>) -> Result<Vec<String>, String> {
    state.with_db(|c| inventory::add_lots(c, &product_id, &lot, &splits).map_err(err))
}

#[tauri::command]
pub async fn reduce_stock(
    state: State<'_, AppState>,
    product_id: String,
    quantity: f64,
    reason: String,
    occurred_on: String,
    lot_id: Option<String>,
    notes: Option<String>,
) -> Result<Vec<inventory::Taken>, String> {
    state.with_db(|c| inventory::reduce(c, &product_id, quantity, &reason, &occurred_on, lot_id.as_deref(), notes.as_deref()).map_err(err))
}

/// Take from one place, with the reason (and the kind of use, "pet_food"), agreed 2026-12-10.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn take_stock(
    state: State<'_, AppState>,
    product_id: String,
    quantity: f64,
    reason: String,
    occurred_on: String,
    place: Option<String>,
    detail: Option<String>,
    notes: Option<String>,
) -> Result<Vec<inventory::Taken>, String> {
    state.with_db(|c| inventory::take_from_place(c, &product_id, quantity, &reason, &occurred_on, place.as_deref(), detail.as_deref(), notes.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn locations(state: State<'_, AppState>) -> Result<Vec<views::LocationRow>, String> {
    state.with_db(|c| views::locations(c).map_err(err))
}

#[tauri::command]
pub async fn set_location_use(state: State<'_, AppState>, id: String, hunker: bool, bugout: bool) -> Result<(), String> {
    state.with_db(|c| inventory::set_location_use(c, &id, hunker, bugout).map_err(err))
}

#[tauri::command]
pub async fn create_location(state: State<'_, AppState>, parent_id: Option<String>, name: String, kind: String) -> Result<String, String> {
    state.with_db(|c| inventory::create_location(c, parent_id.as_deref(), &name, &kind).map_err(err))
}

#[tauri::command]
pub async fn links_for(state: State<'_, AppState>, entity_type: String, id: String) -> Result<Vec<crate::links::LinkView>, String> {
    state.with_db(|c| crate::links::for_entity(c, &entity_type, &id).map_err(err))
}

#[tauri::command]
pub async fn add_link(
    state: State<'_, AppState>,
    from_type: String,
    from_id: String,
    link_type: String,
    to_type: String,
    to_id: String,
) -> Result<String, String> {
    state.with_db(|c| crate::links::add(c, (&from_type, &from_id), &link_type, (&to_type, &to_id), None).map_err(err))
}

#[tauri::command]
pub async fn remove_link(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::links::remove(c, &id).map_err(err))
}

#[tauri::command]
pub async fn household(state: State<'_, AppState>, today: String) -> Result<Vec<household::Person>, String> {
    state.with_db(|c| household::list(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_person(state: State<'_, AppState>, id: Option<String>, person: PersonInput, today: String) -> Result<String, String> {
    state.with_db(|c| household::save(c, id.as_deref(), &person, &today).map_err(err))
}

#[tauri::command]
pub async fn remove_person(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| household::remove(c, &id).map_err(err))
}

#[tauri::command]
pub async fn person_needs(state: State<'_, AppState>, id: String, today: String) -> Result<household::Needs, String> {
    state.with_db(|c| household::needs(c, &id, &today).map_err(err))
}
#[tauri::command]
pub async fn delete_product(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| views::delete_product(c, &id).map_err(err))
}
#[tauri::command]
pub async fn move_lot(state: State<'_, AppState>, lot_id: String, location_id: Option<String>, quantity: Option<f64>) -> Result<String, String> {
    state.with_db(|c| inventory::move_lot(c, &lot_id, location_id.as_deref(), quantity).map_err(err))
}

#[tauri::command]
pub async fn update_lot_dates(state: State<'_, AppState>, lot_id: String, acquired_on: String, expires_on: Option<String>, date_type: String) -> Result<(), String> {
    state.with_db(|c| inventory::update_lot_dates(c, &lot_id, &acquired_on, expires_on.as_deref(), &date_type).map_err(err))
}
// ------------------------------------------------- USDA reference foods

#[tauri::command]
pub async fn usda_search(query: String) -> Result<Vec<crate::usda::Hit>, String> {
    Ok(crate::usda::search(&query, 15))
}

#[tauri::command]
pub async fn usda_food(fdc_id: u64) -> Result<crate::usda::FoodView, String> {
    crate::usda::food_view(fdc_id).ok_or_else(|| "That reference food is not in the table.".to_string())
}

/// A bundled guide or card by its fixed key (data/reference/guides.json): its id and title, for
/// "read more" links from other screens. None when no such key is bundled.
#[tauri::command]
pub async fn seed_guide(key: String) -> Result<Option<(String, String)>, String> {
    Ok(crate::knowledge::seed_refs().remove(&key))
}

/// Per-serving nutrition for a product: label values, then USDA estimates, then unknown.
#[tauri::command]
pub async fn product_nutrition(state: State<'_, AppState>, id: String) -> Result<crate::usda::Nutrition, String> {
    state.with_db(|c| {
        let attrs: String = c.query_row("SELECT attributes FROM product WHERE id = ?1", [&id], |r| r.get(0)).map_err(err)?;
        Ok(crate::usda::nutrition(&serde_json::from_str(&attrs).unwrap_or_default()))
    })
}

/// The same, for a form not yet saved.
#[tauri::command]
pub async fn preview_nutrition(attributes: serde_json::Value) -> Result<crate::usda::Nutrition, String> {
    Ok(crate::usda::nutrition(&attributes))
}
// ------------------------------------------------------------ Phase 2: readiness and goals

use crate::planning::{self, CertInput, DependencyInput, GoalInput, PathwayInput, PersonSkillInput, Settings};

/// Everything the home screen shows: purpose, lifelines, pathways, top actions.
#[tauri::command]
pub async fn dashboard(state: State<'_, AppState>, today: String) -> Result<planning::Dashboard, String> {
    state.with_db(|c| planning::dashboard(c, &today).map_err(err))
}

#[tauri::command]
pub async fn settings(state: State<'_, AppState>) -> Result<Settings, String> {
    state.with_db(|c| planning::settings(c).map_err(err))
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    state.with_db(|c| planning::save_settings(c, &settings).map_err(err))
}

#[tauri::command]
pub async fn goals(state: State<'_, AppState>, today: String) -> Result<Vec<planning::Goal>, String> {
    state.with_db(|c| planning::goals(c, &today).map_err(err))
}

/// Record a check-in on a goal today.
#[tauri::command]
pub async fn check_in_goal(state: State<'_, AppState>, id: String, today: String) -> Result<(), String> {
    state.with_db(|c| planning::check_in(c, &id, &today).map_err(err))
}

#[tauri::command]
pub async fn save_goal(state: State<'_, AppState>, id: Option<String>, goal: GoalInput, today: String) -> Result<String, String> {
    state.with_db(|c| planning::save_goal(c, id.as_deref(), &goal, &today).map_err(err))
}

/// Where a stock goal can count its progress from (stock targets, then items).
#[tauri::command]
pub async fn goal_measures(state: State<'_, AppState>, today: String) -> Result<Vec<planning::MeasureChoice>, String> {
    state.with_db(|c| planning::measure_choices(c, &today).map_err(err))
}

/// The household's monthly capacity for goals, and what the active goals ask.
#[tauri::command]
pub async fn goal_capacity(state: State<'_, AppState>, today: String) -> Result<planning::Capacity, String> {
    state.with_db(|c| planning::capacity(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_goal_capacity(state: State<'_, AppState>, money: Option<f64>, hours: Option<f64>) -> Result<(), String> {
    state.with_db(|c| planning::save_capacity(c, money, hours).map_err(err))
}

#[tauri::command]
pub async fn delete_goal(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_goal(c, &id).map_err(err))
}

#[tauri::command]
pub async fn person_skills(state: State<'_, AppState>) -> Result<Vec<planning::PersonSkill>, String> {
    state.with_db(|c| planning::person_skills(c).map_err(err))
}

#[tauri::command]
pub async fn skill_suggestions(state: State<'_, AppState>) -> Result<Vec<planning::Suggestion>, String> {
    state.with_db(|c| planning::skill_suggestions(c).map_err(err))
}

#[tauri::command]
pub async fn save_person_skill(state: State<'_, AppState>, skill: PersonSkillInput) -> Result<String, String> {
    state.with_db(|c| planning::save_person_skill(c, &skill).map_err(err))
}

#[tauri::command]
pub async fn delete_person_skill(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_person_skill(c, &id).map_err(err))
}

#[tauri::command]
pub async fn certifications(state: State<'_, AppState>, today: String) -> Result<Vec<planning::Certification>, String> {
    state.with_db(|c| planning::certifications(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_certification(state: State<'_, AppState>, id: Option<String>, cert: CertInput) -> Result<String, String> {
    state.with_db(|c| planning::save_cert(c, id.as_deref(), &cert).map_err(err))
}

#[tauri::command]
pub async fn delete_certification(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_cert(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_pathway(state: State<'_, AppState>, id: Option<String>, pathway: PathwayInput) -> Result<String, String> {
    state.with_db(|c| planning::save_pathway(c, id.as_deref(), &pathway).map_err(err))
}

#[tauri::command]
pub async fn delete_pathway(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_pathway(c, &id).map_err(err))
}

#[tauri::command]
pub async fn dependencies(state: State<'_, AppState>) -> Result<Vec<planning::Dependency>, String> {
    state.with_db(|c| planning::dependencies(c).map_err(err))
}

#[tauri::command]
pub async fn save_dependency(state: State<'_, AppState>, id: Option<String>, dependency: DependencyInput) -> Result<String, String> {
    state.with_db(|c| planning::save_dependency(c, id.as_deref(), &dependency).map_err(err))
}

#[tauri::command]
pub async fn delete_dependency(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_dependency(c, &id).map_err(err))
}

/// Readiness › Who goes? (author, 2026-12-01).
#[tauri::command]
pub async fn errands(state: State<'_, AppState>) -> Result<Vec<planning::Errand>, String> {
    state.with_db(|c| planning::errands(c).map_err(err))
}

#[tauri::command]
pub async fn save_errand(state: State<'_, AppState>, id: Option<String>, errand: planning::ErrandInput) -> Result<String, String> {
    state.with_db(|c| planning::save_errand(c, id.as_deref(), &errand).map_err(err))
}

#[tauri::command]
pub async fn delete_errand(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| planning::delete_errand(c, &id).map_err(err))
}

// ------------------------------------------------------------------ Phase 3: rhythm

use crate::rhythm::{self, giving::GiftInput, tasks::{RunInput, TaskInput}};

/// The opening digest: records today as opened, and compares with the previous opening.
#[tauri::command]
pub async fn open_digest(state: State<'_, AppState>, today: String) -> Result<rhythm::Digest, String> {
    state.with_db(|c| {
        // Opening the app is when this month's snapshot (and, during an emergency, today's) is taken.
        crate::reports::take_due(c, &today).map_err(err)?;
        rhythm::open_digest(c, &today).map_err(err)
    })
}

/// What needs attention now: the red (critical) and yellow (caution) lists
/// behind the opening window and the "!" buttons (batch B).
#[tauri::command]
pub async fn attention(state: State<'_, AppState>, today: String) -> Result<crate::attention::Attention, String> {
    state.with_db(|c| crate::attention::attention(c, &today).map_err(err))
}

/// One contact's trust as counted: stale ties count as unsure until reconfirmed.
#[tauri::command]
pub async fn trust_state(state: State<'_, AppState>, id: String, today: String) -> Result<people::trust::TrustState, String> {
    state.with_db(|c| people::trust::state(c, &id, &today).map_err(err))
}

/// "We talked with them; the rating still holds."
#[tauri::command]
pub async fn reconfirm_trust(state: State<'_, AppState>, id: String, today: String) -> Result<(), String> {
    state.with_db(|c| people::trust::reconfirm(c, &id, &today).map_err(err))
}

/// The digest again, after a change, without recording another opening.
#[tauri::command]
pub async fn digest(state: State<'_, AppState>, today: String) -> Result<rhythm::Digest, String> {
    state.with_db(|c| {
        let last = rhythm::record_open(c, &today).map_err(err)?;
        rhythm::digest(c, &today, last.as_deref()).map_err(err)
    })
}

#[tauri::command]
pub async fn snooze_reminder(state: State<'_, AppState>, key: String, days: i64, reason: String, today: String) -> Result<String, String> {
    state.with_db(|c| rhythm::snooze(c, &key, days, &reason, &today).map_err(err))
}

#[tauri::command]
pub async fn reminder_done(state: State<'_, AppState>, key: String, today: String) -> Result<(), String> {
    state.with_db(|c| rhythm::mark_done(c, &key, &today).map_err(err))
}

#[tauri::command]
pub async fn honesty_report(state: State<'_, AppState>, today: String) -> Result<rhythm::HonestyReport, String> {
    state.with_db(|c| rhythm::honesty_report(c, &today).map_err(err))
}

#[tauri::command]
pub async fn tasks(state: State<'_, AppState>, today: String) -> Result<Vec<rhythm::tasks::Task>, String> {
    state.with_db(|c| rhythm::tasks::tasks(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_task(state: State<'_, AppState>, id: Option<String>, task: TaskInput, today: String) -> Result<String, String> {
    state.with_db(|c| rhythm::tasks::save_task(c, id.as_deref(), &task, &today).map_err(err))
}

#[tauri::command]
pub async fn delete_task(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| rhythm::tasks::delete_task(c, &id).map_err(err))
}

#[tauri::command]
pub async fn run_task(state: State<'_, AppState>, id: String, run: RunInput) -> Result<String, String> {
    state.with_db(|c| rhythm::tasks::run_task(c, &id, &run).map_err(err))
}

#[tauri::command]
pub async fn task_runs(state: State<'_, AppState>, id: String) -> Result<Vec<rhythm::tasks::RunRecord>, String> {
    state.with_db(|c| rhythm::tasks::task_runs(c, &id).map_err(err))
}

#[tauri::command]
pub async fn product_wear(state: State<'_, AppState>, id: String) -> Result<rhythm::tasks::Wear, String> {
    state.with_db(|c| rhythm::tasks::wear(c, &id).map_err(err))
}

#[tauri::command]
pub async fn giving(state: State<'_, AppState>, today: String) -> Result<rhythm::giving::Giving, String> {
    state.with_db(|c| rhythm::giving::giving(c, &today).map_err(err))
}

#[tauri::command]
pub async fn log_gift(state: State<'_, AppState>, gift: GiftInput, today: String) -> Result<String, String> {
    state.with_db(|c| rhythm::giving::log_gift(c, &gift, &today).map_err(err))
}

#[tauri::command]
pub async fn approve_gift(state: State<'_, AppState>, id: String, approver: String, today: String) -> Result<(), String> {
    state.with_db(|c| rhythm::giving::approve_gift(c, &id, &approver, &today).map_err(err))
}

#[tauri::command]
pub async fn decline_gift(state: State<'_, AppState>, id: String, approver: String) -> Result<(), String> {
    state.with_db(|c| rhythm::giving::decline_gift(c, &id, &approver).map_err(err))
}

// ------------------------------------------------------- household relationships

#[tauri::command]
pub async fn household_relations(state: State<'_, AppState>) -> Result<Vec<crate::household::relations::Relation>, String> {
    state.with_db(|c| crate::household::relations::list(c).map_err(err))
}

/// Set what `person_id` is to `other_id` (None clears it); the reverse is written too.
#[tauri::command]
pub async fn set_relation(
    state: State<'_, AppState>,
    person_id: String,
    other_id: String,
    role: Option<String>,
    member_kind: Option<String>,
    adopted: bool,
) -> Result<(), String> {
    state.with_db(|c| crate::household::relations::set(c, &person_id, &other_id, role.as_deref(), member_kind.as_deref(), adopted).map_err(err))
}

// ------------------------------------------------------- skills library and tags

#[tauri::command]
pub async fn skill_library() -> Result<crate::library::Library, String> {
    Ok(crate::library::library())
}

/// The skill families, for tagging a goal or task with what it draws on.
#[tauri::command]
pub async fn skill_families() -> Result<Vec<String>, String> {
    Ok(crate::library::family_names())
}

/// Families a goal or task most likely draws on, from its name and notes.
#[tauri::command]
pub async fn suggest_families(text: String) -> Result<Vec<String>, String> {
    Ok(crate::library::suggest_families(&text))
}

/// What to read for a goal or task: guides and manuals for its families, best first.
#[tauri::command]
pub async fn reads(state: State<'_, AppState>, families: Vec<String>, text: String) -> Result<Vec<knowledge::Read>, String> {
    state.with_db(|c| knowledge::reads(c, &families, &text).map_err(err))
}

/// Tags for a profile field ("allergies", "diet", "medical", "hobbies"): used ones first.
#[tauri::command]
pub async fn tag_suggestions(state: State<'_, AppState>, field: String) -> Result<crate::library::TagSuggestions, String> {
    state.with_db(|c| crate::library::tag_suggestions(c, &field).map_err(err))
}

#[tauri::command]
pub async fn strengths(state: State<'_, AppState>) -> Result<crate::library::Strengths, String> {
    state.with_db(|c| crate::library::strengths(c).map_err(err))
}


// ------------------------------------------------------------- knowledge (Phase 4)

use crate::knowledge::{self, binder, finds, photos, practice, safety};

#[tauri::command]
pub async fn library_search(
    state: State<'_, AppState>,
    query: String,
    group: Option<String>,
    branch: Option<String>,
) -> Result<Vec<knowledge::LibraryHit>, String> {
    state.with_db(|c| knowledge::search_filtered(c, &query, group.as_deref(), branch.as_deref(), 40).map_err(err))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryOverview {
    pub guides: Vec<knowledge::GuideRow>,
    pub herbs: Vec<knowledge::HerbRow>,
    /// Seed guide "needs" that named no catalog item: flagged for review.
    pub unmatched: Vec<knowledge::Unmatched>,
    pub photos_listed: usize,
    pub photos_installed: bool,
    pub binder: binder::BinderStatus,
    /// Skill families and the guides and manuals that serve each.
    pub coverage: Vec<knowledge::FamilyCoverage>,
    /// The order of knowledge for the Manuals shelves.
    pub branches: Vec<knowledge::Branch>,
    /// The same books by Maslow level and trade (the Ordinis crosswalk).
    pub by_need: Vec<knowledge::by_need::NeedLevel>,
}

#[tauri::command]
pub async fn library_overview(state: State<'_, AppState>) -> Result<LibraryOverview, String> {
    let installed = state.photo_dir.as_ref().is_some_and(|d| d.join("manifest.json").is_file());
    state.with_db(|c| {
        Ok(LibraryOverview {
            guides: knowledge::guides(c).map_err(err)?,
            herbs: knowledge::herbs(c).map_err(err)?,
            unmatched: knowledge::unmatched(c).map_err(err)?,
            photos_listed: photos::bundled_count(),
            photos_installed: installed,
            binder: binder::status(c).map_err(err)?,
            coverage: knowledge::coverage(c).map_err(err)?,
            branches: knowledge::branches(),
            by_need: knowledge::by_need::by_need(),
        })
    })
}

#[tauri::command]
pub async fn guide(state: State<'_, AppState>, id: String) -> Result<knowledge::Guide, String> {
    state.with_db(|c| knowledge::guide(c, &id).map_err(err))
}

#[tauri::command]
pub async fn guides_for_skill(state: State<'_, AppState>, skill: String) -> Result<Vec<knowledge::GuideRow>, String> {
    state.with_db(|c| knowledge::guides_for_skill(c, &skill).map_err(err))
}

#[tauri::command]
pub async fn save_guide(state: State<'_, AppState>, id: Option<String>, guide: knowledge::GuideInput) -> Result<String, String> {
    state.with_db(|c| knowledge::save_guide(c, id.as_deref(), &guide).map_err(err))
}

#[tauri::command]
pub async fn delete_guide(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| knowledge::delete_guide(c, &id).map_err(err))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileData {
    pub mime: String,
    pub base64: String,
}

/// A household document, or a bundled manual, for viewing in memory (never written to disk).
#[tauri::command]
pub async fn guide_file(state: State<'_, AppState>, id: String) -> Result<FileData, String> {
    let manuals = state.manual_dirs();
    state.with_db(|c| {
        let g = knowledge::guide(c, &id).map_err(err)?;
        if let Some(res) = &g.resource_path {
            // Only a bare file name from the manifest, never a path from the screen.
            let name = std::path::Path::new(res).file_name().ok_or("Unknown manual.")?;
            let name = name.to_string_lossy().to_string();
            let path = knowledge::books::find(&manuals, &name)
                .ok_or("This book is not on this computer yet. Add it in Library › Manuals › Books on this computer.")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            // Most manuals are PDFs; a few long books are plain text or web pages (Project Gutenberg).
            let lower = name.to_lowercase();
            let mime = if lower.ends_with(".txt") {
                "text/plain; charset=utf-8"
            } else if lower.ends_with(".htm") || lower.ends_with(".html") {
                "text/html; charset=utf-8"
            } else {
                "application/pdf"
            };
            return Ok(FileData { mime: mime.into(), base64: data_encoding::BASE64.encode(&bytes) });
        }
        let (mime, base64) = knowledge::guide_file(c, &id).map_err(err)?;
        Ok(FileData { mime, base64 })
    })
}

#[tauri::command]
pub async fn herb_page(state: State<'_, AppState>, id: String) -> Result<knowledge::HerbPage, String> {
    let dir = state.photo_dir.clone();
    state.with_db(|c| knowledge::herb_page(c, &id, dir.as_deref()).map_err(err))
}

/// What a plant or fungus demands before it can be stocked or logged: from a
/// catalog entry, a product, or a typed name. None when nothing is required.
#[tauri::command]
pub async fn safety_gates(
    state: State<'_, AppState>,
    catalog_item_id: Option<String>,
    product_id: Option<String>,
    name: Option<String>,
) -> Result<Option<safety::Gates>, String> {
    state.with_db(|c| safety::gates_for(c, catalog_item_id.as_deref(), product_id.as_deref(), name.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn finds(state: State<'_, AppState>) -> Result<Vec<finds::FindRow>, String> {
    state.with_db(|c| finds::finds(c).map_err(err))
}

#[tauri::command]
pub async fn save_find(state: State<'_, AppState>, find: finds::FindInput) -> Result<String, String> {
    state.with_db(|c| finds::save_find(c, &find).map_err(err))
}

#[tauri::command]
pub async fn delete_find(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| finds::delete_find(c, &id).map_err(err))
}

#[tauri::command]
pub async fn photo_data(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let dir = state.photo_dir.clone();
    state.with_db(|c| photos::photo_data(c, &id, dir.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn add_photo(state: State<'_, AppState>, photo: photos::PhotoInput) -> Result<String, String> {
    state.with_db(|c| photos::add_photo(c, &photo).map_err(err))
}

#[tauri::command]
pub async fn delete_photo(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| photos::delete_photo(c, &id).map_err(err))
}

#[tauri::command]
pub async fn practice_logs(state: State<'_, AppState>) -> Result<Vec<practice::PracticeRow>, String> {
    state.with_db(|c| practice::logs(c).map_err(err))
}

#[tauri::command]
pub async fn log_practice(state: State<'_, AppState>, practice: practice::PracticeInput) -> Result<String, String> {
    state.with_db(|c| practice::log_practice(c, &practice).map_err(err))
}

#[tauri::command]
pub async fn sign_off_practice(state: State<'_, AppState>, id: String, signer_id: String, today: String) -> Result<i64, String> {
    state.with_db(|c| practice::sign_off(c, &id, &signer_id, &today).map_err(err))
}

#[tauri::command]
pub async fn delete_practice(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| practice::delete_log(c, &id).map_err(err))
}

/// The binder (or chosen quick cards) as a page, for printing straight from the app.
#[tauri::command]
pub async fn binder_html(state: State<'_, AppState>, only: Option<Vec<String>>, today: String) -> Result<String, String> {
    state.with_db(|c| binder::html(c, only.as_deref(), &today).map_err(err))
}

/// The whole binder was sent to the printer: reset the reprint reminder.
#[tauri::command]
pub async fn binder_printed(state: State<'_, AppState>) -> Result<(), String> {
    state.with_db(|c| binder::mark_printed(c).map_err(err))
}

/// Save the binder (or chosen quick cards) as a printable HTML file where the household chose.
/// `only` = None prints the whole binder and resets the reprint reminder.
#[tauri::command]
pub async fn export_binder(state: State<'_, AppState>, path: String, only: Option<Vec<String>>, today: String) -> Result<(), String> {
    state.with_db(|c| {
        let html = binder::html(c, only.as_deref(), &today).map_err(err)?;
        std::fs::write(&path, html).map_err(err)?;
        if only.is_none() {
            binder::mark_printed(c).map_err(err)?;
        } else {
            db::log_change(c, "binder", None, "exported", "Quick cards exported for printing").map_err(err)?;
        }
        Ok(())
    })
}

// ------------------------------------------------------------ Phase 5: people

use crate::people::{self, ContactInput, HelpInput, ResourceInput};

/// Circles, contact roles, scenarios and needs for the Relationships screen.
#[tauri::command]
pub async fn people_options() -> Result<people::Options, String> {
    Ok(people::options())
}

#[tauri::command]
pub async fn contacts(state: State<'_, AppState>) -> Result<Vec<people::Contact>, String> {
    state.with_db(|c| people::list(c).map_err(err))
}

/// One person, household or contact, with skills, resources, availability and help.
#[tauri::command]
pub async fn person_detail(state: State<'_, AppState>, id: String) -> Result<people::Contact, String> {
    state.with_db(|c| people::get(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_contact(state: State<'_, AppState>, id: Option<String>, contact: ContactInput) -> Result<String, String> {
    state.with_db(|c| people::save(c, id.as_deref(), &contact).map_err(err))
}

#[tauri::command]
pub async fn remove_contact(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| people::remove(c, &id).map_err(err))
}

/// Someone comes to live with us (or a member already here gets an arrival date).
#[tauri::command]
pub async fn take_in(state: State<'_, AppState>, stay: people::stay::TakeIn) -> Result<(), String> {
    state.with_db(|c| people::stay::take_in(c, &stay).map_err(err))
}

/// Someone who lived with us leaves; returns the tier they move to.
#[tauri::command]
pub async fn depart(state: State<'_, AppState>, id: String, departed_on: String) -> Result<String, String> {
    state.with_db(|c| people::stay::depart(c, &id, &departed_on).map(String::from).map_err(err))
}

/// What the contact is to a household member (None: everyone); role None clears it.
#[tauri::command]
pub async fn set_contact_relation(state: State<'_, AppState>, contact_id: String, member_id: Option<String>, role: Option<String>) -> Result<(), String> {
    state.with_db(|c| people::set_relation(c, &contact_id, member_id.as_deref(), role.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn save_resource(state: State<'_, AppState>, id: Option<String>, resource: ResourceInput) -> Result<String, String> {
    state.with_db(|c| people::save_resource(c, id.as_deref(), &resource).map_err(err))
}

#[tauri::command]
pub async fn delete_resource(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| people::delete_resource(c, &id).map_err(err))
}

#[tauri::command]
pub async fn set_availability(state: State<'_, AppState>, person_id: String, scenario: String, rating: Option<String>, reason: Option<String>) -> Result<(), String> {
    state.with_db(|c| people::set_availability(c, &person_id, &scenario, rating.as_deref(), reason.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn availability(state: State<'_, AppState>, scenario: String) -> Result<Vec<people::AvailabilityRow>, String> {
    state.with_db(|c| people::availability(c, &scenario).map_err(err))
}

#[tauri::command]
pub async fn log_help(state: State<'_, AppState>, help: HelpInput) -> Result<String, String> {
    state.with_db(|c| people::log_help(c, &help).map_err(err))
}

#[tauri::command]
pub async fn delete_help(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| people::delete_help(c, &id).map_err(err))
}

/// Everyone who matches a name, trade, skill, tool or need.
#[tauri::command]
pub async fn people_search(state: State<'_, AppState>, query: String) -> Result<Vec<people::Match>, String> {
    state.with_db(|c| people::search(c, &query).map_err(err))
}

// ---------------------------------------------------------------- Test Run (Phase 6)

use crate::testrun;

/// The scenario library in the household's order.
#[tauri::command]
pub async fn test_run_scenarios(state: State<'_, AppState>) -> Result<Vec<testrun::engine::Scenario>, String> {
    state.with_db(|c| testrun::scenario_list(c).map_err(err))
}

#[tauri::command]
pub async fn save_scenario_order(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    state.with_db(|c| testrun::save_order(c, &ids).map_err(err))
}

/// The Test Run figures (the household's, or the sourced defaults), the defaults, and the sources.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunAssumptions {
    pub current: testrun::assumptions::Assumptions,
    pub defaults: testrun::assumptions::Assumptions,
    pub sources: Vec<testrun::assumptions::Source>,
}

#[tauri::command]
pub async fn test_run_assumptions(state: State<'_, AppState>) -> Result<TestRunAssumptions, String> {
    state.with_db(|c| {
        Ok(TestRunAssumptions { current: testrun::assumptions::load(c).map_err(err)?, defaults: testrun::assumptions::defaults(), sources: testrun::assumptions::sources() })
    })
}

#[tauri::command]
pub async fn save_test_run_assumptions(state: State<'_, AppState>, assumptions: testrun::assumptions::Assumptions) -> Result<(), String> {
    state.with_db(|c| testrun::assumptions::save(c, &assumptions).map_err(err))
}

#[tauri::command]
pub async fn reset_test_run_assumptions(state: State<'_, AppState>) -> Result<(), String> {
    state.with_db(|c| testrun::assumptions::reset(c).map_err(err))
}

/// Run a scenario and save the snapshot; nothing in inventory changes.
#[tauri::command]
pub async fn run_test(state: State<'_, AppState>, scenario: String, duration: String, today: String) -> Result<(String, testrun::RunResult), String> {
    state.with_db(|c| {
        let (id, mut r) = testrun::run_and_save(c, &scenario, &duration, &today).map_err(err)?;
        testrun::mark_underway(c, &mut r, &today).map_err(err)?;
        Ok((id, r))
    })
}

#[tauri::command]
pub async fn saved_test_runs(state: State<'_, AppState>) -> Result<Vec<testrun::SavedRun>, String> {
    state.with_db(|c| testrun::saved(c).map_err(err))
}

#[tauri::command]
pub async fn test_run(state: State<'_, AppState>, id: String, today: String) -> Result<testrun::RunResult, String> {
    state.with_db(|c| {
        let mut r = testrun::get(c, &id).map_err(err)?;
        testrun::mark_underway(c, &mut r, &today).map_err(err)?;
        Ok(r)
    })
}

#[tauri::command]
pub async fn delete_test_run(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| testrun::delete(c, &id).map_err(err))
}

/// The household approves suggested actions; each becomes a goal.
#[tauri::command]
pub async fn approve_test_run_actions(state: State<'_, AppState>, id: String, keys: Vec<String>, today: String) -> Result<Vec<String>, String> {
    state.with_db(|c| testrun::approve(c, &id, &keys, &today).map_err(err))
}

#[tauri::command]
pub async fn save_review(state: State<'_, AppState>, review: testrun::ReviewInput) -> Result<String, String> {
    state.with_db(|c| testrun::save_review(c, &review).map_err(err))
}

#[tauri::command]
pub async fn reviews(state: State<'_, AppState>, run_id: Option<String>) -> Result<Vec<testrun::Review>, String> {
    state.with_db(|c| testrun::reviews(c, run_id.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn delete_review(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| testrun::delete_review(c, &id).map_err(err))
}

// ------------------------------------------------- Phase 7: emergency plans and mode

use crate::emergency as em;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlansView {
    pub plans: Vec<em::Plan>,
    pub roles: Vec<em::Role>,
    pub comms: em::CommsView,
    pub pickups: Vec<em::Pickup>,
    pub shutoffs: Vec<em::Shutoff>,
    pub drills: Vec<em::Drill>,
    pub sources: Vec<em::PlanSource>,
    pub duties: Vec<(String, String)>,
    /// Duties the plans need that nobody holds yet (Household › Undesignated roles).
    pub undesignated: Vec<em::Undesignated>,
}

fn plans_view(c: &Connection, today: &str) -> Result<PlansView, String> {
    Ok(PlansView {
        plans: em::plans(c, today).map_err(err)?,
        roles: em::roles(c).map_err(err)?,
        comms: em::comms(c).map_err(err)?,
        pickups: em::pickups(c).map_err(err)?,
        shutoffs: em::shutoffs(c).map_err(err)?,
        drills: em::drills(c, today).map_err(err)?,
        sources: em::sources(),
        duties: em::DUTIES.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
        undesignated: em::undesignated(c, today).map_err(err)?,
    })
}

/// Household › Undesignated roles (author, 2026-12-10).
#[tauri::command]
pub async fn undesignated_roles(state: State<'_, AppState>, today: String) -> Result<Vec<em::Undesignated>, String> {
    state.with_db(|c| em::undesignated(c, &today).map_err(err))
}

#[tauri::command]
pub async fn emergency_plans(state: State<'_, AppState>, today: String) -> Result<PlansView, String> {
    state.with_db(|c| plans_view(c, &today))
}

#[tauri::command]
pub async fn save_plan(state: State<'_, AppState>, id: Option<String>, plan: em::PlanInput) -> Result<String, String> {
    state.with_db(|c| em::save_plan(c, id.as_deref(), &plan).map_err(err))
}

#[tauri::command]
pub async fn delete_plan(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_plan(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_plan_role(state: State<'_, AppState>, id: Option<String>, role: em::RoleInput) -> Result<String, String> {
    state.with_db(|c| em::save_role(c, id.as_deref(), &role).map_err(err))
}

#[tauri::command]
pub async fn delete_plan_role(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_role(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_comms(state: State<'_, AppState>, comms: em::Comms) -> Result<(), String> {
    state.with_db(|c| em::save_comms(c, &comms).map_err(err))
}

#[tauri::command]
pub async fn save_pickup(state: State<'_, AppState>, id: Option<String>, pickup: em::PickupInput) -> Result<String, String> {
    state.with_db(|c| em::save_pickup(c, id.as_deref(), &pickup).map_err(err))
}

#[tauri::command]
pub async fn delete_pickup(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_pickup(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_shutoff(state: State<'_, AppState>, id: Option<String>, shutoff: em::ShutoffInput) -> Result<String, String> {
    state.with_db(|c| em::save_shutoff(c, id.as_deref(), &shutoff).map_err(err))
}

#[tauri::command]
pub async fn delete_shutoff(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_shutoff(c, &id).map_err(err))
}

#[tauri::command]
pub async fn save_drill(state: State<'_, AppState>, id: Option<String>, drill: em::DrillInput) -> Result<String, String> {
    state.with_db(|c| em::save_drill(c, id.as_deref(), &drill).map_err(err))
}

#[tauri::command]
pub async fn delete_drill(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_drill(c, &id).map_err(err))
}

#[tauri::command]
pub async fn log_drill(state: State<'_, AppState>, log: em::DrillLogInput, today: String) -> Result<String, String> {
    state.with_db(|c| em::log_drill(c, &log, &today).map_err(err))
}

#[tauri::command]
pub async fn delete_drill_log(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::delete_drill_log(c, &id).map_err(err))
}

#[tauri::command]
pub async fn plan_walk(state: State<'_, AppState>, scenario: String, today: String) -> Result<Vec<em::PlanWalk>, String> {
    state.with_db(|c| em::walk(c, &scenario, &today).map_err(err))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmergencyView {
    pub state: em::EmergencyState,
    pub rations: em::Rations,
    pub plans: PlansView,
    /// Critical reminders now (after escalation), for the terminal's alert list.
    pub critical: Vec<crate::rhythm::Reminder>,
}

#[tauri::command]
pub async fn emergency_view(state: State<'_, AppState>, today: String) -> Result<EmergencyView, String> {
    state.with_db(|c| {
        // A day's snapshot for the recovery trajectory, once a day (the app may stay open for days).
        crate::reports::take_due(c, &today).map_err(err)?;
        let d = crate::rhythm::digest(c, &today, None).map_err(err)?;
        let critical = d.top.into_iter().chain(d.more).filter(|r| r.tier == "critical").collect();
        Ok(EmergencyView { state: em::state(c).map_err(err)?, rations: em::rations(c, &today).map_err(err)?, plans: plans_view(c, &today)?, critical })
    })
}

#[tauri::command]
pub async fn start_emergency(state: State<'_, AppState>, scenario: Option<String>, expected: String, today: String) -> Result<em::EmergencyState, String> {
    state.with_db(|c| em::start(c, scenario.as_deref(), &expected, &today).map_err(err))
}

#[tauri::command]
pub async fn end_emergency(state: State<'_, AppState>, review: em::EndInput, today: String) -> Result<String, String> {
    state.with_db(|c| em::end(c, &review, &today).map_err(err))
}

#[tauri::command]
pub async fn set_rations(state: State<'_, AppState>, level: String) -> Result<em::EmergencyState, String> {
    state.with_db(|c| em::set_rations(c, &level).map_err(err))
}

#[tauri::command]
pub async fn emergency_state(state: State<'_, AppState>) -> Result<em::EmergencyState, String> {
    state.with_db(|c| em::state(c).map_err(err))
}

// ------------------------------------------------- careers (2026-11-23)

#[tauri::command]
pub async fn career_search(query: String) -> Result<Vec<crate::careers::CareerHit>, String> {
    Ok(crate::careers::search(&query))
}

#[tauri::command]
pub async fn role_book() -> Result<crate::careers::RoleBookView, String> {
    Ok(crate::careers::book_view())
}

#[tauri::command]
pub async fn save_career(state: State<'_, AppState>, id: Option<String>, career: crate::careers::CareerInput) -> Result<String, String> {
    state.with_db(|c| crate::careers::save_career(c, id.as_deref(), &career).map_err(err))
}

#[tauri::command]
pub async fn delete_career(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::careers::delete_career(c, &id).map_err(err))
}

#[tauri::command]
pub async fn set_work(state: State<'_, AppState>, person_id: String, status: Option<String>, pick: Option<String>) -> Result<(), String> {
    state.with_db(|c| crate::careers::set_work(c, &person_id, status.as_deref(), pick.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn what_they_bring(state: State<'_, AppState>, person_id: String, today: String) -> Result<crate::careers::Bring, String> {
    state.with_db(|c| crate::careers::what_they_bring(c, &person_id, &today).map_err(err))
}

#[tauri::command]
pub async fn take_role(state: State<'_, AppState>, person_id: String, role: String, on: bool) -> Result<(), String> {
    state.with_db(|c| crate::careers::take_role(c, &person_id, &role, on).map_err(err))
}

#[tauri::command]
pub async fn social_map(state: State<'_, AppState>, today: String) -> Result<crate::people::socialmap::SocialMap, String> {
    state.with_db(|c| crate::people::socialmap::map(c, &today).map_err(err))
}

#[tauri::command]
pub async fn set_map_position(state: State<'_, AppState>, person_id: String, x: f64, y: f64) -> Result<(), String> {
    state.with_db(|c| crate::people::socialmap::set_position(c, &person_id, x, y).map_err(err))
}

#[tauri::command]
pub async fn tidy_social_map(state: State<'_, AppState>) -> Result<(), String> {
    state.with_db(|c| crate::people::socialmap::tidy(c).map_err(err))
}

#[tauri::command]
pub async fn emergency_mode(state: State<'_, AppState>) -> Result<bool, String> {
    state.with_db(|c| em::mode_on(c).map_err(err))
}

#[tauri::command]
pub async fn set_emergency_mode(state: State<'_, AppState>, on: bool) -> Result<(), String> {
    state.with_db(|c| em::set_mode(c, on).map_err(err))
}

#[tauri::command]
pub async fn emergency_passed(state: State<'_, AppState>, today: String) -> Result<em::EmergencyState, String> {
    state.with_db(|c| em::passed(c, &today).map_err(err))
}

// ------------------------------------------------- Phase 7: bug-out (part A)

use crate::bugout as bo;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BugoutView {
    pub capacity: bo::Capacity,
    pub kits: Vec<bo::Kit>,
    pub marked: Vec<bo::Marked>,
    pub kinds: Vec<(String, String, String, Option<i64>)>,
    pub abilities: Vec<(String, String, f64)>,
    pub liquids: Vec<bo::Liquid>,
    pub sources: Vec<bo::Source>,
    pub papers: bo::papers::Papers,
}

#[tauri::command]
pub async fn bugout_view(state: State<'_, AppState>, today: String) -> Result<BugoutView, String> {
    state.with_db(|c| {
        Ok(BugoutView {
            capacity: bo::capacity(c, &today).map_err(err)?,
            kits: bo::kits(c).map_err(err)?,
            marked: bo::marked(c).map_err(err)?,
            kinds: bo::KINDS.iter().map(|(k, l, p, d)| (k.to_string(), l.to_string(), p.to_string(), *d)).collect(),
            abilities: bo::ABILITY.iter().map(|(k, l, p)| (k.to_string(), l.to_string(), *p)).collect(),
            liquids: bo::LIQUIDS.to_vec(),
            sources: bo::SOURCES.to_vec(),
            papers: bo::papers::status(c, &today).map_err(err)?,
        })
    })
}

#[tauri::command]
pub async fn mark_papers_checked(state: State<'_, AppState>, today: String) -> Result<(), String> {
    state.with_db(|c| bo::papers::mark_checked(c, &today).map_err(err))
}

#[tauri::command]
pub async fn product_bugout(state: State<'_, AppState>, product_id: String) -> Result<bo::ProductBugout, String> {
    state.with_db(|c| bo::product_bugout(c, &product_id).map_err(err))
}

#[tauri::command]
pub async fn set_product_weight(state: State<'_, AppState>, product_id: String, weight: bo::WeightInput) -> Result<(), String> {
    state.with_db(|c| bo::set_weight(c, &product_id, &weight).map_err(err))
}

#[tauri::command]
pub async fn set_grab(state: State<'_, AppState>, product_id: String, grab: bo::GrabInput) -> Result<(), String> {
    state.with_db(|c| bo::set_grab(c, &product_id, &grab).map_err(err))
}

#[tauri::command]
pub async fn save_kit(state: State<'_, AppState>, id: Option<String>, kit: bo::KitInput) -> Result<String, String> {
    state.with_db(|c| bo::save_kit(c, id.as_deref(), &kit).map_err(err))
}

#[tauri::command]
pub async fn weigh_kit(state: State<'_, AppState>, id: String, grams: Option<f64>, today: String) -> Result<(), String> {
    state.with_db(|c| bo::weigh_kit(c, &id, grams, &today).map_err(err))
}

#[tauri::command]
pub async fn delete_kit(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| bo::delete_kit(c, &id).map_err(err))
}

#[tauri::command]
pub async fn set_carry(state: State<'_, AppState>, person_id: String, carry: bo::CarryInput) -> Result<(), String> {
    state.with_db(|c| bo::set_carry(c, &person_id, &carry).map_err(err))
}

// ------------------------------------------------- losses and repairs

use crate::inventory::repairs;

#[tauri::command]
pub async fn set_aside_for_repair(state: State<'_, AppState>, product_id: String, quantity: f64, what_wrong: Option<String>, on: String) -> Result<String, String> {
    state.with_db(|c| repairs::set_aside(c, &product_id, quantity, what_wrong.as_deref(), &on).map_err(err))
}

#[tauri::command]
pub async fn fix_repair(state: State<'_, AppState>, id: String, on: String, notes: Option<String>, used: Vec<repairs::UsedInRepair>, cost_cents: Option<i64>, currency: Option<String>) -> Result<(), String> {
    state.with_db(|c| repairs::fix_with_cost(c, &id, &on, notes.as_deref(), &used, cost_cents, currency.as_deref()).map_err(err))
}

/// Settings › Currency (author, 2026-12-01): the list, and the household's choice.
#[tauri::command]
pub async fn currencies(state: State<'_, AppState>) -> Result<CurrencyView, String> {
    let household = state.with_db(|c| crate::money::household(c).map_err(err))?;
    Ok(CurrencyView { household, list: crate::money::CURRENCIES.to_vec() })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyView {
    pub household: String,
    pub list: Vec<crate::money::Currency>,
}

#[tauri::command]
pub async fn set_currency(state: State<'_, AppState>, code: String) -> Result<(), String> {
    state.with_db(|c| crate::money::set_household(c, &code).map_err(err))
}

#[tauri::command]
pub async fn pack_options(state: State<'_, AppState>, kit_id: String) -> Result<Vec<bo::pack::PackOption>, String> {
    state.with_db(|c| bo::pack::pack_options(c, &kit_id).map_err(err))
}

#[tauri::command]
pub async fn pack_kit(state: State<'_, AppState>, kit_id: String, lines: Vec<bo::pack::PackLine>) -> Result<String, String> {
    state.with_db(|c| bo::pack::pack_kit(c, &kit_id, &lines).map_err(err))
}

#[tauri::command]
pub async fn give_from_stock(state: State<'_, AppState>, give: crate::rhythm::giving::GiveInput) -> Result<String, String> {
    state.with_db(|c| crate::rhythm::giving::give_from_stock(c, &give).map_err(err))
}

#[tauri::command]
pub async fn grab_list(state: State<'_, AppState>) -> Result<bo::grab::GrabList, String> {
    state.with_db(|c| bo::grab::grab_list(c).map_err(err))
}

#[tauri::command]
pub async fn sort_grab(state: State<'_, AppState>, rows: Vec<bo::grab::SortRow>, targets: bo::grab::Targets) -> Result<(), String> {
    state.with_db(|c| bo::grab::sort_grab(c, &rows, &targets).map_err(err))
}

#[tauri::command]
pub async fn start_over(state: State<'_, AppState>) -> Result<Vec<bo::check::StartLine>, String> {
    state.with_db(|c| bo::check::start_over(c).map_err(err))
}

#[tauri::command]
pub async fn vehicles(state: State<'_, AppState>) -> Result<Vec<bo::vehicles::Vehicle>, String> {
    state.with_db(|c| bo::vehicles::vehicles(c).map_err(err))
}

#[tauri::command]
pub async fn save_vehicle(state: State<'_, AppState>, location_id: String, vehicle: bo::vehicles::VehicleInput) -> Result<(), String> {
    state.with_db(|c| bo::vehicles::save_vehicle(c, &location_id, &vehicle).map_err(err))
}

#[tauri::command]
pub async fn add_vehicle(state: State<'_, AppState>, name: String, vehicle: bo::vehicles::VehicleInput) -> Result<String, String> {
    state.with_db(|c| bo::vehicles::add_vehicle(c, &name, &vehicle).map_err(err))
}

/// Towns in reach of a vehicle's range from a ZIP (the temporary one when set, else home).
/// The home ZIP is set in Setup or Settings; this no longer changes it.
#[tauri::command]
pub async fn towns_in_reach(zip: String, range_miles: f64) -> Result<bo::towns::Reach, String> {
    bo::towns::in_reach(&zip, range_miles).map_err(err)
}

#[tauri::command]
pub async fn home_zip(state: State<'_, AppState>) -> Result<Option<String>, String> {
    state.with_db(|c| bo::towns::home_zip(c).map_err(err))
}

#[tauri::command]
pub async fn evacuation_test(state: State<'_, AppState>, mode: String, today: String) -> Result<bo::evac::Evacuation, String> {
    // Every run is kept (audit D2), as Hunker-Down Test runs are.
    state.with_db(|c| bo::evac::run_and_save(c, &mode, &today).map(|(_, e)| e).map_err(err))
}

/// Readiness: if the household leaves, what goes and what stays home (audit D1).
#[tauri::command]
pub async fn bugout_statement(state: State<'_, AppState>, today: String) -> Result<bo::evac::Statement, String> {
    state.with_db(|c| bo::evac::statement(c, &today).map_err(err))
}

#[tauri::command]
pub async fn bugout_runs(state: State<'_, AppState>) -> Result<Vec<bo::evac::SavedEvac>, String> {
    state.with_db(|c| bo::evac::runs(c).map_err(err))
}

#[tauri::command]
pub async fn bugout_run(state: State<'_, AppState>, id: String) -> Result<bo::evac::Evacuation, String> {
    state.with_db(|c| bo::evac::get_run(c, &id).map_err(err))
}

#[tauri::command]
pub async fn bugout_run_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| bo::evac::delete_run(c, &id).map_err(err))
}

// ------------------------------------------------- Phase 8: network inputs

#[tauri::command]
pub async fn contact_groups(state: State<'_, AppState>) -> Result<Vec<people::network::Group>, String> {
    state.with_db(|c| people::network::groups(c).map_err(err))
}

#[tauri::command]
pub async fn save_contact_group(state: State<'_, AppState>, id: Option<String>, name: String, notes: Option<String>) -> Result<String, String> {
    state.with_db(|c| people::network::save_group(c, id.as_deref(), &name, notes.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn delete_contact_group(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| people::network::delete_group(c, &id).map_err(err))
}

#[tauri::command]
pub async fn set_group_member(state: State<'_, AppState>, group_id: String, person_id: String, on: bool) -> Result<(), String> {
    state.with_db(|c| people::network::set_member(c, &group_id, &person_id, on).map_err(err))
}

#[tauri::command]
pub async fn quick_contact(state: State<'_, AppState>, contact: people::network::QuickContact) -> Result<String, String> {
    state.with_db(|c| people::network::quick_contact(c, &contact).map_err(err))
}

#[tauri::command]
pub async fn set_knows(state: State<'_, AppState>, a: String, b: String, on: bool) -> Result<(), String> {
    state.with_db(|c| people::network::set_knows(c, &a, &b, on).map_err(err))
}

#[tauri::command]
pub async fn routes(state: State<'_, AppState>) -> Result<Vec<em::network::Route>, String> {
    state.with_db(|c| em::network::routes(c).map_err(err))
}

#[tauri::command]
pub async fn save_route(state: State<'_, AppState>, id: Option<String>, route: em::network::RouteInput) -> Result<String, String> {
    state.with_db(|c| em::network::save_route(c, id.as_deref(), &route).map_err(err))
}

#[tauri::command]
pub async fn delete_route(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| em::network::delete_route(c, &id).map_err(err))
}

#[tauri::command]
pub async fn succession(state: State<'_, AppState>) -> Result<Vec<em::network::Successor>, String> {
    state.with_db(|c| em::network::succession(c).map_err(err))
}

#[tauri::command]
pub async fn save_succession(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    state.with_db(|c| em::network::save_succession(c, &ids).map_err(err))
}

#[tauri::command]
pub async fn calling(state: State<'_, AppState>, today: String) -> Result<em::network::Calling, String> {
    state.with_db(|c| em::network::calling(c, &today).map_err(err))
}

#[tauri::command]
pub async fn set_tiered_calling(state: State<'_, AppState>, on: bool, today: String) -> Result<em::network::Calling, String> {
    state.with_db(|c| {
        em::network::set_tiered_calling(c, on).map_err(err)?;
        em::network::calling(c, &today).map_err(err)
    })
}

#[tauri::command]
pub async fn set_reached(state: State<'_, AppState>, person_id: String, reached: bool, today: String) -> Result<em::network::Calling, String> {
    state.with_db(|c| em::network::set_reached(c, &person_id, reached, &today).map_err(err))
}

// ------------------------------------------- batch A: stages, headship, death

use crate::household::stages as st;

#[tauri::command]
pub async fn household_order(state: State<'_, AppState>, today: String) -> Result<st::HouseOrder, String> {
    state.with_db(|c| st::household_order(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_household_order(state: State<'_, AppState>, ids: Vec<String>, today: String) -> Result<st::HouseOrder, String> {
    state.with_db(|c| {
        st::save_household_order(c, &ids).map_err(err)?;
        st::household_order(c, &today).map_err(err)
    })
}

/// Choose the adults a minor (or anyone who needs care) stays with; empty goes back to the default.
#[tauri::command]
pub async fn set_stays_with(state: State<'_, AppState>, person: String, adults: Vec<String>, today: String) -> Result<st::HouseOrder, String> {
    state.with_db(|c| {
        st::set_stays_with(c, &person, &adults, &today).map_err(err)?;
        st::household_order(c, &today).map_err(err)
    })
}

#[tauri::command]
pub async fn supreme_head(state: State<'_, AppState>, today: String) -> Result<Option<st::Headship>, String> {
    state.with_db(|c| st::supreme_head(c, &today).map_err(err))
}

#[tauri::command]
pub async fn person_holdings(state: State<'_, AppState>, id: String, today: String) -> Result<Vec<st::LeftItem>, String> {
    state.with_db(|c| st::holdings(c, &id, &today).map_err(err))
}

#[tauri::command]
pub async fn record_death(state: State<'_, AppState>, id: String, died_on: String, note: Option<String>, today: String) -> Result<Vec<st::LeftItem>, String> {
    state.with_db(|c| st::record_death(c, &id, &died_on, note.as_deref(), &today).map_err(err))
}

#[tauri::command]
pub async fn left_open(state: State<'_, AppState>, id: String, today: String) -> Result<Vec<st::LeftItem>, String> {
    state.with_db(|c| st::left_open(c, &id, &today).map_err(err))
}

#[tauri::command]
pub async fn take_over(state: State<'_, AppState>, kind: String, ref_id: String, person_id: String) -> Result<(), String> {
    state.with_db(|c| st::take_over(c, &kind, &ref_id, &person_id).map_err(err))
}

#[tauri::command]
pub async fn memorials(state: State<'_, AppState>) -> Result<Vec<st::Memorial>, String> {
    state.with_db(|c| st::memorials(c).map_err(err))
}

#[tauri::command]
pub async fn undo_death(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| st::undo_death(c, &id).map_err(err))
}

// ------------------------------------------------ Phase 8: Network assessment

#[tauri::command]
pub async fn network_assessment(state: State<'_, AppState>, today: String) -> Result<crate::network::Network, String> {
    state.with_db(|c| crate::network::assess(c, &today).map_err(err))
}

#[tauri::command]
pub async fn set_emergency_stage(state: State<'_, AppState>, stage: String) -> Result<em::EmergencyState, String> {
    state.with_db(|c| em::set_stage(c, &stage).map_err(err))
}

// ------------------------------------------------------------ Phase 8: reports

#[tauri::command]
pub async fn thresholds(state: State<'_, AppState>) -> Result<Vec<crate::reports::thresholds::Threshold>, String> {
    state.with_db(|c| crate::reports::thresholds::list(c).map_err(err))
}

#[tauri::command]
pub async fn set_threshold(state: State<'_, AppState>, key: String, value: Option<f64>) -> Result<Vec<crate::reports::thresholds::Threshold>, String> {
    state.with_db(|c| {
        crate::reports::thresholds::set(c, &key, value).map_err(err)?;
        crate::reports::thresholds::list(c).map_err(err)
    })
}

#[tauri::command]
pub async fn reports_list() -> Result<Vec<crate::reports::ReportInfo>, String> {
    Ok(crate::reports::list())
}

/// The household's favorite reports (batch G), in the order starred.
#[tauri::command]
pub async fn report_favorites(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.with_db(|c| crate::reports::favorites(c).map_err(err))
}

#[tauri::command]
pub async fn set_report_favorite(state: State<'_, AppState>, key: String, on: bool) -> Result<Vec<String>, String> {
    state.with_db(|c| crate::reports::set_favorite(c, &key, on).map_err(err))
}

#[tauri::command]
pub async fn report(state: State<'_, AppState>, key: String, today: String) -> Result<crate::reports::Report, String> {
    state.with_db(|c| crate::reports::build::build(c, &key, &today).map_err(err))
}

/// The reports as one page for the print dialog (grayscale, light paper).
#[tauri::command]
pub async fn reports_html(state: State<'_, AppState>, keys: Vec<String>, today: String) -> Result<String, String> {
    state.with_db(|c| {
        let mut rs = vec![];
        for k in &keys {
            rs.push(crate::reports::build::build(c, k, &today).map_err(err)?);
        }
        Ok(crate::reports::html(&rs))
    })
}

/// Save a report where the household chose: "csv" or "pdf". Exports only on request (spec).
#[tauri::command]
pub async fn export_report(state: State<'_, AppState>, key: String, path: String, format: String, today: String) -> Result<(), String> {
    state.with_db(|c| {
        let r = crate::reports::build::build(c, &key, &today).map_err(err)?;
        let bytes = match format.as_str() {
            "csv" => crate::reports::csv::bytes(&r).map_err(err)?,
            "pdf" => crate::reports::pdf::bytes(&r),
            _ => return Err("Choose CSV or PDF.".into()),
        };
        std::fs::write(&path, bytes).map_err(err)?;
        db::log_change(c, "report", None, "exported", &format!("{} saved as {}", r.title, format.to_uppercase())).map_err(err)?;
        Ok(())
    })
}

/// Take this month's snapshot (and today's, during an emergency) if not yet taken.
#[tauri::command]
pub async fn take_snapshots(state: State<'_, AppState>, today: String) -> Result<usize, String> {
    state.with_db(|c| crate::reports::take_due(c, &today).map_err(err))
}

#[tauri::command]
pub async fn checkins(state: State<'_, AppState>, today: String) -> Result<crate::reports::matters::Checkins, String> {
    state.with_db(|c| crate::reports::matters::checkins(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_checkin(state: State<'_, AppState>, checkin: crate::reports::matters::Checkin) -> Result<(), String> {
    state.with_db(|c| crate::reports::matters::save_checkin(c, &checkin).map_err(err))
}

#[tauri::command]
pub async fn trap_alerts(state: State<'_, AppState>, today: String) -> Result<Vec<crate::reports::matters::Trap>, String> {
    state.with_db(|c| crate::reports::matters::traps(c, &today).map_err(err))
}

// ------------------------------------------------------------ batch H: complexity

use crate::complexity;

#[tauri::command]
pub async fn household_systems(state: State<'_, AppState>) -> Result<Vec<complexity::HouseholdSystem>, String> {
    state.with_db(|c| complexity::systems(c).map_err(err))
}

#[tauri::command]
pub async fn save_household_system(state: State<'_, AppState>, id: Option<String>, system: complexity::SystemInput) -> Result<String, String> {
    state.with_db(|c| complexity::save_system(c, id.as_deref(), &system).map_err(err))
}

#[tauri::command]
pub async fn delete_household_system(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| complexity::delete_system(c, &id).map_err(err))
}

/// What fails, round by round, for every input the systems name.
#[tauri::command]
pub async fn cascades(state: State<'_, AppState>) -> Result<Vec<complexity::Cascade>, String> {
    state.with_db(|c| complexity::cascades(c).map_err(err))
}

#[tauri::command]
pub async fn hazard_triggers(state: State<'_, AppState>) -> Result<Vec<complexity::Trigger>, String> {
    state.with_db(|c| complexity::triggers(c).map_err(err))
}

#[tauri::command]
pub async fn save_hazard_trigger(state: State<'_, AppState>, id: Option<String>, trigger: complexity::TriggerInput) -> Result<String, String> {
    state.with_db(|c| complexity::save_trigger(c, id.as_deref(), &trigger).map_err(err))
}

#[tauri::command]
pub async fn delete_hazard_trigger(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| complexity::delete_trigger(c, &id).map_err(err))
}

// ------------------------------------------------------------ batch C: shopping

/// Kinds of vendor, with well-known chains for each.
#[tauri::command]
pub async fn vendor_kinds() -> Result<Vec<crate::shopping::VendorKind>, String> {
    Ok(crate::shopping::vendor_kinds())
}

#[tauri::command]
pub async fn stores(state: State<'_, AppState>) -> Result<Vec<crate::shopping::Store>, String> {
    state.with_db(|c| crate::shopping::stores(c).map_err(err))
}

#[tauri::command]
pub async fn save_store(state: State<'_, AppState>, id: Option<String>, input: crate::shopping::StoreInput) -> Result<String, String> {
    state.with_db(|c| crate::shopping::save_store(c, id.as_deref(), &input).map_err(err))
}

#[tauri::command]
pub async fn delete_store(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::shopping::delete_store(c, &id).map_err(err))
}

#[tauri::command]
pub async fn product_vendor(state: State<'_, AppState>, id: String) -> Result<crate::shopping::ProductVendor, String> {
    state.with_db(|c| crate::shopping::product_vendor(c, &id).map_err(err))
}

#[tauri::command]
pub async fn set_product_vendor(state: State<'_, AppState>, id: String, vendor_kind: Option<String>, store_ids: Vec<String>) -> Result<(), String> {
    state.with_db(|c| crate::shopping::set_product_vendor(c, &id, vendor_kind.as_deref(), &store_ids).map_err(err))
}

/// The stockpile's shopping list with the spending split.
#[tauri::command]
pub async fn shopping_list(state: State<'_, AppState>, today: String) -> Result<crate::shopping::ShopList, String> {
    state.with_db(|c| crate::shopping::list(c, &today).map_err(err))
}

/// The household's own split across need tiers; None goes back to the default.
#[tauri::command]
pub async fn save_shop_split(state: State<'_, AppState>, split: Option<Vec<crate::shopping::TierShare>>) -> Result<(), String> {
    state.with_db(|c| crate::shopping::save_split(c, split.as_deref()).map_err(err))
}

/// Finish a shopping trip: what was bought goes into the stockpile.
#[tauri::command]
pub async fn finish_trip(state: State<'_, AppState>, trip: crate::shopping::TripInput) -> Result<crate::shopping::TripDone, String> {
    state.with_db(|c| crate::shopping::finish_trip(c, &trip).map_err(err))
}

#[tauri::command]
pub async fn shopping_trips(state: State<'_, AppState>) -> Result<Vec<crate::shopping::TripSummary>, String> {
    state.with_db(|c| crate::shopping::trips(c).map_err(err))
}

/// About how many days the everyday pantry lasts (used first; never scored).
#[tauri::command]
pub async fn pantry_days(state: State<'_, AppState>) -> Result<Option<f64>, String> {
    state.with_db(|c| crate::shopping::pantry_days(c).map_err(err))
}

#[tauri::command]
pub async fn set_pantry_days(state: State<'_, AppState>, days: Option<f64>) -> Result<(), String> {
    state.with_db(|c| crate::shopping::set_pantry_days(c, days).map_err(err))
}

// ----------------------------------------------------------- batch C: medicines

#[tauri::command]
pub async fn medicines(state: State<'_, AppState>, today: String) -> Result<Vec<crate::medicine::MedPlan>, String> {
    state.with_db(|c| crate::medicine::meds(c, &today).map_err(err))
}

#[tauri::command]
pub async fn save_medicine(state: State<'_, AppState>, id: Option<String>, input: crate::medicine::MedInput) -> Result<String, String> {
    state.with_db(|c| crate::medicine::save_med(c, id.as_deref(), &input).map_err(err))
}

#[tauri::command]
pub async fn delete_medicine(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::medicine::delete_med(c, &id).map_err(err))
}

/// The cited dosing lines that match one medicine record, for its person.
#[tauri::command]
pub async fn dosing_for(state: State<'_, AppState>, id: String, today: String) -> Result<Vec<crate::medicine::DoseGuide>, String> {
    state.with_db(|c| crate::medicine::dosing_for(c, &id, &today).map_err(err))
}

/// The whole dosing reference: what never to give, and every table.
#[tauri::command]
pub async fn dosing_reference() -> Result<crate::medicine::DosingReference, String> {
    Ok(crate::medicine::dosing_reference())
}

// ------------------------------------------------- before you begin, and where

#[tauri::command]
pub async fn acknowledgments(state: State<'_, AppState>) -> Result<crate::welcome::AckState, String> {
    state.with_db(|c| crate::welcome::state(c, crate::welcome::APP_VERSION).map_err(err))
}

#[tauri::command]
pub async fn acknowledge(state: State<'_, AppState>, keys: Vec<String>) -> Result<(), String> {
    state.with_db(|c| crate::welcome::acknowledge(c, crate::welcome::APP_VERSION, &keys).map_err(err))
}

#[tauri::command]
pub async fn find_town(query: String, state_code: Option<String>) -> Result<Vec<crate::location::PlaceHit>, String> {
    Ok(crate::location::find_town(&query, state_code.as_deref()))
}

#[tauri::command]
pub async fn zip_place(zip: String) -> Result<crate::location::ZipPlace, String> {
    // Any North American ZIP or postal code (batch W).
    crate::location::code_place(&zip).ok_or_else(|| "That is not a ZIP or postal code in the lists. Check it, or find it from the town.".to_string())
}

#[tauri::command]
pub async fn whereabouts(state: State<'_, AppState>) -> Result<crate::location::Whereabouts, String> {
    state.with_db(|c| crate::location::whereabouts(c).map_err(err))
}

#[tauri::command]
pub async fn set_home_zip(state: State<'_, AppState>, zip: String) -> Result<(), String> {
    state.with_db(|c| crate::location::set_home(c, &zip).map_err(err))
}

#[tauri::command]
pub async fn set_current_zip(state: State<'_, AppState>, zip: Option<String>) -> Result<(), String> {
    state.with_db(|c| crate::location::set_current(c, zip.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn review_acknowledgments(state: State<'_, AppState>) -> Result<(), String> {
    state.with_db(|c| crate::welcome::review(c).map_err(err))
}

// ------------------------------------------------------- where am I now (batch W)

#[tauri::command]
pub async fn locate(query: String, region: Option<String>) -> Result<Vec<crate::location::here::Spot>, String> {
    crate::location::here::locate(&query, region.as_deref()).map_err(err)
}

#[tauri::command]
pub async fn where_now(state: State<'_, AppState>, today: String) -> Result<crate::location::here::WhereNow, String> {
    state.with_db(|c| crate::location::here::where_now(c, &today).map_err(err))
}

/// Set where the household is now (a place from `locate`, or a map point), or clear it (back home).
#[tauri::command]
pub async fn set_location(state: State<'_, AppState>, spot: Option<crate::location::here::Spot>) -> Result<(), String> {
    state.with_db(|c| crate::location::here::set_current(c, spot.as_ref()).map_err(err))
}

#[tauri::command]
pub async fn on_foot(state: State<'_, AppState>, today: String, days: f64) -> Result<bo::towns::Reach, String> {
    state.with_db(|c| crate::location::here::on_foot(c, &today, days).map_err(err))
}

#[tauri::command]
pub async fn towns_in_reach_at(lat: f64, lon: f64, label: String, range_miles: f64) -> Result<bo::towns::Reach, String> {
    bo::towns::in_reach_from((lat, lon), &label, range_miles).map_err(err)
}

/// The clickable North America map (Natural Earth, projected): JSON text.
#[tauri::command]
pub async fn na_map() -> Result<String, String> {
    Ok(crate::location::na::MAP_JSON.to_string())
}

/// What a map point or a town is near: the nearest town and postal code.
#[tauri::command]
pub async fn place_at(lat: f64, lon: f64) -> Result<crate::location::here::Spot, String> {
    Ok(crate::location::here::spot_at(lat, lon, "map"))
}

#[tauri::command]
pub async fn postal_near(lat: f64, lon: f64) -> Result<Option<String>, String> {
    Ok(crate::location::here::postal_near(lat, lon))
}

// ------------------------------------------------------------- longevity (batch F)

#[tauri::command]
pub async fn longevity(state: State<'_, AppState>, product_id: String) -> Result<crate::longevity::Longevity, String> {
    state.with_db(|c| crate::longevity::of(c, &product_id).map_err(err))
}

/// The household's own ratings (1-5 by dimension), or null to go back to the defaults.
#[tauri::command]
pub async fn save_longevity(state: State<'_, AppState>, product_id: String, ratings: Option<std::collections::BTreeMap<String, u8>>) -> Result<(), String> {
    state.with_db(|c| crate::longevity::save(c, &product_id, ratings.as_ref()).map_err(err))
}

#[tauri::command]
pub async fn longevity_standard() -> Result<crate::longevity::Standard, String> {
    Ok(crate::longevity::standard())
}

#[tauri::command]
pub async fn longevity_scores(state: State<'_, AppState>) -> Result<std::collections::HashMap<String, f64>, String> {
    state.with_db(|c| crate::longevity::scores(c).map_err(err))
}

// ------------------------------------------------------------ Phase 9: Community

use crate::community::{courier, decide, identity, ledger as aid, peers as pr, share as sh};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityView {
    pub me: Option<identity::SelfView>,
    pub deciders: Option<decide::Deciders>,
    /// Why no one can decide yet (no head of household marked), in words.
    pub deciders_problem: Option<String>,
    pub peers: Vec<pr::PeerView>,
    pub categories: Vec<(String, String)>,
    pub aid_kinds: Vec<(String, String)>,
    pub optouts: Vec<String>,
    pub courier_folder: String,
}

#[tauri::command]
pub async fn community(state: State<'_, AppState>, today: String) -> Result<CommunityView, String> {
    state.with_db(|c| {
        let (deciders, problem) = match decide::deciders(c, &today) {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Ok(CommunityView {
            me: identity::view(c).map_err(err)?,
            deciders,
            deciders_problem: problem,
            peers: if identity::me(c).map_err(err)?.is_some() { pr::list(c, &today).map_err(err)? } else { vec![] },
            categories: sh::CATEGORIES.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
            aid_kinds: aid::KINDS.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
            optouts: sh::optouts(c).map_err(err)?.into_iter().collect(),
            courier_folder: courier::FOLDER.into(),
        })
    })
}

#[tauri::command]
pub async fn community_create(state: State<'_, AppState>, name: String, group: Option<String>) -> Result<identity::SelfView, String> {
    state.with_db(|c| identity::create(c, &name, group.as_deref()).map_err(err))
}

#[tauri::command]
pub async fn community_update(state: State<'_, AppState>, name: String, group: Option<String>) -> Result<identity::SelfView, String> {
    state.with_db(|c| identity::update(c, &name, group.as_deref()).map_err(err))
}

/// The household card as text (for a file now, a QR code later).
#[tauri::command]
pub async fn community_card(state: State<'_, AppState>) -> Result<String, String> {
    state.with_db(|c| Ok(serde_json::to_string(&identity::card(c).map_err(err)?).expect("json")))
}

#[tauri::command]
pub async fn community_save_card(state: State<'_, AppState>, path: String) -> Result<(), String> {
    state.with_db(|c| {
        let text = serde_json::to_string_pretty(&identity::card(c).map_err(err)?).expect("json");
        std::fs::write(&path, text).map_err(|e| format!("Could not save the card: {e}"))?;
        db::log_change(c, "community", None, "exported", "Household card saved for pairing").map_err(err)
    })
}

#[tauri::command]
pub async fn community_pair(state: State<'_, AppState>, path: String, words: String, agreed: Vec<String>, today: String) -> Result<pr::PeerView, String> {
    state.not_in_practice()?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not read that file: {e}"))?;
    state.with_db(|c| pr::pair(c, &text, &words, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn community_set_shares(
    state: State<'_, AppState>,
    id: String,
    categories: Vec<String>,
    contacts: Vec<String>,
    agreed: Vec<String>,
    today: String,
) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::set_shares(c, &id, &categories, &contacts, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn community_set_level(state: State<'_, AppState>, id: String, level: String, agreed: Vec<String>, today: String) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::set_level(c, &id, &level, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn community_reconfirm(state: State<'_, AppState>, id: String, today: String) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::reconfirm(c, &id, &today).map_err(err))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn community_close_check(state: State<'_, AppState>, id: String, still_close: bool, agreed: Vec<String>, today: String) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::close_check(c, &id, still_close, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn community_revoke(state: State<'_, AppState>, id: String, by: String, today: String) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::revoke(c, &id, &by, &today).map_err(err))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn community_link_person(state: State<'_, AppState>, id: String, person_id: String, on: bool, today: String) -> Result<pr::PeerView, String> {
    state.with_db(|c| pr::link_person(c, &id, &person_id, on, &today).map_err(err))
}

#[tauri::command]
pub async fn community_send(state: State<'_, AppState>, folder: String, today: String) -> Result<courier::SendResult, String> {
    state.with_db(|c| courier::send(c, std::path::Path::new(&folder), &today).map_err(err))
}

#[tauri::command]
pub async fn community_receive(state: State<'_, AppState>, folder: String, today: String) -> Result<courier::ReceiveResult, String> {
    state.with_db(|c| courier::receive(c, std::path::Path::new(&folder), &today).map_err(err))
}

/// Open one package file (sent by any means). Returns the sending household's name.
#[tauri::command]
pub async fn community_open_package(state: State<'_, AppState>, path: String, today: String) -> Result<String, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not read that file: {e}"))?;
    state.with_db(|c| {
        courier::accept(c, &text, &today).map_err(|r| if r == "for another household" { "That package is for another household.".to_string() } else { r })
    })
}

/// Save one household's package to a file of the household's choosing.
#[tauri::command]
pub async fn community_save_package(state: State<'_, AppState>, id: String, path: String, today: String) -> Result<(), String> {
    state.with_db(|c| {
        let p = courier::package_for(c, &id, &today).map_err(err)?;
        std::fs::write(&path, p.to_text()).map_err(|e| format!("Could not save the package: {e}"))
    })
}

#[tauri::command]
pub async fn community_ledger(state: State<'_, AppState>, peer: Option<String>, today: String) -> Result<Vec<aid::AidRow>, String> {
    state.with_db(|c| aid::list(c, peer.as_deref(), &today).map_err(err))
}

#[tauri::command]
pub async fn community_add_aid(state: State<'_, AppState>, input: aid::AidInput) -> Result<String, String> {
    state.with_db(|c| aid::add(c, &input).map_err(err))
}

#[tauri::command]
pub async fn community_aid_returned(state: State<'_, AppState>, id: String, on: String) -> Result<(), String> {
    state.with_db(|c| aid::returned(c, &id, &on).map_err(err))
}

#[tauri::command]
pub async fn community_remove_aid(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| aid::remove(c, &id).map_err(err))
}

/// Save the household key, sealed with the recovery key. The recovery key is checked
/// against this installation first, so the file can always be opened later with it.
#[tauri::command]
pub async fn community_save_key(state: State<'_, AppState>, path: String, recovery: String) -> Result<(), String> {
    let kf = state.vault.read_keys().map_err(err)?;
    kf.unlock_with_recovery(&recovery).map_err(|_| "That is not this installation's current recovery key.".to_string())?;
    state.with_db(|c| {
        let text = identity::key_file(c, &recovery).map_err(err)?;
        std::fs::write(&path, text).map_err(|e| format!("Could not save the household key: {e}"))
    })
}

#[tauri::command]
pub async fn community_restore_key(state: State<'_, AppState>, path: String, recovery: String) -> Result<identity::SelfView, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not read that file: {e}"))?;
    state.with_db(|c| identity::restore_key(c, &text, &recovery).map_err(err))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_missing(state: State<'_, AppState>, person_id: String, since: Option<String>) -> Result<(), String> {
    state.with_db(|c| decide::set_missing(c, &person_id, since.as_deref()).map_err(err))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn community_set_optout(state: State<'_, AppState>, person_id: String, out: bool) -> Result<(), String> {
    state.with_db(|c| sh::set_optout(c, &person_id, out).map_err(err))
}

// ------------------------------------------------- Phase 9: simple mode

/// The Community Sharing folder: one place on this computer that every way of exchange
/// feeds into and draws from (the author's choice, 2026-11-25). Default:
/// Documents\Adjuvandum Community; the household may choose another.
fn sharing_folder(app: &tauri::AppHandle, c: &Connection) -> Result<PathBuf, String> {
    Ok(sharing_folder_noted(app, c)?.0)
}

/// The automatic folder: Documents\Adjuvandum Community, or, if Documents can't be used,
/// "Community" inside the app's own data folder (the one in use, so a development or test run
/// never writes into the household's real folder: review finding 7). The app makes it; the
/// household does nothing.
fn default_sharing_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    let state = app.state::<AppState>();
    for t in sharing_candidates(app.path().document_dir().ok(), state.vault.dir()) {
        if std::fs::create_dir_all(&t).is_ok() {
            return Ok(t);
        }
    }
    Err("This computer would not let the app make its Community Sharing folder. Check that the Documents folder exists and can be written to.".into())
}

/// Where the automatic folder may go, in order.
fn sharing_candidates(documents: Option<PathBuf>, data_dir: &std::path::Path) -> Vec<PathBuf> {
    documents.map(|d| d.join("Adjuvandum Community")).into_iter().chain([data_dir.join("Community")]).collect()
}

/// The folder in use, and a note when a chosen folder could not be reached (a drive
/// unplugged, a folder moved): then the automatic one is used instead, and nothing stops.
fn sharing_folder_noted(app: &tauri::AppHandle, c: &Connection) -> Result<(PathBuf, Option<String>), String> {
    use rusqlite::OptionalExtension;
    let set: Option<String> = c
        .query_row("SELECT value FROM household_setting WHERE key = 'community_folder'", [], |r| r.get(0))
        .optional()
        .map_err(err)?;
    if let Some(chosen) = set.filter(|s| !s.trim().is_empty()) {
        let dir = PathBuf::from(&chosen);
        if std::fs::create_dir_all(&dir).is_ok() {
            return Ok((dir, None));
        }
        let auto = default_sharing_folder(app)?;
        return Ok((
            auto.clone(),
            Some(format!("The folder you chose ({chosen}) can't be reached right now, so the automatic one is used: {}.", auto.display())),
        ));
    }
    Ok((default_sharing_folder(app)?, None))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub sharing_folder: String,
    /// Set when a chosen folder could not be reached and the automatic one is in use.
    pub folder_note: Option<String>,
    /// The household chose its own folder (else the automatic one).
    pub chosen: bool,
    /// USB sticks and SD cards plugged in now.
    pub sticks: Vec<String>,
}

#[tauri::command]
pub async fn community_places(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Places, String> {
    state.with_db(|c| {
        use rusqlite::OptionalExtension;
        let (folder, note) = sharing_folder_noted(&app, c)?;
        let chosen: Option<String> = c
            .query_row("SELECT value FROM household_setting WHERE key = 'community_folder'", [], |r| r.get(0))
            .optional()
            .map_err(err)?;
        Ok(Places {
            sharing_folder: folder.display().to_string(),
            folder_note: note,
            chosen: chosen.is_some_and(|s| !s.trim().is_empty()),
            sticks: courier::removable_drives().iter().map(|p| p.display().to_string()).collect(),
        })
    })
}

#[tauri::command]
pub async fn community_set_folder(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !path.trim().is_empty() && courier::removable_drives().iter().any(|d| p.starts_with(d)) {
        return Err("Keep the Community Sharing folder on this computer, not on a USB stick or SD card: the stick is found by itself when you Meet or Swap news.".into());
    }
    state.with_db(|c| {
        if path.trim().is_empty() {
            c.execute("DELETE FROM household_setting WHERE key = 'community_folder'", []).map_err(err)?;
            return db::log_change(c, "settings", None, "updated", "Community Sharing folder: back to the automatic one").map_err(err);
        }
        c.execute(
            "INSERT INTO household_setting (key, value, modified_at) VALUES ('community_folder', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
            rusqlite::params![path, db::now_iso()],
        )
        .map_err(err)?;
        db::log_change(c, "settings", None, "updated", "Community Sharing folder changed").map_err(err)
    })
}

fn pick_stick(stick: Option<String>) -> Option<PathBuf> {
    stick.map(PathBuf::from).or_else(|| courier::removable_drives().into_iter().next())
}

/// Swap news: the sharing folder, and the stick if one is plugged in (or the one chosen).
#[tauri::command]
pub async fn community_swap(app: tauri::AppHandle, state: State<'_, AppState>, stick: Option<String>, today: String) -> Result<courier::SwapResult, String> {
    state.not_in_practice()?;
    state.with_db(|c| {
        let folder = sharing_folder(&app, c)?;
        let s = pick_stick(stick);
        courier::swap(c, &folder, s.as_deref(), &today).map_err(err)
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetStep {
    pub stick: Option<String>,
    /// Other households' cards found on the stick or in the sharing folder.
    pub cards: Vec<courier::FoundCard>,
}

/// Meeting: put our card on the stick (and in the sharing folder), and look for theirs.
#[tauri::command]
pub async fn community_meet(app: tauri::AppHandle, state: State<'_, AppState>, stick: Option<String>) -> Result<MeetStep, String> {
    state.with_db(|c| {
        let folder = sharing_folder(&app, c)?;
        let s = pick_stick(stick);
        courier::put_card(c, &folder).map_err(err)?;
        if let Some(st) = &s {
            courier::put_card(c, st).map_err(err)?;
        }
        // Cards in this computer's folder move into the encrypted database (the plain file is
        // deleted); cards on the stick are read and kept, and left where the other household put them.
        courier::cards_in(c, &folder, true).map_err(err)?;
        if let Some(st) = &s {
            courier::cards_in(c, st, false).map_err(err)?;
        }
        // Every card kept, from here, Meet nearby or the camera, newest first.
        let cards = courier::kept_cards(c).map_err(err)?;
        Ok(MeetStep { stick: s.map(|p| p.display().to_string()), cards })
    })
}

/// Finish meeting: pair (their card + their six words + both agree) and start sharing what was ticked.
#[tauri::command]
pub async fn community_meet_finish(
    state: State<'_, AppState>,
    path: String,
    words: String,
    agreed: Vec<String>,
    categories: Vec<String>,
    today: String,
) -> Result<pr::PeerView, String> {
    state.with_db(|c| {
        let text = courier::card_text(c, &path).map_err(err)?;
        let p = pr::pair(c, &text, &words, &agreed, &today).map_err(err)?;
        let cats: Vec<String> = categories.into_iter().filter(|k| k != "town" || p.level == "cooperation").collect();
        pr::set_shares(c, &p.id, &cats, &[], &agreed, &today).map_err(err)
    })
}

#[tauri::command]
pub async fn community_aid_arrived(state: State<'_, AppState>, id: String, on: String) -> Result<(), String> {
    state.with_db(|c| aid::arrived(c, &id, &on).map_err(err))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn community_loans_for(state: State<'_, AppState>, product_id: String, today: String) -> Result<Vec<aid::LoanOut>, String> {
    state.with_db(|c| aid::loans_for(c, &product_id, &today).map_err(err))
}

/// Items out on loan through the aid ledger, by product: for the Inventory list.
#[tauri::command]
pub async fn community_loans_out(state: State<'_, AppState>) -> Result<std::collections::BTreeMap<String, Vec<String>>, String> {
    state.with_db(|c| aid::loans_out(c).map_err(err))
}

// ------------------------------------------------- Phase 9: QR codes (a backup to Bluetooth)

/// Our sealed package for one household, as text for a loop of QR codes.
#[tauri::command]
pub async fn community_package_text(state: State<'_, AppState>, id: String, today: String) -> Result<String, String> {
    state.with_db(|c| Ok(courier::package_for(c, &id, &today).map_err(err)?.to_text()))
}

/// A package read off the other laptop's screen. Returns the sending household's name.
#[tauri::command]
pub async fn community_accept_text(state: State<'_, AppState>, text: String, today: String) -> Result<String, String> {
    state.with_db(|c| {
        courier::accept(c, &text, &today).map_err(|r| if r == "for another household" { "That code is for another household.".to_string() } else { r })
    })
}

/// A household card read by the camera: checked, then kept in the encrypted database with any
/// others, so meeting goes on as it does with the stick.
#[tauri::command]
pub async fn community_card_in(state: State<'_, AppState>, text: String) -> Result<courier::FoundCard, String> {
    state.with_db(|c| courier::keep_card(c, &text).map_err(err))
}

/// Inventory view: tick a non-perishable as used up, or kept and reused.
#[tauri::command]
pub async fn set_keep_kind(state: State<'_, AppState>, id: String, kind: Option<String>) -> Result<(), String> {
    state.with_db(|c| inventory::views::set_keep_kind(c, &id, kind.as_deref()).map_err(err))
}

// ---------------------------------------------------------------- Phase 9 stage 2: requests

use crate::community::requests as rq;

#[tauri::command]
pub async fn community_requests(state: State<'_, AppState>, today: String) -> Result<rq::Board, String> {
    state.with_db(|c| rq::board(c, &today).map_err(err))
}

#[tauri::command]
pub async fn community_post_request(state: State<'_, AppState>, input: rq::PostInput, agreed: Vec<String>, today: String) -> Result<String, String> {
    state.with_db(|c| rq::post(c, &input, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn community_close_request(state: State<'_, AppState>, id: String, today: String) -> Result<(), String> {
    state.with_db(|c| rq::close(c, &id, &today).map_err(err))
}

#[tauri::command]
pub async fn community_remove_request(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| rq::remove(c, &id).map_err(err))
}

#[tauri::command]
pub async fn community_answer_request(state: State<'_, AppState>, id: String, note: Option<String>, withdrawn: bool, today: String) -> Result<(), String> {
    state.with_db(|c| rq::answer(c, &id, note.as_deref(), withdrawn, &today).map_err(err))
}

#[tauri::command]
pub async fn community_relay_request(state: State<'_, AppState>, id: String, on: bool, today: String) -> Result<(), String> {
    state.with_db(|c| rq::relay(c, &id, on, &today).map_err(err))
}


// ---------------------------------------------------------------- Prepare for a visit

use crate::community::visit;

#[tauri::command]
pub async fn community_visit(state: State<'_, AppState>, peer: String, today: String) -> Result<visit::Visit, String> {
    state.with_db(|c| visit::view(c, &peer, &today).map_err(err))
}

#[tauri::command]
pub async fn community_visit_draft(state: State<'_, AppState>, peer: String, items: Vec<visit::VisitItem>, notes: String, today: String) -> Result<visit::Visit, String> {
    state.with_db(|c| visit::save_draft(c, &peer, &items, &notes, &today).map_err(err))
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn community_visit_agree(
    state: State<'_, AppState>,
    peer: String,
    categories: Vec<String>,
    contacts: Vec<String>,
    items: Vec<visit::VisitItem>,
    notes: String,
    agreed: Vec<String>,
    today: String,
) -> Result<visit::Visit, String> {
    state.with_db(|c| visit::agree(c, &peer, &categories, &contacts, &items, &notes, &agreed, &today).map_err(err))
}

// ---------------------------------------------------------------- Swap news nearby, Meet nearby

use crate::community::nearby;

struct AppDb(tauri::AppHandle);
impl nearby::Db for AppDb {
    fn run(&self, f: &mut dyn FnMut(&Connection) -> Result<(), String>) -> Result<(), String> {
        use tauri::Manager;
        self.0.state::<AppState>().with_db(|c| f(c))
    }
}

struct AppSink(tauri::AppHandle);
impl nearby::Sink for AppSink {
    fn event(&self, e: nearby::Event) {
        use tauri::Emitter;
        let _ = self.0.emit("community-nearby", e);
    }
}

/// Open the nearby window (mode "swap" or "meet"). It closes by itself after three minutes.
#[tauri::command]
pub async fn community_nearby_start(app: tauri::AppHandle, state: State<'_, AppState>, mode: String, today: String) -> Result<(), String> {
    state.not_in_practice()?;
    let mode = match mode.as_str() {
        "swap" => nearby::Mode::Swap,
        "meet" => nearby::Mode::Meet,
        _ => return Err("Unknown way of meeting.".into()),
    };
    if let Some(h) = state.nearby.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
    let cfg = nearby::Config { mode, today, group: nearby::GROUP, port: nearby::PORT, open_for: nearby::OPEN_FOR, table: None, seats: None, wire: None, bluetooth: true };
    let h = nearby::start(std::sync::Arc::new(AppDb(app.clone())), std::sync::Arc::new(AppSink(app.clone())), cfg)?;
    *state.nearby.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    Ok(())
}

#[tauri::command]
pub async fn community_nearby_stop(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(h) = state.nearby.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
    Ok(())
}

// ---------------------------------------------------------------- The Table (docs/features/exchange-table.md)

use crate::community::exchange as xc;
use crate::community::table::{self as tb, Msg, Table};

impl AppState {
    /// The household the Table's window is dealing with now (the only one, or the one chosen).
    fn table(&self) -> Result<std::sync::Arc<Table>, String> {
        self.seats()?.focused().ok_or_else(|| "No one has sat down at the table yet.".to_string())
    }
    fn seats(&self) -> Result<std::sync::Arc<tb::Seats>, String> {
        // Locked or in kids' mode: the Table refuses everything, even what works from memory.
        self.with_db(|_| Ok(()))?;
        self.table.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, s)| s.clone()).ok_or_else(|| "No table is open. Go to the Table from the Village.".to_string())
    }
    /// Close the connection (the window closed, or a new table opened).
    pub fn close_table(&self) {
        if let Some((h, _)) = self.table.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.stop();
        }
    }
}

/// Go to the Table: only with a paired household. Opens the Table's own window and starts looking.
#[tauri::command]
pub async fn table_open(app: tauri::AppHandle, state: State<'_, AppState>, peer: String, today: String) -> Result<(), String> {
    state.not_in_practice()?;
    use tauri::Manager;
    let (me, name) = state.with_db(|c| {
        let me = identity::require_me(c).map_err(err)?.household_id;
        let name = xc::can_open(c, &peer).map_err(err)?;
        Ok((me, name))
    })?;
    // One way of meeting at a time: Swap news or Meet nearby closes.
    if let Some(h) = state.nearby.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
    state.close_table();
    let seats = std::sync::Arc::new(tb::Seats::new(&me, "table", vec![peer.clone()]));
    let t = seats.seat(&peer, &name)?;
    let cfg = nearby::Config {
        mode: nearby::Mode::Table,
        today,
        group: nearby::GROUP,
        port: nearby::PORT,
        open_for: nearby::OPEN_FOR,
        table: Some(t.clone()),
        seats: None,
        wire: None,
        bluetooth: true,
    };
    let h = nearby::start(std::sync::Arc::new(AppDb(app.clone())), std::sync::Arc::new(AppSink(app.clone())), cfg)?;
    *state.table.lock().unwrap_or_else(|e| e.into_inner()) = Some((h, seats));
    match app.get_webview_window("table") {
        Some(w) => {
            let _ = w.set_title(&format!("The Table: {name}"));
            let _ = w.set_focus();
        }
        None => {
            tauri::WebviewWindowBuilder::new(&app, "table", tauri::WebviewUrl::App("index.html?window=table".into()))
                .additional_browser_args(crate::BROWSER_ARGS)
                .title(format!("The Table: {name}"))
                .inner_size(1280.0, 820.0)
                .min_inner_size(720.0, 520.0)
                .center()
                .build()
                .map_err(|e| format!("Could not open the Table's window: {e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn table_view(state: State<'_, AppState>) -> Result<Option<tb::TableView>, String> {
    Ok(state.seats().ok().and_then(|s| s.focused()).map(|t| t.view()))
}

/// Several households at one table (author, 2026-11-30 and 2026-12-01): a Fellowship table (invited, up to
/// 9 households) or a Village meeting (any paired household that comes). Every computer connects to every
/// other; each pair has its own sealed table, record and closing number.
#[tauri::command]
pub async fn table_open_seats(app: tauri::AppHandle, state: State<'_, AppState>, kind: String, peers: Vec<String>, today: String) -> Result<(), String> {
    state.not_in_practice()?;
    use tauri::Manager;
    if kind != "fellowship" && kind != "village" {
        return Err("Choose a Fellowship table or a Village meeting.".into());
    }
    if kind == "fellowship" && peers.is_empty() {
        return Err("Choose the households to sit with.".into());
    }
    if kind == "fellowship" && peers.len() + 1 > tb::FELLOWSHIP_MAX {
        return Err(format!("A Fellowship table seats up to {} households, this one included: choose fewer.", tb::FELLOWSHIP_MAX));
    }
    let (me, names) = state.with_db(|c| {
        let me = identity::require_me(c).map_err(err)?.household_id;
        let names = peers.iter().map(|p| xc::can_open(c, p).map_err(err)).collect::<Result<Vec<_>, _>>()?;
        Ok((me, names))
    })?;
    if let Some(h) = state.nearby.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
    state.close_table();
    let seats = std::sync::Arc::new(tb::Seats::new(&me, &kind, peers.clone()));
    for (p, n) in peers.iter().zip(&names) {
        seats.seat(p, n)?;
    }
    let cfg = nearby::Config {
        mode: nearby::Mode::Table,
        today,
        group: nearby::GROUP,
        port: nearby::PORT,
        // Open while the meeting lasts (the window closing ends it), not three minutes.
        open_for: std::time::Duration::from_secs(4 * 3600),
        table: None,
        seats: Some(seats.clone()),
        wire: None,
        bluetooth: true,
    };
    let h = nearby::start(std::sync::Arc::new(AppDb(app.clone())), std::sync::Arc::new(AppSink(app.clone())), cfg)?;
    *state.table.lock().unwrap_or_else(|e| e.into_inner()) = Some((h, seats));
    let title = if kind == "village" { "The Table: Village meeting".to_string() } else { format!("The Table: Fellowship ({} households)", peers.len() + 1) };
    match app.get_webview_window("table") {
        Some(w) => {
            let _ = w.set_title(&title);
            let _ = w.set_focus();
        }
        None => {
            tauri::WebviewWindowBuilder::new(&app, "table", tauri::WebviewUrl::App("index.html?window=table".into()))
                .additional_browser_args(crate::BROWSER_ARGS)
                .title(title)
                .inner_size(1360.0, 860.0)
                .min_inner_size(720.0, 520.0)
                .center()
                .build()
                .map_err(|e| format!("Could not open the Table's window: {e}"))?;
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatsView {
    /// "table", "fellowship" or "village".
    pub kind: String,
    pub focus: Option<String>,
    pub tables: Vec<tb::TableView>,
    /// A Village meeting: households at the table not paired with this one (they can be met, then dealt with).
    pub unpaired: usize,
    pub max: usize,
}

#[tauri::command]
pub async fn table_seats(state: State<'_, AppState>) -> Result<Option<SeatsView>, String> {
    let Ok(s) = state.seats() else { return Ok(None) };
    let unpaired = s.unpaired.lock().unwrap_or_else(|e| e.into_inner()).len();
    let view = SeatsView {
        kind: s.kind.clone(),
        focus: s.focused().map(|t| t.peer_id.clone()),
        tables: s.all().iter().map(|t| t.view()).collect(),
        unpaired,
        max: s.max + 1,
    };
    Ok(Some(view))
}

/// Deal with this household now: every table command acts on it.
#[tauri::command]
pub async fn table_focus(state: State<'_, AppState>, peer: String) -> Result<(), String> {
    state.seats()?.focus(&peer)
}

/// What one seated household shared when it sat down ("They have", for every household at the table).
#[tauri::command]
pub async fn table_their_side_of(state: State<'_, AppState>, peer: String, today: String) -> Result<xc::TheirSide, String> {
    if state.seats()?.get(&peer).is_none() {
        return Err("That household is not at the table.".into());
    }
    state.with_db(|c| xc::their_side(c, &peer, &today).map_err(err))
}

/// Who goes? at the table (author, 2026-12-01): "We'll go" (or not) for an errand, said to every
/// household seated, each over its own sealed table.
#[tauri::command]
pub async fn table_goes(state: State<'_, AppState>, errand: String, going: bool) -> Result<(), String> {
    let errand = errand.trim().to_string();
    if errand.is_empty() {
        return Err("Say which errand.".into());
    }
    let by = state.with_db(|c| Ok(identity::require_me(c).map_err(err)?.name))?;
    let seats = state.seats()?;
    let seated = seats.seated();
    if seated.is_empty() {
        return Err("No one has sat down at the table yet.".into());
    }
    for t in seated {
        t.send(Msg::Goes { errand: errand.clone(), by: by.clone(), going })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn table_leave(state: State<'_, AppState>) -> Result<(), String> {
    state.close_table();
    Ok(())
}

#[tauri::command]
pub async fn table_tray(state: State<'_, AppState>, today: String) -> Result<xc::Tray, String> {
    let t = state.table()?;
    state.with_db(|c| xc::tray(c, &t.peer_id, &today).map_err(err))
}

#[tauri::command]
pub async fn table_their_side(state: State<'_, AppState>, today: String) -> Result<xc::TheirSide, String> {
    let t = state.table()?;
    state.with_db(|c| xc::their_side(c, &t.peer_id, &today).map_err(err))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutResult {
    pub ok: bool,
    pub refusal: Option<xc::PutRefusal>,
}

/// Lay something on the table. A lock refuses; a floor warning asks for a reason first.
#[tauri::command]
pub async fn table_put(state: State<'_, AppState>, input: xc::PutInput, today: String) -> Result<PutResult, String> {
    let t = state.table()?;
    // A line changed after it was laid down keeps the inventory item it came from (only this
    // computer knows which one).
    let mut input = input;
    if input.product_id.is_none() && !input.item.id.is_empty() && !input.item.requested {
        input.product_id = t.private.lock().unwrap_or_else(|e| e.into_inner()).get(&input.item.id).and_then(|p| p.product_id.clone());
    }
    let placed = state.with_db(|c| Ok(xc::place(c, &input, &today)))?;
    match placed {
        Ok((item, private)) => {
            t.set_private(&item.id, private);
            t.send(Msg::Put { item })?;
            Ok(PutResult { ok: true, refusal: None })
        }
        Err(r) => Ok(PutResult { ok: false, refusal: Some(r) }),
    }
}

#[tauri::command]
pub async fn table_take(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.table()?.send(Msg::Take { id })
}

/// Cut and choose: divide a lot both households share into two shares, for them to choose.
#[tauri::command]
pub async fn table_divide(state: State<'_, AppState>, what: String, shares: Vec<String>, divider_holds: bool, agreed: Vec<String>, today: String) -> Result<(), String> {
    let t = state.table()?;
    let by = state.with_db(|c| tb::ticked(c, &agreed, &today))?;
    let division = tb::check_division(&what, &shares, divider_holds, by)?;
    t.send(Msg::Divide { division })
}

/// Cut and choose: pick one of the two shares they divided (0 or 1).
#[tauri::command]
pub async fn table_choose(state: State<'_, AppState>, id: String, pick: usize, agreed: Vec<String>, today: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    let d = v.divisions.iter().find(|d| d.id == id).ok_or("That division is no longer on the table.")?;
    if d.divided_by == "ours" {
        return Err("You divided this one, so they choose.".into());
    }
    if d.chosen.is_some() {
        return Err("A share has already been chosen.".into());
    }
    let by = state.with_db(|c| tb::ticked(c, &agreed, &today))?;
    t.send(Msg::Choose { id, pick: pick.min(1), by })
}

/// Clear table: everything we laid down on one side ("ours" or "theirs").
#[tauri::command]
pub async fn table_clear(state: State<'_, AppState>, side: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    let list = if side == "ours" { &v.ours } else { &v.theirs };
    for p in list.iter().filter(|p| p.placed_by == "ours") {
        t.send(Msg::Take { id: p.item.id.clone() })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn table_answer(state: State<'_, AppState>, id: String, answer: String, agreed: Vec<String>, today: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    let p = v.ours.iter().chain(v.theirs.iter()).find(|p| p.item.id == id).ok_or("That is no longer on the table.")?;
    let reply = state.with_db(|c| tb::reply(c, &p.item, &answer, &agreed, &today))?;
    t.send(Msg::Answer { id, reply })
}

#[tauri::command]
pub async fn table_say(state: State<'_, AppState>, text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Write something to say.".into());
    }
    state.table()?.send(Msg::Say { text })
}

#[tauri::command]
pub async fn table_propose(state: State<'_, AppState>, agreed: Vec<String>, today: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    if v.ours.is_empty() && v.theirs.is_empty() {
        return Err("Put something on the table first.".into());
    }
    if let Some(d) = v.divisions.iter().find(|d| d.chosen.is_none()) {
        return Err(format!("{} is divided but no share is chosen yet. Choose, or withdraw the division, before proposing.", d.what));
    }
    if let Some(p) = v.ours.iter().chain(v.theirs.iter()).find(|p| p.reply.as_ref().is_some_and(|r| r.answer == "no")) {
        return Err(format!("{} was answered no: take it off the table, or change it, before proposing.", p.item.what));
    }
    let by = state.with_db(|c| tb::approve(c, &v, &agreed, &today))?;
    t.send(Msg::Propose { digest: v.digest(), by })
}

#[tauri::command]
pub async fn table_accept(state: State<'_, AppState>, agreed: Vec<String>, today: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    let p = v.proposal.clone().filter(|p| p.by_side == "theirs").ok_or("There is no proposal from them to accept.")?;
    let by = state.with_db(|c| tb::approve(c, &v, &agreed, &today))?;
    t.send(Msg::Accept { digest: p.digest, by, on: today })
}

#[tauri::command]
pub async fn table_counter(state: State<'_, AppState>) -> Result<(), String> {
    state.table()?.send(Msg::Counter)
}

#[tauri::command]
pub async fn table_decline(state: State<'_, AppState>, reason: String) -> Result<(), String> {
    state.table()?.send(Msg::Decline { reason })
}

/// One of our lines is handed over: stock and ledger first, then the other screen hears of it.
#[tauri::command]
pub async fn table_handed(state: State<'_, AppState>, id: String, today: String) -> Result<(), String> {
    let t = state.table()?;
    state.with_db(|c| xc::hand_over(c, &id, &today, &today).map_err(err))?;
    t.send(Msg::Handed { id, on: today })
}

/// Seal and part: what is handed over today and what is owed later (author, 2026-11-30).
#[tauri::command]
pub async fn table_seal_plan(state: State<'_, AppState>, today: String) -> Result<xc::SealPlan, String> {
    let t = state.table()?;
    let v = t.view();
    let a = v.agreed.as_ref().ok_or("Nothing has been agreed yet.")?;
    let id = a.digest[..32].to_string();
    state.with_db(|c| xc::seal_plan(c, &id, &today).map_err(err))
}

/// Seal and part: today's lines handed over in one step; the other computer is told which of ours.
#[tauri::command]
pub async fn table_seal(state: State<'_, AppState>, add_received: bool, today: String) -> Result<(), String> {
    let t = state.table()?;
    let v = t.view();
    let a = v.agreed.as_ref().ok_or("Nothing has been agreed yet.")?;
    let id = a.digest[..32].to_string();
    let ours = state.with_db(|c| xc::seal(c, &id, &today, add_received).map_err(err))?;
    for line in ours {
        // They mark these on their side when they seal too; a closed connection loses nothing.
        let _ = t.send(Msg::Handed { id: line, on: today.clone() });
    }
    Ok(())
}

#[tauri::command]
pub async fn exchange_received(state: State<'_, AppState>) -> Result<Vec<xc::Received>, String> {
    state.with_db(|c| xc::received(c).map_err(err))
}

#[tauri::command]
pub async fn exchange_dismiss_received(state: State<'_, AppState>, line: String, on: String) -> Result<(), String> {
    state.with_db(|c| xc::dismiss_received(c, &line, &on).map_err(err))
}

#[tauri::command]
pub async fn exchange_lesson_received(state: State<'_, AppState>, line: String, on: String) -> Result<(), String> {
    state.with_db(|c| xc::lesson_received(c, &line, &on).map_err(err))
}

#[tauri::command]
pub async fn exchange_put_away(state: State<'_, AppState>, input: xc::PutAway) -> Result<String, String> {
    state.with_db(|c| xc::put_away(c, &input).map_err(err))
}

/// Back to an open table to change something, before anything is handed over (author, 2026-11-30).
#[tauri::command]
pub async fn table_reopen(state: State<'_, AppState>, reason: String) -> Result<(), String> {
    let t = state.table()?;
    if !t.view().can_reopen() {
        return Err("Only an agreed table where nothing has been handed over yet can be reopened.".into());
    }
    t.send(Msg::Reopen { reason: reason.trim().to_string() })
}

#[tauri::command]
pub async fn table_cancel(state: State<'_, AppState>, reason: String) -> Result<(), String> {
    let reason = reason.trim().to_string();
    if reason.is_empty() {
        return Err("Say why it is cancelled.".into());
    }
    state.table()?.send(Msg::Cancel { reason })
}

#[tauri::command]
pub async fn table_save_draft(state: State<'_, AppState>, today: String) -> Result<visit::Visit, String> {
    let t = state.table()?;
    let v = t.view();
    let private = t.private.lock().unwrap_or_else(|e| e.into_inner()).clone();
    state.with_db(|c| xc::save_draft(c, &v, &private, &today).map_err(err))
}

#[tauri::command]
pub async fn table_preview(state: State<'_, AppState>, today: String) -> Result<xc::Preview, String> {
    let t = state.table()?;
    let v = t.view();
    let private = t.private.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let takes = xc::takes(&v, &private);
    state.with_db(|c| xc::preview(c, &takes, &today).map_err(err))
}

#[tauri::command]
pub async fn table_firearms(state: State<'_, AppState>) -> Result<bool, String> {
    state.with_db(|c| xc::firearms_allowed(c).map_err(err))
}

#[tauri::command]
pub async fn table_set_firearms(state: State<'_, AppState>, on: bool, agreed: Vec<String>, today: String) -> Result<(), String> {
    state.with_db(|c| xc::set_firearms(c, on, &agreed, &today).map_err(err))
}

#[tauri::command]
pub async fn exchanges(state: State<'_, AppState>, peer: Option<String>, today: String) -> Result<Vec<xc::ExchangeView>, String> {
    state.with_db(|c| xc::list(c, peer.as_deref(), &today).map_err(err))
}

#[tauri::command]
pub async fn exchange_hand_over(state: State<'_, AppState>, line: String, on: String, today: String) -> Result<(), String> {
    state.with_db(|c| xc::hand_over(c, &line, &on, &today).map_err(err))
}

#[tauri::command]
pub async fn exchange_arrived(state: State<'_, AppState>, line: String, on: String) -> Result<(), String> {
    state.with_db(|c| xc::arrived(c, &line, &on).map_err(err))
}

#[tauri::command]
pub async fn exchange_add_inventory(state: State<'_, AppState>, input: xc::AddInput) -> Result<String, String> {
    state.with_db(|c| xc::add_to_inventory(c, &input).map_err(err))
}

#[tauri::command]
pub async fn exchange_cancel(state: State<'_, AppState>, id: String, reason: String) -> Result<(), String> {
    state.with_db(|c| xc::cancel(c, &id, &reason).map_err(err))
}

#[tauri::command]
pub async fn exchange_notes(state: State<'_, AppState>, id: String, notes: Option<String>, review: Option<String>) -> Result<(), String> {
    state.with_db(|c| xc::set_notes(c, &id, notes.as_deref(), review.as_deref()).map_err(err))
}

// ------------------------------------------------------------ the Library's books (2026-12-03)

use crate::knowledge::books;

/// How many of the Library's books are on this computer, by download.
#[tauri::command]
pub async fn books_status(state: State<'_, AppState>) -> Result<books::BooksStatus, String> {
    state.with_db(|_| Ok(()))?;
    let dirs = state.manual_dirs();
    tauri::async_runtime::spawn_blocking(move || books::status(&dirs)).await.map_err(|e| e.to_string())
}

/// The folder the installer found the Library's downloads in (author, 2026-12-04: one folder with the
/// installer and the six downloads), while books are still missing and the downloads are still there.
#[tauri::command]
pub async fn books_waiting(state: State<'_, AppState>) -> Result<Option<String>, String> {
    state.with_db(|_| Ok(()))?;
    let Some(dir) = books::waiting(state.vault.dir()) else { return Ok(None) };
    let dirs = state.manual_dirs();
    let st = tauri::async_runtime::spawn_blocking(move || books::status(&dirs)).await.map_err(|e| e.to_string())?;
    if st.have >= st.total {
        books::clear_waiting(state.vault.dir());
        return Ok(None);
    }
    Ok(Some(dir.display().to_string()))
}

/// "Don't ask again": forget the installer's note. The books can still be added from the Library.
#[tauri::command]
pub async fn books_waiting_clear(state: State<'_, AppState>) -> Result<(), String> {
    state.with_db(|_| Ok(()))?;
    books::clear_waiting(state.vault.dir());
    Ok(())
}

/// While adding or copying: (done, to do, title). None when nothing is running.
#[tauri::command]
pub fn books_progress(state: State<'_, AppState>) -> Option<(usize, usize, String)> {
    state.books_progress.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Run one books job at a time, off the screen's thread. Each book sends a "books-progress"
/// event to the screen (no polling).
async fn books_job<T: Send + 'static>(
    app: tauri::AppHandle,
    state: &AppState,
    folder: String,
    job: impl FnOnce(PathBuf, Vec<PathBuf>, PathBuf, books::Progress) -> std::io::Result<T> + Send + 'static,
) -> Result<T, String> {
    state.with_db(|_| Ok(()))?;
    let folder = PathBuf::from(folder);
    if !folder.is_dir() {
        return Err("That folder cannot be opened. Choose it again.".into());
    }
    {
        let mut p = state.books_progress.lock().unwrap_or_else(|e| e.into_inner());
        if p.is_some() {
            return Err("The app is already copying books. Wait for it to finish.".into());
        }
        *p = Some((0, 0, String::new()));
    }
    let progress = state.books_progress.clone();
    let dirs = state.manual_dirs();
    let added = state.vault.dir().join("manuals");
    let out = tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let mut tick = |done: usize, total: usize, title: &str| {
            let now = (done, total, title.to_string());
            let _ = app.emit("books-progress", &now);
            *progress.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
        };
        job(folder, dirs, added, &mut tick)
    })
    .await;
    *state.books_progress.lock().unwrap_or_else(|e| e.into_inner()) = None;
    out.map_err(|e| e.to_string())?.map_err(|e| books::explain(&e))
}

/// Add the Library's books from a folder, a stick or the downloads (zips or unzipped).
#[tauri::command]
pub async fn add_books(app: tauri::AppHandle, state: State<'_, AppState>, folder: String) -> Result<books::AddReport, String> {
    let from = PathBuf::from(&folder);
    let r = books_job(app, &state, folder, |src, have, dest, p| books::add_from(&src, &dest, &have, p)).await?;
    // Added from the folder the installer named: its note has done its work.
    if books::waiting(state.vault.dir()).is_some_and(|w| w == from) {
        books::clear_waiting(state.vault.dir());
    }
    state.with_db(|c| {
        if r.added > 0 {
            db::log_change(c, "library", None, "updated", &format!("{} of the Library's books added", r.added)).map_err(err)?;
        }
        Ok(())
    })?;
    Ok(r)
}

/// Copy the books this computer has onto a stick, for another household.
#[tauri::command]
pub async fn copy_books(app: tauri::AppHandle, state: State<'_, AppState>, folder: String) -> Result<books::CopyReport, String> {
    books_job(app, &state, folder, |target, have, _, p| books::copy_to(&target, &have, p)).await
}

// ------------------------------------------------------------------ risk (author, 2026-12-07)

/// The register: tolerance, every scenario scored and ranked, and each adult's check.
#[tauri::command]
pub async fn risk_view(state: State<'_, AppState>, today: String) -> Result<crate::risk::Register, String> {
    state.with_db(|c| crate::risk::register(c, &today).map_err(err))
}

/// The household's risk tolerance alone, without scoring every scenario (the register takes a second).
#[tauri::command]
pub async fn risk_tolerance(state: State<'_, AppState>) -> Result<crate::risk::Tolerance, String> {
    state.with_db(|c| crate::risk::tolerance(c).map_err(err))
}

#[tauri::command]
pub async fn risk_save_tolerance(state: State<'_, AppState>, t: crate::risk::Tolerance) -> Result<crate::risk::Tolerance, String> {
    state.with_db(|c| crate::risk::save_tolerance(c, &t).map_err(err))
}

#[tauri::command]
pub async fn risk_save_entry(state: State<'_, AppState>, e: crate::risk::EntryInput) -> Result<(), String> {
    state.with_db(|c| crate::risk::save_entry(c, &e).map_err(err))
}

/// The ten lottery choices of the risk-aversion check, and each adult's result.
#[tauri::command]
pub async fn risk_attitudes(state: State<'_, AppState>, today: String) -> Result<(Vec<crate::risk::Choice>, Vec<crate::risk::Attitude>), String> {
    state.with_db(|c| Ok((crate::risk::choices(), crate::risk::attitudes(c, &today).map_err(err)?)))
}

#[tauri::command]
pub async fn risk_save_attitude(state: State<'_, AppState>, person_id: String, choices: String, today: String) -> Result<(), String> {
    state.with_db(|c| crate::risk::save_attitude(c, &person_id, &choices, &today).map_err(err))
}

#[tauri::command]
pub async fn risk_clear_attitude(state: State<'_, AppState>, person_id: String) -> Result<(), String> {
    state.with_db(|c| crate::risk::clear_attitude(c, &person_id).map_err(err))
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    fn unlocked() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Vault::new(dir.path().to_path_buf()).unwrap());
        state.lock_session().conn = Some(Connection::open_in_memory().unwrap());
        (dir, state)
    }

    /// The practice household (author, 2026-12-07): every screen works on it, the real household is
    /// untouched, outward actions are refused, and locking drops it.
    #[test]
    fn practice_is_used_instead_of_the_real_household_and_dropped_on_lock() {
        let (_d, state) = unlocked();
        state.lock_session().conn.as_ref().unwrap().execute_batch("CREATE TABLE real_only (x INTEGER);").unwrap();
        state.lock_session().practice = Some(crate::practice::open("2026-12-07").unwrap());
        let people: i64 = state.with_db(|c| c.query_row("SELECT count(*) FROM person", [], |r| r.get(0)).map_err(err)).unwrap();
        assert_eq!(people, 3);
        assert!(state.with_db(|c| c.query_row("SELECT count(*) FROM real_only", [], |r| r.get::<_, i64>(0)).map_err(err)).is_err(), "the real household is not reached");
        assert!(state.not_in_practice().unwrap_err().contains("practice"));
        assert!(state.lock_session().practice.is_some());
        state.lock_all();
        assert!(state.lock_session().practice.is_none(), "lock drops the practice household");
        assert!(state.with_db(|_| Ok(())).is_err(), "locked");
    }

    /// Review finding 1: the Table works from memory, so it must ask about the lock itself.
    #[test]
    fn a_locked_app_or_kids_mode_refuses_the_table() {
        let (_d, state) = unlocked();
        let open = state.seats().unwrap_err();
        assert!(open.contains("No table is open"), "unlocked: only 'no table' ({open})");

        *state.kids.lock().unwrap() = Some("all".into());
        assert!(state.seats().unwrap_err().contains("Kids' mode"));
        assert!(state.table().is_err());

        state.lock_all();
        assert!(state.kid().is_none(), "lock ends kids' mode");
        assert!(state.lock_session().conn.is_none(), "lock closes the database");
        assert!(state.seats().unwrap_err().contains("locked"));
        assert!(state.table().unwrap_err().contains("locked"));
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    /// A set-up, unlocked household with the PIN "old-pin-123".
    fn household() -> (tempfile::TempDir, AppState, String) {
        let dir = tempfile::tempdir().unwrap();
        let mut state = AppState::new(Vault::new(dir.path().to_path_buf()).unwrap());
        state.pin_kdf = KdfParams::TEST;
        state.recovery_kdf = KdfParams::TEST;
        let key = DbKey::generate().unwrap();
        let rec = crypto::new_recovery_key().unwrap().to_string();
        let kf = KeyFile::create(&key, "old-pin-123", &rec, KdfParams::TEST, KdfParams::TEST).unwrap();
        let conn = db::open(&state.vault.db_path(), &key).unwrap();
        db::initialize(&conn).unwrap();
        state.vault.write_keys(&kf).unwrap();
        state.lock_session().conn = Some(conn);
        (dir, state, rec)
    }

    /// Review finding 4: begin a new recovery key, change the PIN, then confirm.
    #[test]
    fn confirming_a_new_recovery_key_keeps_a_pin_changed_meanwhile() {
        let (_d, state, old_rec) = household();
        let new_rec = state.begin_new_recovery_key("old-pin-123").unwrap();
        state.change_pin("old-pin-123", "new-pin-456").unwrap();
        state.confirm_new_recovery_key().unwrap();
        let kf = state.vault.read_keys().unwrap();
        assert!(kf.unlock_with_pin("new-pin-456").is_ok(), "the new PIN still works");
        assert!(kf.unlock_with_pin("old-pin-123").is_err(), "the old PIN does not come back");
        assert!(kf.unlock_with_recovery(&new_rec).is_ok(), "the new recovery key works");
        assert!(kf.unlock_with_recovery(&old_rec).is_err(), "the old printout stops working");
    }

    #[test]
    fn locking_drops_a_recovery_key_not_yet_confirmed() {
        let (_d, state, old_rec) = household();
        state.begin_new_recovery_key("old-pin-123").unwrap();
        state.lock_all();
        assert!(state.lock_session().pending_recovery.is_none());
        assert!(state.vault.read_keys().unwrap().unlock_with_recovery(&old_rec).is_ok(), "the old printout keeps working");
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    /// Review finding 7: without Documents, the folder goes inside the data folder in use.
    #[test]
    fn the_fallback_sharing_folder_is_inside_the_data_folder_in_use() {
        let data = PathBuf::from(r"C:\dev-data\Adjuvandum-dev");
        assert_eq!(sharing_candidates(None, &data), vec![data.join("Community")]);
        let docs = PathBuf::from(r"C:\Users\h\Documents");
        assert_eq!(sharing_candidates(Some(docs.clone()), &data), vec![docs.join("Adjuvandum Community"), data.join("Community")]);
    }
}


// ------------------------------------------------------------------ the second window (audit A1, 2026-12-11)
// The main window keeps the screen's own lists, figures and edits; a second window holds actions that make
// something elsewhere (Make it a goal, Add to shopping trip, ...) and detail. One at a time, movable, like the
// Table's window: a new request replaces what it shows.

/// Open the second window with this request (kind and its details), or bring it forward showing it.
#[tauri::command]
pub async fn aside_open(app: tauri::AppHandle, state: State<'_, AppState>, request: serde_json::Value) -> Result<(), String> {
    use tauri::{Emitter, Manager};
    state.with_db(|_| Ok(()))?;
    let title = request.get("title").and_then(|t| t.as_str()).unwrap_or("Adjuvandum").to_string();
    *state.aside.lock().unwrap_or_else(|e| e.into_inner()) = Some(request);
    match app.get_webview_window("aside") {
        Some(w) => {
            let _ = w.set_title(&title);
            let _ = w.emit_to("aside", "aside-request", ());
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        None => {
            tauri::WebviewWindowBuilder::new(&app, "aside", tauri::WebviewUrl::App("index.html?window=aside".into()))
                .additional_browser_args(crate::BROWSER_ARGS)
                .title(title)
                .inner_size(620.0, 640.0)
                .min_inner_size(420.0, 360.0)
                .build()
                .map_err(|e| format!("Could not open the second window: {e}"))?;
        }
    }
    Ok(())
}

/// What the second window should show now.
#[tauri::command]
pub async fn aside_request(state: State<'_, AppState>) -> Result<Option<serde_json::Value>, String> {
    Ok(state.aside.lock().unwrap_or_else(|e| e.into_inner()).clone())
}

/// The second window asks the main window to open a screen (e.g. Goals after making a goal).
#[tauri::command]
pub async fn aside_go(app: tauri::AppHandle, screen: String) -> Result<(), String> {
    use tauri::{Emitter, Manager};
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.emit_to("main", "aside-go", screen);
        let _ = w.set_focus();
    }
    Ok(())
}

/// Readiness › Add to shopping trip (from the second window).
#[tauri::command]
pub async fn shop_add(state: State<'_, AppState>, product_id: Option<String>, title: String, amount: Option<f64>, unit: String, why: Option<String>) -> Result<String, String> {
    state.with_db(|c| crate::shopping::add_to_trip(c, product_id.as_deref(), &title, amount, &unit, why.as_deref()).map_err(err))
}

/// Take a hand-added line off the shopping trip.
#[tauri::command]
pub async fn shop_remove_added(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_db(|c| crate::shopping::remove_added(c, &id).map_err(err))
}
