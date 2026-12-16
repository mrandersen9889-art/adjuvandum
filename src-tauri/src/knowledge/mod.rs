//! Knowledge (Phase 4): the Reference Library.
//!
//! ```text
//! data/reference/guides.json ─┐                         ┌─► library search (FTS5, ranked, with snippets)
//! data/manuals/manifest.json ─┼─► guide (seed) ─────────┤
//! household guides, documents ┘   guide_file (bytes)    ├─► herb and fungus pages: Tier 1 | Tier 2 | safety
//! catalog_item (herbal tab) ──────────────────────────────┤      look-alikes side by side, photos, links
//! forage_find, practice_log, photo ───────────────────────┴─► binder (printable, numbered sections)
//! ```
//!
//! * `safety`   the safety gates, now enforced in the backend
//! * `finds`    plants and mushrooms found in the wild
//! * `practice` practice logs and sign-offs that move people up skill levels
//! * `photos`   the built-in photo library and the household's own photos
//! * `binder`   the printable binder and quick cards
//!
//! Like readiness, nothing here runs in the background. The search index is
//! rebuilt on unlock only when the catalog or the seed guides changed, and
//! kept current as the household saves guides and finds.

pub mod binder;
pub mod books;
pub mod by_need;
pub mod finds;
pub mod photos;
pub mod practice;
pub mod ranges;
pub mod safety;
#[cfg(test)]
mod tests;

use crate::db::{self, new_id, now_iso, DbError};
use crate::inventory::InvError;
use crate::links::{self, LinkView};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

/// Namespace for seed guide ids (fixed; never change it).
const NS: uuid::Uuid = uuid::uuid!("3b1e7a52-6c0d-4f8e-9a71-2d5c84e0b9f3");

pub const KINDS: &[(&str, &str)] = &[
    ("guide", "Guide"),
    ("quick_card", "Quick card"),
    ("manual", "Manual"),
    ("document", "Document"),
    ("recipe", "Family recipe"),
    ("note", "Note"),
];

/// Largest household document kept in the database (bytes).
pub const MAX_DOCUMENT_BYTES: usize = 50 * 1024 * 1024;

// ---------------------------------------------------------------- seed data

#[derive(Deserialize)]
struct SeedFile {
    guides: Vec<SeedGuide>,
}

#[derive(Deserialize, Clone)]
struct SeedGuide {
    key: String,
    kind: String,
    title: String,
    summary: Option<String>,
    body: Option<String>,
    #[serde(default)]
    steps: Vec<String>,
    #[serde(default)]
    practice: Vec<String>,
    skill: Option<String>,
    source: String,
    source_url: Option<String>,
    license: Option<String>,
    /// Manuals: the file in data/manuals/.
    file: Option<String>,
    #[serde(default)]
    needs: Vec<String>,
    /// Library shelf: "Branch › Subject › Section" (data/manuals/manifest.json "branches").
    topic: Option<String>,
    /// What modern research says of an old method (manuals only).
    #[serde(default)]
    evidence: Option<Evidence>,
    /// How to read a book's worldview (author, 2026-11-24).
    #[serde(default)]
    reader_note: Option<ReaderNote>,
    /// Skill families (data/reference/skills.json) it serves.
    #[serde(default)]
    families: Vec<String>,
    /// May be included in a version of the app that is sold.
    #[serde(default = "yes")]
    commercial_ok: bool,
    /// For this household only until this date (not for a shared or sold copy before it).
    #[serde(default)]
    household_until: Option<String>,
}

/// An evidence note on a manual that teaches an old method: what modern
/// research says, with its sources (verified beyond U.S. research where it
/// exists), or a plain statement that there is none.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    /// "supported", "mixed" or "none".
    pub verdict: String,
    pub text: String,
    #[serde(default)]
    pub sources: Vec<EvidenceSource>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSource {
    pub title: String,
    pub org: String,
    pub country: String,
    pub url: String,
    /// The same work in this Library (manifest key), when it is here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
    /// That book's guide id, filled in on load, so a note can open it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_id: Option<String>,
}

/// Fill in the guide id of each source that names a Library book.
fn link_books(sources: &mut [EvidenceSource]) {
    for s in sources {
        s.book_id = s.book.as_deref().map(seed_id);
    }
}

/// A reader's note: a book kept for what it teaches, whose worldview is read
/// with care (evolutionary worldviews, from preconciliar Catholic teaching).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReaderNote {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub sources: Vec<EvidenceSource>,
}

/// The reader's note for a seed manual, by guide id.
pub fn reader_note_for(id: &str) -> Option<ReaderNote> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<String, ReaderNote>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        seed_guides()
            .into_iter()
            .filter_map(|g| {
                g.reader_note.map(|mut n| {
                    link_books(&mut n.sources);
                    (seed_id(&g.key), n)
                })
            })
            .collect()
    })
    .get(id)
    .cloned()
}

/// The Library's order of knowledge: Branch › Subject › Section, each
/// branch defined (user, 2026-11-24).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub numeral: String,
    pub definition: String,
    pub basis: String,
    pub subjects: Vec<Subject>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub name: String,
    pub about: String,
    #[serde(default)]
    pub sections: Vec<String>,
    /// Books shelved elsewhere but also listed here, in a named section (never a second copy).
    #[serde(default)]
    pub also: Vec<AlsoListed>,
}

/// A cross-listed book: the section it is also listed in, and the book (manifest key and guide id).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlsoListed {
    pub section: String,
    pub key: String,
    #[serde(default)]
    pub id: String,
}

#[derive(Deserialize)]
struct BranchFile {
    branches: Vec<Branch>,
}

