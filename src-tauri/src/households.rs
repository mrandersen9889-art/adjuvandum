//! Several households on one computer (author, 2026-12-10: "it should show the last household to use the app ...
//! but also a list of other households that you could try to log into from the computer, in the event you have
//! multiple parties using one laptop").
//!
//!   %LOCALAPPDATA%\Adjuvandum\                 the first household (as before), and what every household shares
//!       households.json                        the list shown at sign-in: a name each household chose, and
//!                                              whether it is shown; the last household signed in to
//!       households\<id>\                       each other household: its own encrypted database, keys,
//!                                              lockout and backups, unlocked by its own PIN
//!
//! households.json is not encrypted: the sign-in screen must read it before anyone unlocks. So it holds only the
//! name each household chose to show (a nickname is fine) and never anything from inside a household. A household
//! can be left off the list; it is then signed in to by typing its name.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FIRST: &str = "home";
const FILE: &str = "households.json";

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub listed: bool,
    /// Relative to the data folder: "" for the first household, "households/<id>" for the others.
    pub folder: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct Index {
    pub last: Option<String>,
    pub households: Vec<Entry>,
}

fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

fn set_up(dir: &Path) -> bool {
    dir.join("keys.json").exists() && dir.join("adjuvandum.db").exists()
}

/// The list, with the first household always first (named "Household 1" until it chooses a name).
pub fn read(root: &Path) -> Index {
    let mut i: Index = std::fs::read(path(root)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if !i.households.iter().any(|e| e.id == FIRST) {
        i.households.insert(0, Entry { id: FIRST.into(), label: "Household 1".into(), listed: true, folder: String::new() });
    }
    i
}

fn write(root: &Path, i: &Index) -> Result<(), String> {
    let tmp = path(root).with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(i).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path(root)).map_err(|e| e.to_string())
}

pub fn folder_of(root: &Path, e: &Entry) -> PathBuf {
    if e.folder.is_empty() { root.to_path_buf() } else { root.join(&e.folder) }
}

/// The folder of the household signed in to last (the first household when none is recorded).
pub fn current_dir(root: &Path) -> PathBuf {
    let i = read(root);
    i.last.as_deref().and_then(|id| i.households.iter().find(|e| e.id == id)).map(|e| folder_of(root, e)).unwrap_or_else(|| root.to_path_buf())
}

/// What the sign-in screen shows.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SignIn {
    /// The households shown on the list (set up and listed), the last one first.
    pub listed: Vec<Shown>,
    /// The household the screen is on now.
    pub current: Shown,
    /// More than one household is set up on this computer (some may be unlisted: how many is never said).
    pub several: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: String,
    pub label: String,
    pub listed: bool,
}

pub fn sign_in(root: &Path, current: &Path) -> SignIn {
    let i = read(root);
    let shown = |e: &Entry| Shown { id: e.id.clone(), label: e.label.clone(), listed: e.listed };
    let cur = i.households.iter().find(|e| folder_of(root, e) == current).map(shown).unwrap_or(Shown { id: FIRST.into(), label: "Household 1".into(), listed: true });
    let mut listed: Vec<Shown> = i.households.iter().filter(|e| e.listed && set_up(&folder_of(root, e))).map(shown).collect();
    if let Some(last) = i.last.as_deref() {
        listed.sort_by_key(|s| s.id != last);
    }
    let several = i.households.iter().filter(|e| set_up(&folder_of(root, e))).count() > 1;
    SignIn { listed, current: cur, several }
}

/// The folder of a household chosen from the list.
pub fn choose(root: &Path, id: &str) -> Result<PathBuf, String> {
    let i = read(root);
    i.households.iter().find(|e| e.id == id).map(|e| folder_of(root, e)).ok_or_else(|| "That household is not on this computer.".into())
}

/// The folder of a household typed by name: how an unlisted household signs in. The same answer for any name not
/// found, so the screen never says which names exist.
pub fn choose_by_name(root: &Path, name: &str) -> Result<(String, PathBuf), String> {
    let want = name.trim().to_lowercase();
    let i = read(root);
    i.households
        .iter()
        .find(|e| e.label.trim().to_lowercase() == want && set_up(&folder_of(root, e)))
        .map(|e| (e.id.clone(), folder_of(root, e)))
        .ok_or_else(|| "No household by that name is set up on this computer. Check the spelling.".into())
}

fn clean_label(label: &str) -> Result<String, String> {
    let l = label.trim();
    if l.is_empty() {
        return Err("Give the household a name to show at sign-in (a nickname is fine).".into());
    }
    if l.chars().count() > 40 {
        return Err("Keep the name under 40 letters.".into());
    }
    Ok(l.to_string())
}

/// Add another household on this computer: an empty folder, set up next with its own PIN and recovery key.
pub fn add(root: &Path, label: &str, listed: bool) -> Result<(String, PathBuf), String> {
    let label = clean_label(label)?;
    let mut i = read(root);
    // A household added and never set up is taken back first, so its name is free again.
    i.households.retain(|e| e.id == FIRST || set_up(&folder_of(root, e)));
    if i.households.iter().any(|e| e.label.to_lowercase() == label.to_lowercase()) {
        return Err("Another household on this computer has that name. Choose another.".into());
    }
    let id = crate::db::new_id();
    let folder = format!("households/{id}");
    std::fs::create_dir_all(root.join(&folder)).map_err(|e| e.to_string())?;
    i.households.push(Entry { id: id.clone(), label, listed, folder: folder.clone() });
    write(root, &i)?;
    Ok((id, root.join(folder)))
}

