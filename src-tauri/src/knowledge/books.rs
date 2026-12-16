//! The Library's books on this computer (end-of-build tidy-up, 2026-12-03).
//!
//! The 414 manuals (about 7 GB) are too big for an installer, so they travel apart from it:
//! six downloads (data/manuals/packs.json), or a USB stick another household made.
//!
//! ```text
//! a folder: zips, unzipped folders, ─► add_from ─► every file checked against its SHA-256
//! or a stick from another household        │       (manifest.lock.json), then copied into
//!                                          ▼       <data folder>\manuals
//!                            copy_to ◄─ books here ─► a stick: "Adjuvandum Library\<pack>\…"
//! ```
//!
//! Nothing here touches the internet. Only file names from the manifest are ever written,
//! so a zip or folder cannot place a file anywhere else.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const MANIFEST: &str = include_str!("../../../data/manuals/manifest.json");
const LOCK: &str = include_str!("../../../data/manuals/manifest.lock.json");
const PACKS: &str = include_str!("../../../data/manuals/packs.json");

/// The folder a stick copy is put in, and the note inside it.
pub const STICK_FOLDER: &str = "Adjuvandum Library";
pub const README_NAME: &str = "READ ME FIRST.txt";

/// The steps put on a stick and in each download (written for a seventh-grade reader):
pub const README: &str = include_str!("../../../data/manuals/read-me-first.txt");

#[derive(Deserialize)]
struct Manifest {
    guides: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    title: String,
    file: Option<String>,
    topic: Option<String>,
}

#[derive(Deserialize)]
struct PackFile {
    packs: Vec<Pack>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Pack {
    pub number: u32,
    pub name: String,
    pub zip: String,
    shelves: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Book {
    pub file: String,
    pub title: String,
    pub sha256: String,
    pub pack: u32,
}

pub fn packs() -> &'static [Pack] {
    static P: OnceLock<Vec<Pack>> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str::<PackFile>(PACKS).expect("data/manuals/packs.json").packs)
}

/// Each book's pack: the first whose shelf its topic is, or starts with.
fn pack_of(topic: &str) -> Option<u32> {
    packs()
        .iter()
        .find(|p| p.shelves.iter().any(|s| topic == s || topic.starts_with(&format!("{s} › "))))
        .map(|p| p.number)
}

pub fn books() -> &'static [Book] {
    static B: OnceLock<Vec<Book>> = OnceLock::new();
    B.get_or_init(|| {
        let m: Manifest = serde_json::from_str(MANIFEST).expect("data/manuals/manifest.json");
        let lock: HashMap<String, String> = serde_json::from_str(LOCK).expect("data/manuals/manifest.lock.json");
        m.guides
            .into_iter()
            .filter_map(|g| {
                let file = g.file?;
                let sha256 = lock.get(&file)?.to_lowercase();
                let pack = pack_of(g.topic.as_deref().unwrap_or(""))?;
                Some(Book { file, title: g.title, sha256, pack })
            })
            .collect()
    })
}

fn by_name() -> &'static HashMap<String, usize> {
    static N: OnceLock<HashMap<String, usize>> = OnceLock::new();
    N.get_or_init(|| books().iter().enumerate().map(|(i, b)| (b.file.to_lowercase(), i)).collect())
}

/// The book a file name stands for, if it is one of the Library's (case ignored).
fn book_named(name: &str) -> Option<&'static Book> {
    by_name().get(&name.to_lowercase()).map(|&i| &books()[i])
}