/// The branches of knowledge, in order, from the bundled manifest.
pub fn branches() -> Vec<Branch> {
    let mut b = serde_json::from_str::<BranchFile>(MANUALS_JSON).expect("data/manuals/manifest.json branches").branches;
    for a in b.iter_mut().flat_map(|b| b.subjects.iter_mut()).flat_map(|s| s.also.iter_mut()) {
        a.id = seed_id(&a.key);
    }
    b
}

/// The evidence note for a seed manual, by guide id.
pub fn evidence_for(id: &str) -> Option<Evidence> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<String, Evidence>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        seed_guides()
            .into_iter()
            .filter_map(|g| {
                g.evidence.map(|mut e| {
                    link_books(&mut e.sources);
                    (seed_id(&g.key), e)
                })
            })
            .collect()
    })
    .get(id)
    .cloned()
}

fn yes() -> bool {
    true
}

const GUIDES_JSON: &str = include_str!("../../../data/reference/guides.json");
const MANUALS_JSON: &str = include_str!("../../../data/manuals/manifest.json");

fn seed_guides() -> Vec<SeedGuide> {
    let mut g: SeedFile = serde_json::from_str(GUIDES_JSON).expect("data/reference/guides.json");
    let m: SeedFile = serde_json::from_str(MANUALS_JSON).expect("data/manuals/manifest.json");
    g.guides.extend(m.guides);
    g.guides
}

/// Every bundled guide and manual by its key: its id and title (for "where to read" links).
pub fn seed_refs() -> std::collections::HashMap<String, (String, String)> {
    seed_guides().into_iter().map(|g| (g.key.clone(), (seed_id(&g.key), g.title))).collect()
}

pub fn seed_id(key: &str) -> String {
    uuid::Uuid::new_v5(&NS, key.as_bytes()).to_string()
}