/// A household added but never set up (setup cancelled): taken off the list, its empty folder removed.
pub fn discard_unset(root: &Path, id: &str) -> Result<(), String> {
    if id == FIRST {
        return Ok(());
    }
    let mut i = read(root);
    if let Some(e) = i.households.iter().find(|e| e.id == id).cloned() {
        let dir = folder_of(root, &e);
        if !set_up(&dir) {
            i.households.retain(|x| x.id != id);
            let _ = std::fs::remove_dir_all(&dir);
            if i.last.as_deref() == Some(id) {
                i.last = None;
            }
            write(root, &i)?;
        }
    }
    Ok(())
}

/// Signed in: this household is the one the sign-in screen opens on next time.
pub fn set_last(root: &Path, current: &Path) -> Result<(), String> {
    let mut i = read(root);
    let id = i.households.iter().find(|e| folder_of(root, e) == current).map(|e| e.id.clone());
    if id.is_some() && i.last != id {
        i.last = id;
        write(root, &i)?;
    }
    Ok(())
}

/// Moved to a new device and not kept here (author, 2026-12-10: the old device asks whether to keep its copy).
/// The household's own files go: its database, keys, lockout and backups. Shared things in the data folder (the
/// Library's books, newer public data) and every other household stay. The list then opens on another household.
pub fn forget(root: &Path, home: &Path) -> Result<(), String> {
    let mut i = read(root);
    let id = i.households.iter().find(|e| folder_of(root, e) == home).map(|e| e.id.clone());
    for f in ["adjuvandum.db", "keys.json", "lockout.json"] {
        let p = home.join(f);
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    let b = home.join("backups");
    if b.exists() {
        std::fs::remove_dir_all(&b).map_err(|e| e.to_string())?;
    }
    if let Some(id) = id {
        if id == FIRST {
            // The data folder itself stays (it is shared); the first household is ready to be set up again.
            if let Some(e) = i.households.iter_mut().find(|e| e.id == FIRST) {
                e.label = "Household 1".into();
                e.listed = true;
            }
        } else {
            i.households.retain(|e| e.id != id);
            let _ = std::fs::remove_dir_all(home);
        }
        i.last = i.households.iter().find(|e| e.id != id && set_up(&folder_of(root, e))).map(|e| e.id.clone());
        write(root, &i)?;
    }
    Ok(())
}

/// Settings › This household on this computer: its name at sign-in, and whether it is listed.
pub fn rename(root: &Path, current: &Path, label: &str, listed: bool) -> Result<Shown, String> {
    let label = clean_label(label)?;
    let mut i = read(root);
    let Some(pos) = i.households.iter().position(|e| folder_of(root, e) == current) else { return Err("This household is not on the list.".into()) };
    if i.households.iter().enumerate().any(|(k, e)| k != pos && e.label.to_lowercase() == label.to_lowercase()) {
        return Err("Another household on this computer has that name. Choose another.".into());
    }
    i.households[pos].label = label;
    i.households[pos].listed = listed;
    let e = i.households[pos].clone();
    write(root, &i)?;
    Ok(Shown { id: e.id, label: e.label, listed: e.listed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_setup(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("keys.json"), "{}").unwrap();
        std::fs::write(dir.join("adjuvandum.db"), "").unwrap();
    }

    #[test]
    fn several_households_on_one_computer() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        // A computer from before: the first household in the data folder itself, listed as Household 1.
        fake_setup(root);
        assert_eq!(current_dir(root), root);
        let s = sign_in(root, root);
        assert_eq!((s.listed.len(), s.current.label.as_str(), s.several), (1, "Household 1", false));
        // Its own name.
        rename(root, root, "The Millers", true).unwrap();
        // A second household, unlisted: a folder of its own.
        let (id, dir) = add(root, "Grandma", false).unwrap();
        assert!(dir.starts_with(root.join("households")));
        assert_eq!(add(root, "the millers", true).unwrap_err(), "Another household on this computer has that name. Choose another.");
        // Not set up yet: not on the list, and typing its name does not find it.
        assert!(choose_by_name(root, "Grandma").is_err());
        fake_setup(&dir);
        set_last(root, &dir).unwrap();
        assert_eq!(current_dir(root), dir);
        // Unlisted: not shown, but several is true and typing its name finds it (any case).
        let s = sign_in(root, &dir);
        assert_eq!(s.listed.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), vec!["The Millers"]);
        assert!(s.several && s.current.label == "Grandma");
        assert_eq!(choose_by_name(root, " grandma ").unwrap(), (id.clone(), dir.clone()));
        assert!(choose_by_name(root, "Nobody").unwrap_err().starts_with("No household by that name"));
        // Listed: the last one first.
        rename(root, &dir, "Grandma", true).unwrap();
        let s = sign_in(root, &dir);
        assert_eq!(s.listed[0].label, "Grandma");
        // Setup cancelled: the empty household is taken back.
        let (gone, gdir) = add(root, "Visitors", true).unwrap();
        discard_unset(root, &gone).unwrap();
        assert!(!gdir.exists() && !read(root).households.iter().any(|e| e.id == gone));
        // Moved away and not kept: its files go, the others stay, and sign-in opens on another household.
        std::fs::create_dir_all(dir.join("backups")).unwrap();
        forget(root, &dir).unwrap();
        assert!(!dir.exists() && !read(root).households.iter().any(|e| e.id == id));
        assert_eq!(current_dir(root), root);
        forget(root, root).unwrap();
        assert!(!root.join("keys.json").exists() && root.join(FILE).exists());
        assert_eq!(read(root).households[0].label, "Household 1");
        rename(root, root, "The Millers", true).unwrap();
        // The file holds names only.
        let text = std::fs::read_to_string(root.join(FILE)).unwrap();
        assert!(text.contains("The Millers") && !text.contains("keys"));
    }
}