/// Where a book is on this computer: the first of `dirs` that holds it.
pub fn find(dirs: &[PathBuf], file: &str) -> Option<PathBuf> {
    dirs.iter().map(|d| d.join(file)).find(|p| p.is_file())
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackStatus {
    pub number: u32,
    pub name: String,
    pub zip: String,
    pub have: usize,
    pub total: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BooksStatus {
    pub have: usize,
    pub total: usize,
    /// Size of the books here, for "you need a stick of at least …".
    pub bytes_here: u64,
    pub packs: Vec<PackStatus>,
}

pub fn status(dirs: &[PathBuf]) -> BooksStatus {
    let mut packs: Vec<PackStatus> =
        packs().iter().map(|p| PackStatus { number: p.number, name: p.name.clone(), zip: p.zip.clone(), have: 0, total: 0 }).collect();
    let mut have = 0;
    let mut bytes_here = 0;
    for b in books() {
        let here = find(dirs, &b.file);
        if let Some(p) = packs.iter_mut().find(|p| p.number == b.pack) {
            p.total += 1;
            if here.is_some() {
                p.have += 1;
            }
        }
        if let Some(path) = here {
            have += 1;
            bytes_here += std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        }
    }
    BooksStatus { have, total: books().len(), bytes_here, packs }
}

/// One book found in the chosen folder: a loose file, or an entry in a zip.
enum Source {
    File(PathBuf),
    Zipped(PathBuf, usize),
}

/// Never walk forever (someone may pick C:\).
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 200_000;

fn gather(dir: &Path, skip: &[PathBuf], depth: usize, seen: &mut usize, out: &mut HashMap<String, Vec<Source>>) {
    if depth > MAX_DEPTH || skip.iter().any(|s| same(s, dir)) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        *seen += 1;
        if *seen > MAX_ENTRIES {
            return;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let path = e.path();
        if ft.is_dir() {
            gather(&path, skip, depth + 1, seen, out);
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if let Some(b) = book_named(&name) {
            out.entry(b.file.clone()).or_default().push(Source::File(path));
        } else if name.to_lowercase().ends_with(".zip") {
            let Ok(f) = std::fs::File::open(&path) else { continue };
            let Ok(mut z) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { continue };
            for i in 0..z.len() {
                let Ok(entry) = z.by_index_raw(i) else { continue };
                if entry.is_dir() {
                    continue;
                }
                // Only the entry's last name counts: a zip cannot choose where a book goes.
                let base = entry.name().rsplit(['/', '\\']).next().unwrap_or("").to_string();
                if let Some(b) = book_named(&base) {
                    out.entry(b.file.clone()).or_default().push(Source::Zipped(path.clone(), i));
                }
            }
        }
    }
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Copy while hashing into `<dest>\<name>.part`, then keep it only if the hash is right.
fn copy_checked(mut from: impl Read, dest_dir: &Path, b: &Book) -> std::io::Result<bool> {
    let part = dest_dir.join(format!("{}.part", b.file));
    let mut out = std::fs::File::create(&part)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Ok(false);
            }
            Err(e) => {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
        };
        h.update(&buf[..n]);
        if let Err(e) = out.write_all(&buf[..n]) {
            drop(out);
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    }
    out.flush()?;
    drop(out);
    if data_encoding::HEXLOWER.encode(&h.finalize()) != b.sha256 {
        let _ = std::fs::remove_file(&part);
        return Ok(false);
    }
    std::fs::rename(&part, dest_dir.join(&b.file))?;
    Ok(true)
}

fn copy_source(src: &Source, dest_dir: &Path, b: &Book) -> std::io::Result<bool> {
    match src {
        Source::File(p) => copy_checked(std::fs::File::open(p)?, dest_dir, b),
        Source::Zipped(p, i) => {
            let f = std::io::BufReader::new(std::fs::File::open(p)?);
            let Ok(mut z) = zip::ZipArchive::new(f) else { return Ok(false) };
            let Ok(entry) = z.by_index(*i) else { return Ok(false) };
            copy_checked(entry, dest_dir, b)
        }
    }
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AddReport {
    /// Books copied in now.
    pub added: usize,
    /// Books in the folder that this computer already had.
    pub already: usize,
    /// Books found only damaged (titles): they were not copied.
    pub damaged: Vec<String>,
}

/// Progress for the screen: (books done, books to do, the one being copied).
pub type Progress<'a> = &'a mut dyn FnMut(usize, usize, &str);

/// Find the Library's books anywhere under `src` (loose, in folders, or in zips), check each
/// against its SHA-256, and copy the good ones into `dest`. `have` lists where books already are.
pub fn add_from(src: &Path, dest: &Path, have: &[PathBuf], progress: Progress) -> std::io::Result<AddReport> {
    std::fs::create_dir_all(dest)?;
    let mut found = HashMap::new();
    let mut seen = 0;
    gather(src, &[dest.to_path_buf()], 0, &mut seen, &mut found);
    let mut report = AddReport::default();
    let mut todo: Vec<(&Book, Vec<Source>)> = Vec::new();
    for b in books() {
        if let Some(srcs) = found.remove(&b.file) {
            if find(have, &b.file).is_some() || dest.join(&b.file).is_file() {
                report.already += 1;
            } else {
                todo.push((b, srcs));
            }
        }
    }
    let total = todo.len();
    for (n, (b, srcs)) in todo.iter().enumerate() {
        progress(n, total, &b.title);
        let mut ok = false;
        for s in srcs {
            if copy_source(s, dest, b)? {
                ok = true;
                break;
            }
        }
        if ok {
            report.added += 1;
        } else {
            report.damaged.push(b.title.clone());
        }
    }
    progress(total, total, "");
    Ok(report)
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyReport {
    pub copied: usize,
    /// Already on the stick, whole: left as they were.
    pub already: usize,
    /// Damaged on this computer (titles): not copied. Add them again from a good copy.
    pub damaged: Vec<String>,
    /// Where the books are now.
    pub folder: String,
}

/// Copy every book this computer has onto a stick: `<target>\Adjuvandum Library\<pack>\…`,
/// with the steps beside them. A book already there with the right size is left alone,
/// so a copy that stopped part way can simply be run again.
pub fn copy_to(target: &Path, have: &[PathBuf], progress: Progress) -> std::io::Result<CopyReport> {
    let root = target.join(STICK_FOLDER);
    std::fs::create_dir_all(&root)?;
    std::fs::write(root.join(README_NAME), README.replace('\n', "\r\n"))?;
    let mut report = CopyReport { folder: root.to_string_lossy().to_string(), ..Default::default() };
    let here: Vec<(&Book, PathBuf)> = books().iter().filter_map(|b| find(have, &b.file).map(|p| (b, p))).collect();
    let total = here.len();
    for (n, (b, from)) in here.iter().enumerate() {
        progress(n, total, &b.title);
        let pack = packs().iter().find(|p| p.number == b.pack).map(|p| p.zip.trim_end_matches(".zip")).unwrap_or("Other");
        let dir = root.join(pack);
        std::fs::create_dir_all(&dir)?;
        let size = std::fs::metadata(from)?.len();
        if std::fs::metadata(dir.join(&b.file)).map(|m| m.len() == size).unwrap_or(false) {
            report.already += 1;
            continue;
        }
        if copy_checked(std::fs::File::open(from)?, &dir, b)? {
            report.copied += 1;
        } else {
            report.damaged.push(b.title.clone());
        }
    }
    progress(total, total, "");
    Ok(report)
}

/// A plain sentence for a failed copy (a full stick most of all).
pub fn explain(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull || e.raw_os_error() == Some(112) {
        "There is not enough room. Free up space, or use a bigger stick, and try again: the books already copied are kept.".into()
    } else if e.kind() == std::io::ErrorKind::PermissionDenied {
        "Windows would not let the app write there. Try another folder or stick.".into()
    } else {
        format!("The copy stopped: {e}. The books already copied are kept; try again.")
    }
}


// ------------------------------------------------------------ books waiting beside the installer (2026-12-04)
// The author's single folder: Installer-Final.exe with the six downloads beside it. The installer
// (src-tauri/windows/hooks.nsh) leaves a one-line note in the data folder naming that folder; on unlock
// the app offers to add the books from it, through add_from (every book checked). Nothing is copied
// until the household presses the button.

/// The note the installer leaves in the data folder.
pub const WAITING_NOTE: &str = "library-waiting.txt";

/// Does this folder hold any of the six downloads?
pub fn has_downloads(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|rd| {
        rd.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with("adjuvandum-library-") && n.ends_with(".zip")
        })
    }).unwrap_or(false)
}

/// The folder the installer named, if its note is here and the downloads are still in it.
/// The note is UTF-16 (NSIS's FileWriteUTF16LE, with a byte-order mark) or UTF-8.
pub fn waiting(data_dir: &Path) -> Option<PathBuf> {
    let b = std::fs::read(data_dir.join(WAITING_NOTE)).ok()?;
    let text = if b.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b)).into_owned()
    };
    let dir = PathBuf::from(text.trim().trim_end_matches('\0'));
    (!dir.as_os_str().is_empty() && has_downloads(&dir)).then_some(dir)
}