fn fingerprint(s: &str) -> String {
    format!("{:016x}", s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

fn meta(conn: &Connection, key: &str) -> Result<Option<String>, DbError> {
    Ok(conn.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub(crate) fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<(), DbError> {
    conn.execute("INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])?;
    Ok(())
}

/// Seed guides whose "needs" named no catalog item. Shown on the Library
/// screen as "flagged for review" (spec: never silently dropped).
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Unmatched {
    pub guide: String,
    pub name: String,
}

/// On unlock: bring the seed guides and the search index up to date. Does
/// nothing when neither the guides nor the catalog changed since last time.
pub fn sync(conn: &Connection) -> Result<(), DbError> {
    let catalog = meta(conn, "catalog_version")?.unwrap_or_default();
    let want = format!("{}-{}-r1", fingerprint(&format!("{GUIDES_JSON}{MANUALS_JSON}")), catalog);
    if meta(conn, "knowledge_version")?.as_deref() == Some(want.as_str()) {
        return Ok(());
    }
    let tx = db::Atomic::begin(conn)?;
    import_guides(&tx)?;
    rebuild_index(&tx)?;
    set_meta(&tx, "knowledge_version", &want)?;
    tx.commit()?;
    Ok(())
}

fn import_guides(conn: &Connection) -> Result<Vec<Unmatched>, DbError> {
    let now = now_iso();
    let guides = seed_guides();
    conn.execute("UPDATE guide SET deleted = 1, modified_at = ?1 WHERE origin = 'seed' AND deleted = 0", [&now])?;
    conn.execute("DELETE FROM link WHERE origin = 'seed' AND (from_type = 'guide' OR to_type = 'guide')", [])?;
    let mut unmatched = vec![];
    for g in &guides {
        let id = seed_id(&g.key);
        conn.execute(
            "INSERT INTO guide (id, kind, title, summary, body, steps, practice_checklist, skill_name, source, source_url, license,
               resource_path, origin, created_at, modified_at, deleted, topic, families, commercial_ok, household_until)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,'seed',?13,?13,0,?14,?15,?16,?17)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, title=excluded.title, summary=excluded.summary, body=excluded.body,
               steps=excluded.steps, practice_checklist=excluded.practice_checklist, skill_name=excluded.skill_name,
               source=excluded.source, source_url=excluded.source_url, license=excluded.license,
               resource_path=excluded.resource_path, modified_at=excluded.modified_at, deleted=0, topic=excluded.topic,
               families=excluded.families, commercial_ok=excluded.commercial_ok, household_until=excluded.household_until",
            params![
                id, g.kind, g.title, g.summary, g.body, serde_json::to_string(&g.steps).unwrap(), serde_json::to_string(&g.practice).unwrap(),
                g.skill, g.source, g.source_url, g.license, g.file, now, g.topic, serde_json::to_string(&g.families).unwrap(), g.commercial_ok, g.household_until
            ],
        )?;
        for name in &g.needs {
            let target: Option<String> = conn
                .query_row("SELECT id FROM catalog_item WHERE name = ?1 COLLATE NOCASE AND deleted = 0 ORDER BY active DESC LIMIT 1", [name], |r| r.get(0))
                .optional()?;
            match target {
                Some(t) => {
                    conn.execute(
                        "INSERT OR IGNORE INTO link (id, from_type, from_id, link_type, to_type, to_id, origin, created_at, modified_at)
                         VALUES (?1, 'guide', ?2, 'needs', 'catalog_item', ?3, 'seed', ?4, ?4)",
                        params![new_id(), id, t, now],
                    )?;
                }
                None => unmatched.push(Unmatched { guide: g.title.clone(), name: name.clone() }),
            }
        }
    }
    set_meta(conn, "guide_unmatched", &serde_json::to_string(&unmatched.iter().map(|u| (&u.guide, &u.name)).collect::<Vec<_>>()).unwrap())?;
    db::log_change(conn, "guide", None, "imported", &format!("Reference Library: {} built-in guides, cards and manuals", guides.len()))?;
    Ok(unmatched)
}

pub fn unmatched(conn: &Connection) -> Result<Vec<Unmatched>, DbError> {
    let raw = meta(conn, "guide_unmatched")?.unwrap_or_else(|| "[]".into());
    let pairs: Vec<(String, String)> = serde_json::from_str(&raw).unwrap_or_default();
    Ok(pairs.into_iter().map(|(guide, name)| Unmatched { guide, name }).collect())
}

// ------------------------------------------------------------------- search

fn catalog_text(conn: &Connection, id: &str) -> Result<Option<(String, String)>, DbError> {
    conn.query_row(
        "SELECT name, COALESCE(what,'') || ' ' || COALESCE(how_used,'') || ' ' || COALESCE(tags,'') || ' ' || COALESCE(survival_role,'')
           || ' ' || COALESCE(thriving_role,'') || ' ' || COALESCE(skill,''), extra FROM catalog_item WHERE id = ?1 AND deleted = 0",
        [id],
        |r| {
            let extra: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default();
            let more: Vec<&str> = extra.values().filter_map(|v| v.as_str()).collect();
            Ok((r.get(0)?, format!("{} {}", r.get::<_, String>(1)?, more.join(" "))))
        },
    )
    .optional()
    .map_err(Into::into)
}

fn guide_text(conn: &Connection, id: &str) -> Result<Option<(String, String)>, DbError> {
    conn.query_row(
        "SELECT title, summary, body, steps, practice_checklist, skill_name, source, file_name FROM guide WHERE id = ?1 AND deleted = 0",
        [id],
        |r| {
            let list = |i: usize| -> rusqlite::Result<String> {
                Ok(serde_json::from_str::<Vec<String>>(&r.get::<_, String>(i)?).unwrap_or_default().join(" "))
            };
            let opt = |i: usize| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) };
            let body = [opt(1)?, opt(2)?, list(3)?, list(4)?, opt(5)?, opt(6)?, opt(7)?].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("
");
            Ok((r.get(0)?, body))
        },
    )
    .optional()
    .map_err(Into::into)
}

fn find_text(conn: &Connection, id: &str) -> Result<Option<(String, String)>, DbError> {
    conn.query_row(
        "SELECT COALESCE(c.name, 'Unidentified ' || f.kind) || ' find, ' || f.found_on,
           COALESCE(f.place,'') || ' ' || COALESCE(f.notes,'') || ' ' || COALESCE(f.spore_print_color,'')
         FROM forage_find f LEFT JOIN catalog_item c ON c.id = f.catalog_item_id WHERE f.id = ?1 AND f.deleted = 0",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(Into::into)
}

/// Put one record's current text into the index (or take it out if deleted).
pub fn index(conn: &Connection, kind: &str, id: &str) -> Result<(), DbError> {
    conn.execute("DELETE FROM knowledge_fts WHERE kind = ?1 AND ref_id = ?2", params![kind, id])?;
    let text = match kind {
        "catalog_item" => catalog_text(conn, id)?,
        "guide" => guide_text(conn, id)?,
        "forage_find" => find_text(conn, id)?,
        _ => None,
    };
    if let Some((title, body)) = text {
        conn.execute("INSERT INTO knowledge_fts (kind, ref_id, title, body) VALUES (?1, ?2, ?3, ?4)", params![kind, id, title, body])?;
    }
    Ok(())
}

pub fn rebuild_index(conn: &Connection) -> Result<(), DbError> {
    conn.execute("DELETE FROM knowledge_fts", [])?;
    for (kind, sql) in [
        ("catalog_item", "SELECT id FROM catalog_item WHERE deleted = 0"),
        ("guide", "SELECT id FROM guide WHERE deleted = 0"),
        ("forage_find", "SELECT id FROM forage_find WHERE deleted = 0"),
    ] {
        let ids: Vec<String> = conn.prepare(sql)?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for id in ids {
            index(conn, kind, &id)?;
        }
    }
    Ok(())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryHit {
    /// "catalog_item", "guide" or "forage_find"
    pub kind: String,
    pub id: String,
    pub title: String,
    /// What sort of page: "Herb", "Fungus", "Guide", "Quick card", a catalog tab...
    pub label: String,
    /// A few words around the match; the matched words sit between \u{1} and \u{2}.
    pub snippet: String,
    pub dangerous: bool,
    /// The search filter it falls under: "guides" (guides, cards, documents,
    /// recipes, notes), "manuals", "herbs" (herbs and fungi), "finds" or
    /// "catalog" (the supplies catalog).
    pub group: String,
    /// A manual's branch of knowledge (the first part of its shelf).
    pub branch: Option<String>,
}

/// Turn what the person typed into a safe FTS5 query: every word must appear
/// (as a word or the start of one). Quotes stop FTS5 reading words as syntax.
fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_string())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Full-text search across the catalog, guides and finds. Titles count most.
pub fn search(conn: &Connection, q: &str, limit: usize) -> Result<Vec<LibraryHit>, DbError> {
    let Some(m) = fts_query(q) else { return Ok(vec![]) };
    let mut stmt = conn.prepare(
        "SELECT kind, ref_id, title, snippet(knowledge_fts, 3, char(1), char(2), '…', 14)
         FROM knowledge_fts WHERE knowledge_fts MATCH ?1 ORDER BY bm25(knowledge_fts, 0, 0, 10, 1) LIMIT ?2",
    )?;
    let rows: Vec<(String, String, String, String)> =
        stmt.query_map(params![m, limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (kind, id, title, snippet) in rows {
        let (label, dangerous) = label_of(conn, &kind, &id)?;
        let (group, branch) = match kind.as_str() {
            "guide" => {
                let (k, topic): (String, Option<String>) = conn.query_row("SELECT kind, topic FROM guide WHERE id = ?1", [&id], |r| Ok((r.get(0)?, r.get(1)?)))?;
                if k == "manual" {
                    ("manuals", topic.and_then(|t| t.split(" › ").next().map(String::from)))
                } else {
                    ("guides", None)
                }
            }
            "forage_find" => ("finds", None),
            _ if is_herbal(conn, &id)? => ("herbs", None),
            _ => ("catalog", None),
        };
        out.push(LibraryHit { kind, id, title, label, snippet, dangerous, group: group.into(), branch });
    }
    Ok(out)
}

/// Search with the Library's "Filter by": one group (see LibraryHit.group)
/// and, for manuals, one branch of knowledge. Filters after matching, over a
/// wide first pass, so a narrow filter still finds its best matches.
pub fn search_filtered(conn: &Connection, q: &str, group: Option<&str>, branch: Option<&str>, limit: usize) -> Result<Vec<LibraryHit>, DbError> {
    if group.is_none() && branch.is_none() {
        return search(conn, q, limit);
    }
    Ok(search(conn, q, 1000)?
        .into_iter()
        .filter(|h| group.is_none_or(|g| h.group == g))
        .filter(|h| branch.is_none_or(|b| h.branch.as_deref() == Some(b)))
        .take(limit)
        .collect())
}

fn label_of(conn: &Connection, kind: &str, id: &str) -> Result<(String, bool), DbError> {
    Ok(match kind {
        "guide" => {
            let k: String = conn.query_row("SELECT kind FROM guide WHERE id = ?1", [id], |r| r.get(0))?;
            (KINDS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or("Guide").to_string(), false)
        }
        "forage_find" => ("Find".into(), false),
        _ => match safety::gates(conn, id)? {
            Some(g) if is_herbal(conn, id)? => {
                let what = if g.fungus { "Fungus" } else { "Herb or plant" };
                (if g.dangerous { format!("{what}: dangerous") } else { what.into() }, g.dangerous)
            }
            _ => {
                let sheet: String = conn.query_row("SELECT sheet FROM catalog_item WHERE id = ?1", [id], |r| r.get(0))?;
                (format!("Catalog · {sheet}"), false)
            }
        },
    })
}

fn is_herbal(conn: &Connection, id: &str) -> Result<bool, DbError> {
    Ok(conn.query_row("SELECT sheet = '2b Herbal Remedies' FROM catalog_item WHERE id = ?1", [id], |r| r.get(0)).optional()?.unwrap_or(false))
}

// ------------------------------------------------------------------- guides

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GuideRow {
    pub id: String,
    pub kind: String,
    pub kind_label: String,
    pub title: String,
    pub summary: Option<String>,
    pub skill_name: Option<String>,
    pub origin: String,
    pub source: Option<String>,
    pub has_file: bool,
    pub modified_at: String,
    /// Library shelf, for grouping manuals.
    pub topic: Option<String>,
    /// May be included in a version of the app that is sold.
    pub commercial_ok: bool,
    /// For this household only until this date: not to be shared before it.
    pub household_until: Option<String>,
}

fn guide_row(r: &rusqlite::Row) -> rusqlite::Result<GuideRow> {
    let kind: String = r.get(1)?;
    Ok(GuideRow {
        id: r.get(0)?,
        kind_label: KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).unwrap_or("Guide").into(),
        kind,
        title: r.get(2)?,
        summary: r.get(3)?,
        skill_name: r.get(4)?,
        origin: r.get(5)?,
        source: r.get(6)?,
        has_file: r.get::<_, Option<String>>(7)?.is_some(),
        modified_at: r.get(8)?,
        topic: r.get(9)?,
        commercial_ok: r.get(10)?,
        household_until: r.get(11)?,
    })
}

const GUIDE_COLS: &str =
    "id, kind, title, summary, skill_name, origin, source, COALESCE(file_name, resource_path), modified_at, topic, commercial_ok, household_until";

pub fn guides(conn: &Connection) -> Result<Vec<GuideRow>, DbError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {GUIDE_COLS} FROM guide WHERE deleted = 0
         ORDER BY CASE kind WHEN 'quick_card' THEN 0 WHEN 'guide' THEN 1 WHEN 'manual' THEN 2 ELSE 3 END, title COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([], guide_row)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Guides that teach a skill (by name), for the Skills screen and practice logs.
pub fn guides_for_skill(conn: &Connection, skill: &str) -> Result<Vec<GuideRow>, DbError> {
    let mut stmt = conn.prepare(&format!("SELECT {GUIDE_COLS} FROM guide WHERE deleted = 0 AND skill_name = ?1 COLLATE NOCASE ORDER BY title"))?;
    let rows = stmt.query_map([skill], guide_row)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// A recommended guide or manual for a goal or task.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Read {
    #[serde(flatten)]
    pub row: GuideRow,
    /// Which of the goal's or task's families it serves.
    pub families: Vec<String>,
}

/// What to read for a goal or task: every guide and manual tagged with one
/// of its skill families, best first. A guide serving more of the families
/// ranks higher; then one whose title or skill shares words with the goal's
/// own name or the skill it teaches ("canning" finds the canning guide
/// before a general one), or,
/// at half the weight, with its summary; then
/// short guides and quick cards before long manuals, since they are quicker
/// to act on; then focused books (tagged with fewer families) before broad ones.
pub fn reads(conn: &Connection, families: &[String], text: &str) -> Result<Vec<Read>, DbError> {
    if families.is_empty() {
        return Ok(vec![]);
    }
    let words = crate::library::stems(text);
    let mut stmt = conn.prepare(&format!("SELECT {GUIDE_COLS}, families FROM guide WHERE deleted = 0"))?;
    let rows: Vec<(GuideRow, String)> = stmt.query_map([], |r| Ok((guide_row(r)?, r.get(12)?)))?.collect::<Result<_, _>>()?;
    let mut out: Vec<(i64, usize, Read)> = vec![];
    for (row, fams) in rows {
        let fams: Vec<String> = serde_json::from_str(&fams).unwrap_or_default();
        let matched: Vec<String> = families.iter().filter(|f| fams.iter().any(|x| x.eq_ignore_ascii_case(f))).cloned().collect();
        if matched.is_empty() {
            continue;
        }
        let title = crate::library::stems(&row.title);
        let overlap = words.iter().filter(|w| title.contains(w)).count() as i64;
        let about = crate::library::stems(row.summary.as_deref().unwrap_or(""));
        let in_summary = words.iter().filter(|w| !title.contains(w) && about.contains(w)).count() as i64;
        let skill_words = crate::library::stems(row.skill_name.as_deref().unwrap_or(""));
        let skill = words.iter().filter(|w| skill_words.contains(w)).count() as i64;
        let quick = matches!(row.kind.as_str(), "guide" | "quick_card");
        let score = matched.len() as i64 * 100 + overlap * 20 + in_summary * 10 + skill * 25 + if quick { 5 } else { 0 };
        out.push((score, fams.len(), Read { row, families: matched }));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.row.title.to_lowercase().cmp(&b.2.row.title.to_lowercase())));
    Ok(out.into_iter().map(|(_, _, r)| r).collect())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    #[serde(flatten)]
    pub row: GuideRow,
    pub body: Option<String>,
    pub steps: Vec<String>,
    pub practice_checklist: Vec<String>,
    pub source_url: Option<String>,
    pub license: Option<String>,
    pub resource_path: Option<String>,
    pub file_name: Option<String>,
    pub file_mime: Option<String>,
    pub file_size: Option<i64>,
    pub links: Vec<LinkView>,
    /// What modern research says of the old method a manual teaches.
    pub evidence: Option<Evidence>,
    /// How to read the book's worldview, where the author asked for one.
    pub reader_note: Option<ReaderNote>,
    /// Household members who hold the skill this guide teaches, best first.
    /// Worked out from Skills each time, so it never needs a link added by hand.
    pub people: Vec<SkillHolder>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillHolder {
    pub person_id: String,
    pub person: String,
    pub level: i64,
    pub level_name: String,
}

/// Who in the household holds a skill (by name), highest level first.
pub fn skill_holders(conn: &Connection, skill: &str) -> Result<Vec<SkillHolder>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, ps.level FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 AND p.circle_id = 'c0000000-0000-4000-8000-000000000001' AND s.name = ?1 COLLATE NOCASE ORDER BY ps.level DESC, p.name",
    )?;
    let rows = stmt
        .query_map([skill.trim()], |r| {
            let level: i64 = r.get(2)?;
            Ok(SkillHolder {
                person_id: r.get(0)?,
                person: r.get(1)?,
                level,
                level_name: crate::planning::level_name(level).into(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn guide(conn: &Connection, id: &str) -> Result<Guide, InvError> {
    let row = conn
        .query_row(&format!("SELECT {GUIDE_COLS} FROM guide WHERE id = ?1 AND deleted = 0"), [id], guide_row)
        .optional()?
        .ok_or_else(|| bad("That guide no longer exists."))?;
    let (body, steps, practice, url, license, res, fname, fmime, fsize): (
        Option<String>,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<i64>,
    ) = conn.query_row(
        "SELECT body, steps, practice_checklist, source_url, license, resource_path, file_name, file_mime, file_size FROM guide WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
    )?;
    let people = match &row.skill_name {
        Some(s) => skill_holders(conn, s)?,
        None => vec![],
    };
    Ok(Guide {
        people,
        row,
        body,
        steps: serde_json::from_str(&steps).unwrap_or_default(),
        practice_checklist: serde_json::from_str(&practice).unwrap_or_default(),
        source_url: url,
        license,
        resource_path: res,
        file_name: fname,
        file_mime: fmime,
        file_size: fsize,
        links: links::for_entity(conn, "guide", id)?,
        evidence: evidence_for(id),
        reader_note: reader_note_for(id),
    })
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideInput {
    pub kind: String,
    pub title: String,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub steps: Vec<String>,
    pub practice_checklist: Vec<String>,
    pub skill_name: Option<String>,
    pub source: Option<String>,
    pub source_url: Option<String>,
    /// A household document: its name, type and bytes (base64). None keeps the existing file.
    pub file_name: Option<String>,
    pub file_mime: Option<String>,
    pub file_base64: Option<String>,
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Add (id None) or change a household guide, note, recipe or document.
/// Built-in guides can't be changed: they are replaced on each update.
pub fn save_guide(conn: &Connection, id: Option<&str>, g: &GuideInput) -> Result<String, InvError> {
    if g.title.trim().is_empty() {
        return Err(bad("Give it a title."));
    }
    if !KINDS.iter().any(|k| k.0 == g.kind) || g.kind == "manual" {
        return Err(bad("Choose what it is: guide, quick card, document, family recipe or note."));
    }
    let bytes = match &g.file_base64 {
        Some(b) => {
            let bytes = data_encoding::BASE64.decode(b.as_bytes()).map_err(|_| bad("The file could not be read."))?;
            if bytes.len() > MAX_DOCUMENT_BYTES {
                return Err(bad("That file is over 50 MB. Save a smaller copy first."));
            }
            Some(bytes)
        }
        None => None,
    };
    let steps: Vec<&str> = g.steps.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let practice: Vec<&str> = g.practice_checklist.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    let id = match id {
        Some(id) => {
            let origin: Option<String> = tx.query_row("SELECT origin FROM guide WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0)).optional()?;
            match origin.as_deref() {
                None => return Err(bad("That guide no longer exists.")),
                Some("seed") => return Err(bad("Built-in guides can't be changed. Add your own note or guide and link it.")),
                _ => {}
            }
            tx.execute(
                "UPDATE guide SET kind=?2, title=?3, summary=?4, body=?5, steps=?6, practice_checklist=?7, skill_name=?8, source=?9,
                   source_url=?10, modified_at=?11 WHERE id = ?1",
                params![
                    id, g.kind, g.title.trim(), clean(&g.summary), clean(&g.body), serde_json::to_string(&steps).unwrap(),
                    serde_json::to_string(&practice).unwrap(), clean(&g.skill_name), clean(&g.source), clean(&g.source_url), now
                ],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO guide (id, kind, title, summary, body, steps, practice_checklist, skill_name, source, source_url, origin,
                   created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'household',?11,?11)",
                params![
                    id, g.kind, g.title.trim(), clean(&g.summary), clean(&g.body), serde_json::to_string(&steps).unwrap(),
                    serde_json::to_string(&practice).unwrap(), clean(&g.skill_name), clean(&g.source), clean(&g.source_url), now
                ],
            )?;
            id
        }
    };
    if let Some(bytes) = bytes {
        tx.execute(
            "UPDATE guide SET file_name = ?2, file_mime = ?3, file_size = ?4 WHERE id = ?1",
            params![id, clean(&g.file_name).unwrap_or_else(|| "document".into()), clean(&g.file_mime), bytes.len() as i64],
        )?;
        tx.execute("INSERT INTO guide_file (guide_id, bytes) VALUES (?1, ?2) ON CONFLICT(guide_id) DO UPDATE SET bytes = excluded.bytes", params![id, bytes])?;
    }
    index(&tx, "guide", &id)?;
    db::log_change(&tx, "guide", Some(&id), "saved", &format!("Library: {} saved", g.title.trim()))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_guide(conn: &Connection, id: &str) -> Result<(), InvError> {
    let origin: Option<String> = conn.query_row("SELECT origin FROM guide WHERE id = ?1 AND deleted = 0", [id], |r| r.get(0)).optional()?;
    match origin.as_deref() {
        None => return Err(bad("That guide no longer exists.")),
        Some("seed") => return Err(bad("Built-in guides can't be removed.")),
        _ => {}
    }
    let now = now_iso();
    let tx = db::Atomic::begin(conn)?;
    tx.execute("UPDATE guide SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now])?;
    tx.execute("DELETE FROM guide_file WHERE guide_id = ?1", [id])?; // secure_delete overwrites the bytes
    tx.execute(
        "UPDATE link SET deleted = 1, modified_at = ?2 WHERE (from_type = 'guide' AND from_id = ?1) OR (to_type = 'guide' AND to_id = ?1)",
        params![id, now],
    )?;
    index(&tx, "guide", id)?;
    db::log_change(&tx, "guide", Some(id), "deleted", "Library item removed")?;
    tx.commit()?;
    Ok(())
}

/// A household document's bytes, base64, for viewing in memory (never written to disk).
pub fn guide_file(conn: &Connection, id: &str) -> Result<(String, String), InvError> {
    let (mime, bytes): (Option<String>, Vec<u8>) = conn
        .query_row(
            "SELECT g.file_mime, f.bytes FROM guide g JOIN guide_file f ON f.guide_id = g.id WHERE g.id = ?1 AND g.deleted = 0",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| bad("No file is attached."))?;
    Ok((mime.unwrap_or_else(|| "application/octet-stream".into()), data_encoding::BASE64.encode(&bytes)))
}

// ---------------------------------------------------------------- coverage

/// For each family of skills in the skills library: the guides and manuals
/// that serve it. "If we have a skill in our database there should be at
/// least a manual on the topic": a family with none is a gap to fill.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FamilyCoverage {
    pub family: String,
    /// The family's skills (not hobbies).
    pub skills: Vec<String>,
    pub guides: Vec<(String, String)>,
}

pub fn coverage(conn: &Connection) -> Result<Vec<FamilyCoverage>, DbError> {
    let rows: Vec<(String, String, String)> = conn
        .prepare("SELECT id, title, families FROM guide WHERE deleted = 0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let lib = crate::library::library();
    let mut out: Vec<FamilyCoverage> = vec![];
    for e in lib.entries.iter().filter(|e| e.kind != "hobby") {
        match out.iter_mut().find(|f| f.family == e.family) {
            Some(f) => f.skills.push(e.name.clone()),
            None => out.push(FamilyCoverage { family: e.family.clone(), skills: vec![e.name.clone()], guides: vec![] }),
        }
    }
    for (id, title, fams) in rows {
        let fams: Vec<String> = serde_json::from_str(&fams).unwrap_or_default();
        for f in out.iter_mut().filter(|f| fams.iter().any(|x| x.eq_ignore_ascii_case(&f.family))) {
            f.guides.push((id.clone(), title.clone()));
        }
    }
    Ok(out)
}

// --------------------------------------------------------------- herb page

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    /// What kind of source: "Combined clinical rating", "U.S. evidence", "WHO monograph"...
    pub label: String,
    /// Where it comes from: "U.S.", "EU", "International", "Asia"...
    pub origin: String,
    pub text: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LookAlike {
    pub id: String,
    pub name: String,
    pub dangerous: bool,
    pub warning: Option<String>,
    pub photos: Vec<photos::PhotoRef>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HerbPage {
    pub id: String,
    pub name: String,
    pub what: Option<String>,
    pub group: Option<String>,
    pub scientific: Vec<String>,
    pub family: Option<String>,
    pub active: bool,
    pub gates: safety::Gates,
    /// Tier 1: clinical evidence. The combined rating first, then each source.
    pub tier1: Vec<Claim>,
    /// Tier 2: traditional and field use, never blended into the Tier 1 rating.
    pub tier2: Vec<Claim>,
    /// Safety follows the stricter tier: everything either tier says to watch for.
    pub cautions: Option<String>,
    pub avoid_for: Option<String>,
    /// Possible conflicts with this household's members (allergies, pregnancy, children, prescriptions).
    pub household_warnings: Vec<String>,
    /// Plain facts: part used, forms, where and when, fungi details...
    pub facts: Vec<(String, String)>,
    pub source: Option<String>,
    pub source_origins: Option<String>,
    pub look_alikes: Vec<LookAlike>,
    pub photos: Vec<photos::PhotoRef>,
    pub guides: Vec<GuideRow>,
    pub links: Vec<LinkView>,
    pub finds: Vec<finds::FindRow>,
}

/// Split the EMA column: "Well-established use" is Tier 1, "Traditional use" is Tier 2.
pub fn split_eu(text: &str) -> (Option<String>, Option<String>) {
    let t = text.trim();
    if t.is_empty() {
        return (None, None);
    }
    let trad = t.find("Traditional use");
    let well = t.starts_with("Well-established use");
    match (well, trad) {
        (true, Some(i)) if i > 0 => {
            (Some(t[..i].trim().trim_end_matches([';', ',', '.']).trim().to_string()), Some(t[i..].trim().to_string()))
        }
        (true, _) => (Some(t.to_string()), None),
        (false, Some(_)) => (None, Some(t.to_string())),
        // "None found", "No monograph for...": a Tier 1 fact about the evidence.
        (false, None) => (Some(t.to_string()), None),
    }
}

pub fn herb_page(conn: &Connection, id: &str, photo_dir: Option<&std::path::Path>) -> Result<HerbPage, InvError> {
    let (name, what, active, extra, source): (String, Option<String>, bool, String, Option<String>) = conn
        .query_row("SELECT name, what, active, extra, source FROM catalog_item WHERE id = ?1 AND deleted = 0", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()?
        .ok_or_else(|| bad("That catalog entry no longer exists."))?;
    let extra: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&extra).unwrap_or_default();
    let col = |k: &str| extra.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let gates = safety::gates(conn, id)?.unwrap_or_default();
    let info = safety::plant(&name);

    let claim = |label: &str, origin: &str, key: &str| col(key).map(|text| Claim { label: label.into(), origin: origin.into(), text });
    let (eu_well, eu_trad) = split_eu(&col("EU traditional or established use (EMA)").unwrap_or_default());
    let mut tier1: Vec<Claim> = vec![];
    tier1.extend(claim("Combined clinical rating", "Combined", "Combined clinical rating"));
    tier1.extend(claim("Independent review", "International (Cochrane)", "Independent review (Cochrane)"));
    tier1.extend(claim("WHO monograph", "International (WHO)", "WHO monograph"));
    if let Some(t) = eu_well {
        tier1.push(Claim { label: "EU well-established use".into(), origin: "EU (EMA)".into(), text: t });
    }
    tier1.extend(claim("U.S. evidence", "U.S. (NIH / Natural Medicines)", "U.S. evidence (NIH / Natural Medicines)"));
    tier1.extend(claim("Asian traditional systems (recorded alongside)", "Asia (Chinese medicine, Kampo, Ayurveda)", "Asian traditional systems"));
    let mut tier2: Vec<Claim> = vec![];
    if let Some(t) = eu_trad {
        tier2.push(Claim { label: "EU traditional use".into(), origin: "EU (EMA)".into(), text: t });
    }
    tier2.extend(claim("Survival-medicine literature", "U.S. (survival literature)", "Survival-literature use"));
    tier2.extend(claim("Field preparation", "Field practice", "Field preparation"));
    tier2.extend(claim("Tier 2 sources", "Sources", "Tier 2 sources"));

    let mut facts = vec![];
    for (label, key) in [
        ("Part used", "Part used"),
        ("Forms", "Forms"),
        ("Habitat and when to harvest (Plains and Midwest detail)", "Where it grows and when to harvest (Plains and Midwest)"),
        ("Spore print", "Spore print (fungi)"),
        ("Gills, pores or other", "Gills, pores or other (fungi)"),
        ("Grows on", "Grows on (fungi)"),
        ("Season", "Season (fungi)"),
    ] {
        if let Some(v) = col(key) {
            facts.push((label.to_string(), v));
        }
    }
    // Where it grows across North America (USDA PLANTS), placed before the regional detail.
    if matches!(info.map(|i| i.kind.as_str()), Some("plant" | "lichen")) {
        let at = facts.iter().position(|(k, _)| k.starts_with("Habitat")).unwrap_or(facts.len());
        let text = match ranges::range(&name) {
            Some(r) => {
                let mut t = ranges::summary(r);
                if let Some(h) = crate::location::here::home(conn)?.and_then(|h| ranges::at_home(r, &h.label)) {
                    t = format!("{h} {t}");
                }
                facts.insert(at, ("States and provinces".into(), ranges::places(r)));
                t
            }
            None => "Not recorded growing wild in the United States or Canada (USDA PLANTS): it is bought or grown in a garden, not foraged here.".into(),
        };
        facts.insert(at, ("Where it grows in North America".into(), format!("{text} Source: USDA NRCS PLANTS Database.")));
    }
    let (how_used, maintenance): (Option<String>, Option<String>) =
        conn.query_row("SELECT how_used, maintenance FROM catalog_item WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if let Some(h) = how_used {
        facts.insert(0, ("How used".into(), h));
    }
    if let Some(m) = maintenance {
        facts.push(("Storage and upkeep".into(), m));
    }

    let all_links = links::for_entity(conn, "catalog_item", id)?;
    let mut look_alikes = vec![];
    for l in all_links.iter().filter(|l| l.link_type == "look_alike_of" && l.other_type == "catalog_item") {
        let g = safety::gates(conn, &l.other_id)?.unwrap_or_default();
        look_alikes.push(LookAlike {
            id: l.other_id.clone(),
            name: l.other_name.clone(),
            dangerous: g.dangerous,
            warning: g.look_alike.clone(),
            photos: photos::for_item(conn, &l.other_id, photo_dir)?,
        });
    }
    let mut guides = vec![];
    for l in all_links.iter().filter(|l| l.other_type == "guide") {
        if let Some(g) = conn.query_row(&format!("SELECT {GUIDE_COLS} FROM guide WHERE id = ?1 AND deleted = 0"), [&l.other_id], guide_row).optional()? {
            guides.push(g);
        }
    }

    Ok(HerbPage {
        id: id.into(),
        what,
        group: col("Group"),
        scientific: info.map(|p| p.sci.clone()).unwrap_or_default(),
        family: info.and_then(|p| p.family.clone()),
        active,
        household_warnings: household_warnings(conn, &[col("Cautions and interactions"), col("Avoid for")])?,
        cautions: col("Cautions and interactions"),
        avoid_for: col("Avoid for"),
        tier1,
        tier2,
        facts,
        source,
        source_origins: col("Source origins"),
        look_alikes,
        photos: photos::for_item(conn, id, photo_dir)?,
        guides,
        links: all_links,
        finds: finds::for_item(conn, id)?,
        gates,
        name,
    })
}

/// Match an herb's cautions against the household: allergy and medical tags,
/// pregnancy and nursing, children, and prescriptions on hand. It is a word
/// match, so it can miss things; the screen says to check with a doctor or
/// pharmacist.
pub fn household_warnings(conn: &Connection, texts: &[Option<String>]) -> Result<Vec<String>, DbError> {
    let text = texts.iter().flatten().cloned().collect::<Vec<_>>().join(" ").to_lowercase();
    if text.is_empty() {
        return Ok(vec![]);
    }
    let has_word = |w: &str| {
        let w = w.trim().to_lowercase();
        let stem = w.trim_end_matches('s');
        stem.len() >= 4 && text.contains(stem)
    };
    let mut out = vec![];
    let mut stmt = conn.prepare(
        "SELECT name, COALESCE(allergies,''), COALESCE(medical_history,''),
           CASE WHEN due_date >= date('now', 'localtime') THEN 'pregnant' WHEN breastfeeding IS NOT NULL THEN 'nursing' ELSE '' END,
           birth_date FROM person WHERE deleted = 0 AND circle_id = 'c0000000-0000-4000-8000-000000000001' ORDER BY name",
    )?;
    let people: Vec<(String, String, String, String, Option<String>)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    // The household's own date, not UTC (audit, 2026-12-15): SQLite reads the computer's time zone.
    let local: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    let today = crate::inventory::parse_date(&local).unwrap_or_else(|_| time::OffsetDateTime::now_utc().date());
    for (name, allergies, medical, preg, birth) in people {
        for tag in crate::library::split_tags(&allergies) {
            if has_word(&tag) {
                out.push(format!("{name}: allergy \"{tag}\""));
            }
        }
        for tag in crate::library::split_tags(&medical) {
            if has_word(&tag) {
                out.push(format!("{name}: medical history \"{tag}\""));
            }
        }
        if preg.starts_with("pregnant") && text.contains("pregnan") {
            out.push(format!("{name}: pregnant"));
        }
        if preg.starts_with("nursing") && (text.contains("breastfeed") || text.contains("nursing") || text.contains("lactat")) {
            out.push(format!("{name}: nursing"));
        }
        if let Some(b) = birth.and_then(|b| crate::inventory::parse_date(&b).ok()) {
            let age = (today - b).whole_days() / 365;
            if age < 12 && (text.contains("child") || text.contains("infant") || text.contains("under 1")) {
                out.push(format!("{name}: a child ({age})"));
            }
        }
    }
    // Prescriptions on hand: any word of 5+ letters from the product's name found in the cautions.
    let mut stmt = conn.prepare(
        "SELECT DISTINCT p.name FROM product p LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.category_id = 'ca000000-0000-4000-8000-000000000002' AND s.name LIKE 'Prescription%'",
    )?;
    let meds: Vec<String> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for m in meds {
        if m.split(|c: char| !c.is_alphanumeric()).any(|w| w.len() >= 5 && text.contains(&w.to_lowercase())) {
            out.push(format!("Prescription on hand: {m}"));
        }
    }
    Ok(out)
}

/// The herbal tab, for browsing: every herb, plant and fungus with its group.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HerbRow {
    pub id: String,
    pub name: String,
    pub group: String,
    pub fungus: bool,
    pub dangerous: bool,
    pub active: bool,
    pub rating: Option<String>,
}

pub fn herbs(conn: &Connection) -> Result<Vec<HerbRow>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, active, extra FROM catalog_item WHERE deleted = 0 AND sheet = '2b Herbal Remedies' ORDER BY name COLLATE NOCASE",
    )?;
    let rows: Vec<(String, String, bool, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (id, name, active, extra) in rows {
        let g = safety::gates(conn, &id)?.unwrap_or_default();
        let e: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&extra).unwrap_or_default();
        out.push(HerbRow {
            group: e.get("Group").and_then(|v| v.as_str()).unwrap_or("Other").to_string(),
            rating: e.get("Combined clinical rating").and_then(|v| v.as_str()).map(String::from),
            fungus: g.fungus,
            dangerous: g.dangerous,
            id,
            name,
            active,
        });
    }
    Ok(out)
}