/// Forget the note (the books were added, or the household said not to ask again).
pub fn clear_waiting(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(WAITING_NOTE));
}
#[cfg(test)]
mod tests {
    use super::*;

    /// The installer's note (2026-12-04): found in UTF-16 or UTF-8, ignored once the downloads are gone.
    #[test]
    fn the_installer_note_names_the_folder_while_the_downloads_are_there() {
        let data = tempfile::tempdir().unwrap();
        let stick = tempfile::tempdir().unwrap();
        assert_eq!(waiting(data.path()), None);
        let path = stick.path().to_string_lossy().to_string();
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(path.encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(data.path().join(WAITING_NOTE), &utf16).unwrap();
        assert_eq!(waiting(data.path()), None, "no downloads beside it yet");
        std::fs::write(stick.path().join("Adjuvandum-Library-1-Sacred-Theology.zip"), b"zip").unwrap();
        assert_eq!(waiting(data.path()).as_deref(), Some(stick.path()));
        std::fs::write(data.path().join(WAITING_NOTE), format!("{path}\r\n")).unwrap();
        assert_eq!(waiting(data.path()).as_deref(), Some(stick.path()));
        clear_waiting(data.path());
        assert_eq!(waiting(data.path()), None);
    }

    #[test]
    fn every_manual_has_a_fingerprint_and_a_pack() {
        let m: Manifest = serde_json::from_str(MANIFEST).unwrap();
        let files = m.guides.iter().filter(|g| g.file.is_some()).count();
        assert_eq!(books().len(), files, "a manual without a SHA-256 or a pack");
        for p in packs() {
            assert!(books().iter().any(|b| b.pack == p.number), "pack {} is empty", p.name);
        }
    }

    /// The two smallest books in the project's data folder (not in git: skipped without them).
    fn two_small() -> Option<(&'static Book, &'static Book, PathBuf)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/manuals");
        let mut have: Vec<(u64, &Book)> =
            books().iter().filter_map(|b| std::fs::metadata(dir.join(&b.file)).ok().map(|m| (m.len(), b))).collect();
        have.sort_by_key(|x| x.0);
        (have.len() >= 2).then(|| (have[0].1, have[1].1, dir))
    }

    #[test]
    fn books_come_in_from_zips_and_folders_checked_and_go_out_to_a_stick() {
        let Some((good, bad, data)) = two_small() else { return };
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("downloads");
        std::fs::create_dir_all(src.join("unzipped/inner")).unwrap();
        // A good book inside a zip, in a subfolder of the zip.
        let mut z = zip::ZipWriter::new(std::fs::File::create(src.join("pack.zip")).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file(format!("shelf/{}", good.file), opts).unwrap();
        z.write_all(&std::fs::read(data.join(&good.file)).unwrap()).unwrap();
        // A file trying to escape the folder: ignored, it is not a book's name.
        z.start_file("../../escape.pdf", opts).unwrap();
        z.write_all(b"no").unwrap();
        z.finish().unwrap();
        // A damaged book, loose in a folder.
        let mut bytes = std::fs::read(data.join(&bad.file)).unwrap();
        bytes[0] ^= 0xff;
        std::fs::write(src.join("unzipped/inner").join(&bad.file), bytes).unwrap();

        let dest = t.path().join("app/manuals");
        let mut calls = 0;
        let r = add_from(&src, &dest, &[], &mut |_, _, _| calls += 1).unwrap();
        assert_eq!(r.added, 1);
        assert_eq!(r.damaged, vec![bad.title.clone()]);
        assert!(dest.join(&good.file).is_file());
        assert!(!dest.join(&bad.file).exists(), "a damaged book is never kept");
        assert!(!t.path().join("escape.pdf").exists());
        assert!(calls >= 2);
        assert_eq!(status(&[dest.clone()]).have, 1);

        // Again: nothing new to add.
        let again = add_from(&src, &dest, &[], &mut |_, _, _| {}).unwrap();
        assert_eq!((again.added, again.already), (0, 1));

        // Out to a stick, in its pack's folder, with the steps beside it.
        let stick = t.path().join("E");
        std::fs::create_dir_all(&stick).unwrap();
        let c = copy_to(&stick, &[dest.clone()], &mut |_, _, _| {}).unwrap();
        assert_eq!(c.copied, 1);
        let root = stick.join(STICK_FOLDER);
        assert!(root.join(README_NAME).is_file());
        let pack = packs().iter().find(|p| p.number == good.pack).unwrap();
        assert!(root.join(pack.zip.trim_end_matches(".zip")).join(&good.file).is_file());
        assert_eq!(copy_to(&stick, &[dest.clone()], &mut |_, _, _| {}).unwrap().already, 1);

        // And that stick fills another computer.
        let other = t.path().join("other/manuals");
        assert_eq!(add_from(&stick, &other, &[], &mut |_, _, _| {}).unwrap().added, 1);
    }

    /// A real download (npm run pack:library): cargo test --lib real_download -- --ignored
    #[test]
    #[ignore]
    fn real_download_adds_every_book_in_it() {
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist-library");
        let pack = &packs()[2];
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("dl")).unwrap();
        std::fs::copy(dist.join(&pack.zip), t.path().join("dl").join(&pack.zip)).unwrap();
        let r = add_from(&t.path().join("dl"), &t.path().join("manuals"), &[], &mut |_, _, _| {}).unwrap();
        let want = books().iter().filter(|b| b.pack == pack.number).count();
        assert_eq!((r.added, r.damaged.len()), (want, 0));
    }
}
