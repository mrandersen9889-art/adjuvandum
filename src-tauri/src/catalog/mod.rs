//! The seed catalog.
//!
//! At build time, build.rs reads every tab of the workbooks in data/seed/ and
//! embeds them as JSON. When a database is opened, `sync` compares the
//! embedded catalog's version with the one the database last imported, and
//! imports again if they differ. Entry ids are derived from workbook + tab +
//! item name, so a re-import updates entries instead of duplicating them.
//!
//! The Substitutes and Works with columns are free text. A phrase becomes a
//! typed link only when it resolves to exactly one catalog entry; every other
//! phrase is kept as a plain-text mention. That is how the import guarantees
//! zero broken links, and `link_report` lists what did not resolve.

use crate::db::{self, DbError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const EMBEDDED: &str = include_str!(concat!(env!("OUT_DIR"), "/catalog.json"));

/// Namespace for catalog ids (a fixed random UUID; never change it).
const NS: uuid::Uuid = uuid::uuid!("6d2f1c84-9a0e-4b7e-bf55-0c3a9e41d2a7");

#[derive(Deserialize)]
pub struct Embedded {
    pub version: String,
    pub rows: Vec<SeedRow>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SeedRow {
    pub workbook: String,
    pub sheet: String,
    pub row: usize,
    pub cols: BTreeMap<String, String>,
}

impl SeedRow {
    fn get(&self, key: &str) -> Option<&str> {
        self.cols.get(key).map(|s| s.as_str()).filter(|s| !s.is_empty())
    }
}

pub fn embedded() -> Embedded {
    serde_json::from_str(EMBEDDED).expect("embedded catalog is valid JSON")
}

/// Category column wording → category code (1..9).
fn category_code(name: &str) -> Option<i64> {
    Some(match name {
        "Food and Water" => 1,
        "Medicine and Medical Supplies" | "Medicine" => 2,
        "Utilities" => 3,
        "Knowledge Base and Tools" => 4,
        "Security Weapons and Ammo" | "Security, Weapons and Ammo" => 5,
        "Communications" => 6,
        "Baby and Child Supplies" => 7,
        "General Household Items" => 8,
        "Morale and Enrichment" => 9,
        _ => return None,
    })
}

/// Columns stored in their own catalog_item fields. Anything else goes to `extra`.
const BASE_COLUMNS: &[&str] = &[
    "Category", "Subcategory", "Item", "Tags", "Trade tags", "Power type", "Maslow tier", "What", "How used",
    "Skill", "Inputs consumed", "Maintenance", "Survival role", "Thriving role", "Hazards addressed",
    "Substitutes", "Works with", "Shelf life (1-5)", "Service life (1-5)", "Repairability (1-5)",
    "Independence (1-5)", "Low upkeep (1-5)", "Source", "Active",
];

/// One catalog entry, ready to store.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub workbook: String,
    pub sheet: String,
    pub category_code: i64,
    /// None for Knowledge Base entries: their trades are tags, not subcategories (spec: Category 4).
    pub subcategory: Option<String>,
    pub name: String,
    pub substitutes: Vec<String>,
    pub works_with: Vec<String>,
    row: SeedRow,
}

fn rating(r: &SeedRow, k: &str) -> Option<i64> {
    r.get(k).and_then(|v| v.parse::<f64>().ok()).map(|f| f.round() as i64).filter(|n| (1..=5).contains(n))
}

fn phrases(v: Option<&str>) -> Vec<String> {
    v.unwrap_or("")
        .split(';')
        .map(|s| s.trim().trim_end_matches('.').trim().to_string())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none") && !s.eq_ignore_ascii_case("n/a"))
        .collect()
}

/// Turn seed rows into entries. Errors name the tab and row of any bad row.
pub fn entries(rows: &[SeedRow]) -> Result<Vec<Entry>, String> {
    let mut out = Vec::with_capacity(rows.len());
    let mut seen: HashMap<String, usize> = HashMap::new();
    for r in rows {
        let name = r.get("Item").ok_or_else(|| format!("{} row {}: no Item", r.sheet, r.row))?.to_string();
        let cat = r.get("Category").unwrap_or("");
        let code = category_code(cat).ok_or_else(|| format!("{} row {}: unknown Category \"{cat}\"", r.sheet, r.row))?;
        // Knowledge Base tabs are trades (Carpentry, Plumbing, ...). The spec makes trades tags, not
        // subcategories, so these entries carry no subcategory; the sheet's own Subcategory is kept as a group.
        // Other tabs: the sheet's subcategory maps onto the spec's (data/reference/category-templates.json),
        // so entries get the right template fields; the sheet's own name is kept as the group.
        let subcategory = if code == 4 {
            None
        } else {
            let own = r.get("Subcategory").unwrap_or("General");
            Some(crate::templates::map_catalog_subcategory(code, own).unwrap_or_else(|| own.to_string()))
        };
        let mut key = format!("{}/{}/{}", r.workbook, r.sheet, name.to_lowercase());
        let n = seen.entry(key.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            key = format!("{key}#{}", *n); // same item listed twice on one tab
        }
        out.push(Entry {
            id: uuid::Uuid::new_v5(&NS, key.as_bytes()).to_string(),
            workbook: r.workbook.clone(),
            sheet: r.sheet.clone(),
            category_code: code,
            subcategory,
            name,
            substitutes: phrases(r.get("Substitutes")),
            works_with: phrases(r.get("Works with")),
            row: r.clone(),
        });
    }
    Ok(out)
}

// ------------------------------------------------------------------ matching

/// Normalize a name for matching: lower case, "&" as "and", no parenthetical
/// notes, punctuation as spaces, simple plurals made singular.
pub fn normalize(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            _ if depth > 0 => {}
            '&' => t.push_str(" and "),
            c if c.is_alphanumeric() => t.extend(c.to_lowercase()),
            _ => t.push(' '),
        }
    }
    t.split_whitespace().map(singular).collect::<Vec<_>>().join(" ")
}

fn singular(w: &str) -> String {
    if w.len() > 4 && (w.ends_with("ches") || w.ends_with("shes") || w.ends_with("sses") || w.ends_with("xes")) {
        w[..w.len() - 2].to_string()
    } else if w.len() > 3 && w.ends_with("ies") {
        format!("{}y", &w[..w.len() - 3])
    } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") {
        w[..w.len() - 1].to_string()
    } else {
        w.to_string()
    }
}

/// Names an entry answers to: its full name, and each part of a name that
/// lists several things ("Ammo cans and desiccant" → "ammo can", "desiccant").
fn keys_for(name: &str) -> Vec<String> {
    let full = normalize(name);
    let mut keys = vec![full.clone()];
    let no_paren: String = name.split('(').next().unwrap_or(name).to_string();
    for part in no_paren.split([';', ',', '/']).flat_map(|p| p.split(" and ")).flat_map(|p| p.split(" or ")) {
        let k = normalize(part);
        // A part must be at least two words: single words split out of a list
        // ("bucket" from "Mop; bucket; and broom") are too general to name an item.
        if k.split(' ').count() >= 2 && !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

pub struct Index<'a> {
    by_key: HashMap<String, Vec<&'a Entry>>,
}

impl<'a> Index<'a> {
    pub fn new(entries: &'a [Entry]) -> Self {
        let mut by_key: HashMap<String, Vec<&Entry>> = HashMap::new();
        for e in entries {
            for k in keys_for(&e.name) {
                by_key.entry(k).or_default().push(e);
            }
        }
        Index { by_key }
    }

    /// The single entry a phrase means, or None. When several entries answer
    /// to the phrase, prefer one on the same tab, then in the same workbook;
    /// if that still leaves more than one, the phrase is ambiguous.
    pub fn resolve(&self, phrase: &str, from: &Entry) -> Option<&'a Entry> {
        let mut cands: Vec<&Entry> = self.by_key.get(&normalize(phrase))?.iter().copied().filter(|e| e.id != from.id).collect();
        cands.sort_by(|a, b| a.id.cmp(&b.id));
        cands.dedup_by(|a, b| a.id == b.id);
        let narrows: [fn(&Entry, &Entry) -> bool; 2] =
            [|e, f| e.sheet == f.sheet && e.workbook == f.workbook, |e, f| e.workbook == f.workbook];
        for narrow in narrows {
            if cands.len() > 1 {
                let n: Vec<&Entry> = cands.iter().copied().filter(|e| narrow(e, from)).collect();
                if !n.is_empty() {
                    cands = n;
                }
            }
        }
        (cands.len() == 1).then(|| cands[0])
    }
}

// -------------------------------------------------------------------- import

/// Import the embedded catalog if this database has not seen this version yet.
pub fn sync(conn: &Connection) -> Result<(), DbError> {
    let cat = embedded();
    let have: Option<String> =
        conn.query_row("SELECT value FROM app_meta WHERE key = 'catalog_version'", [], |r| r.get(0)).optional()?;
    // The import rules can change too; bumping IMPORT_REVISION re-imports once.
    let version = format!("{}-r{IMPORT_REVISION}", cat.version);
    if have.as_deref() == Some(version.as_str()) {
        return Ok(());
    }
    import(conn, &version, &cat.rows)
}

/// Raise when the import rules change. r2: Knowledge Base trades are tags, not subcategories.
/// r3: catalog subcategories map onto the template's. r4: look-alike warnings become links.
const IMPORT_REVISION: u32 = 4;

pub fn import(conn: &Connection, version: &str, rows: &[SeedRow]) -> Result<(), DbError> {
    let entries = entries(rows).map_err(|m| DbError::Sql(rusqlite::Error::InvalidParameterName(m)))?;
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;

    let mut cat_ids: HashMap<i64, String> = HashMap::new();
    for (code, id) in tx.prepare("SELECT code, id FROM category")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.flatten() {
        cat_ids.insert(code, id);
    }

    // Subcategories: one per (category, name), in first-seen order.
    let mut sub_ids: HashMap<(i64, String), String> = HashMap::new();
    for e in &entries {
        let Some(sub) = &e.subcategory else { continue };
        let k = (e.category_code, sub.clone());
        if sub_ids.contains_key(&k) {
            continue;
        }
        let id = crate::templates::subcategory_id(e.category_code, sub);
        tx.execute(
            "INSERT INTO subcategory (id, category_id, name, sort, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT(id) DO UPDATE SET deleted = 0",
            params![id, cat_ids[&e.category_code], sub, sub_ids.len() as i64, now],
        )?;
        sub_ids.insert(k, id);
    }

    // Entries: upsert; entries no longer in the seed are marked deleted.
    tx.execute("UPDATE catalog_item SET deleted = 1, modified_at = ?1 WHERE deleted = 0", [&now])?;
    for e in &entries {
        let r = &e.row;
        let mut extra = serde_json::Map::new();
        for (k, v) in &r.cols {
            if !BASE_COLUMNS.contains(&k.as_str()) {
                extra.insert(k.clone(), serde_json::Value::String(v.clone()));
            }
        }
        if let Some(g) = r.get("Subcategory") {
            extra.insert("Group".into(), serde_json::Value::String(g.into()));
        }
        let tier = r.get("Maslow tier").and_then(|t| t.chars().next()).and_then(|c| c.to_digit(10)).map(i64::from);
        tx.execute(
            "INSERT INTO catalog_item (id, workbook, sheet, category_id, subcategory_id, name, tags, power_type, maslow_tier,
               what, how_used, skill, inputs_consumed, maintenance, survival_role, thriving_role, hazards, substitutes,
               works_with, shelf_life, service_life, repairability, independence, low_upkeep, source, active, extra,
               created_at, modified_at, deleted)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?28,0)
             ON CONFLICT(id) DO UPDATE SET workbook=excluded.workbook, sheet=excluded.sheet, category_id=excluded.category_id,
               subcategory_id=excluded.subcategory_id, name=excluded.name, tags=excluded.tags, power_type=excluded.power_type,
               maslow_tier=excluded.maslow_tier, what=excluded.what, how_used=excluded.how_used, skill=excluded.skill,
               inputs_consumed=excluded.inputs_consumed, maintenance=excluded.maintenance, survival_role=excluded.survival_role,
               thriving_role=excluded.thriving_role, hazards=excluded.hazards, substitutes=excluded.substitutes,
               works_with=excluded.works_with, shelf_life=excluded.shelf_life, service_life=excluded.service_life,
               repairability=excluded.repairability, independence=excluded.independence, low_upkeep=excluded.low_upkeep,
               source=excluded.source, active=excluded.active, extra=excluded.extra, modified_at=excluded.modified_at, deleted=0",
            params![
                e.id, e.workbook, e.sheet, cat_ids[&e.category_code], e.subcategory.as_ref().map(|s| &sub_ids[&(e.category_code, s.clone())]), e.name,
                r.get("Tags").or(r.get("Trade tags")), r.get("Power type"), tier, r.get("What"), r.get("How used"), r.get("Skill"),
                r.get("Inputs consumed"), r.get("Maintenance"), r.get("Survival role"), r.get("Thriving role"),
                r.get("Hazards addressed"), r.get("Substitutes"), r.get("Works with"),
                rating(r, "Shelf life (1-5)"), rating(r, "Service life (1-5)"), rating(r, "Repairability (1-5)"),
                rating(r, "Independence (1-5)"), rating(r, "Low upkeep (1-5)"), r.get("Source"),
                (r.get("Active").unwrap_or("Yes").eq_ignore_ascii_case("yes")) as i64,
                serde_json::Value::Object(extra).to_string(), now,
            ],
        )?;
    }

    // Seed links and mentions are rebuilt from scratch each import.
    tx.execute("DELETE FROM link WHERE origin = 'seed'", [])?;
    tx.execute("DELETE FROM catalog_mention", [])?;
    let index = Index::new(&entries);
    let mut n_links = 0;
    for e in &entries {
        for (relation, list) in [("substitute_for", &e.substitutes), ("works_with", &e.works_with)] {
            for p in list {
                match index.resolve(p, e) {
                    Some(t) => {
                        // "Felling axe — Substitutes: Bow saw" means the bow saw substitutes for the axe.
                        let (from, to) = match relation {
                            "substitute_for" => (&t.id, &e.id),
                            _ if e.id < t.id => (&e.id, &t.id), // works_with is symmetric: store once
                            _ => (&t.id, &e.id),
                        };
                        n_links += tx.execute(
                            "INSERT OR IGNORE INTO link (id, from_type, from_id, link_type, to_type, to_id, origin, created_at, modified_at)
                             VALUES (?1, 'catalog_item', ?2, ?3, 'catalog_item', ?4, 'seed', ?5, ?5)",
                            params![db::new_id(), from, relation, to, now],
                        )?;
                    }
                    None => {
                        tx.execute(
                            "INSERT OR IGNORE INTO catalog_mention (catalog_item_id, relation, phrase) VALUES (?1, ?2, ?3)",
                            params![e.id, relation, p],
                        )?;
                    }
                }
            }
        }
    }

    // Look-alike warnings: a warning that names another plant or fungus on the
    // same tab becomes a two-way "Look-alike of" link ("Morel: FALSE MORELS
    // (deadly) have..." links Morel and False morels).
    for (a, b) in look_alike_pairs(&entries) {
        let (from, to) = if a.id < b.id { (&a.id, &b.id) } else { (&b.id, &a.id) };
        n_links += tx.execute(
            "INSERT OR IGNORE INTO link (id, from_type, from_id, link_type, to_type, to_id, origin, created_at, modified_at)
             VALUES (?1, 'catalog_item', ?2, 'look_alike_of', 'catalog_item', ?3, 'seed', ?4, ?4)",
            params![db::new_id(), from, to, now],
        )?;
    }

    // Tidy up: catalog subcategories nothing uses any more are hidden.
    tx.execute(
        "UPDATE subcategory SET deleted = 1, modified_at = ?1 WHERE source = 'catalog' AND deleted = 0
           AND id NOT IN (SELECT subcategory_id FROM catalog_item WHERE deleted = 0 AND subcategory_id IS NOT NULL)
           AND id NOT IN (SELECT subcategory_id FROM product WHERE subcategory_id IS NOT NULL)
           AND id NOT IN (SELECT subcategory_id FROM field_def WHERE subcategory_id IS NOT NULL)",
        [&now],
    )?;

    tx.execute(
        "INSERT INTO app_meta (key, value) VALUES ('catalog_version', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [version],
    )?;
    db::log_change(
        &tx,
        "catalog",
        None,
        "imported",
        &format!("Seed catalog imported: {} entries, {} links", entries.len(), n_links),
    )?;
    tx.commit()?;
    Ok(())
}

/// Entries whose Look-alike warning names another entry on the same tab.
/// A name matches as whole words: the entry's full name, or a part of it of
/// two words or more ("death cap" from "Death cap and destroying angels").
/// Pairs listed in data/reference/plants.json "lookalike_ignore" are skipped.
pub fn look_alike_pairs(entries: &[Entry]) -> Vec<(&Entry, &Entry)> {
    let mut out: Vec<(&Entry, &Entry)> = vec![];
    for e in entries {
        let Some(w) = e.row.get("Look-alike warning") else { continue };
        let text = format!(" {} ", normalize(w));
        for o in entries.iter().filter(|o| o.id != e.id && o.sheet == e.sheet && o.workbook == e.workbook) {
            if crate::knowledge::safety::lookalike_ignored(&e.name, &o.name) {
                continue;
            }
            if keys_for(&o.name).iter().any(|k| text.contains(&format!(" {k} "))) {
                let dup = out.iter().any(|(a, b)| (a.id == e.id && b.id == o.id) || (a.id == o.id && b.id == e.id));
                if !dup {
                    out.push((e, o));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- link check

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LinkReport {
    pub entries: i64,
    pub links: i64,
    /// Links whose either end is missing or deleted. Must be zero.
    pub broken: Vec<String>,
    pub mentions: i64,
}

/// Every link must resolve at both ends. Because a link is one row read from
/// both sides, resolving both ends is what makes it two-way.
pub fn link_check(conn: &Connection) -> Result<LinkReport, DbError> {
    let mut rep = LinkReport {
        entries: conn.query_row("SELECT count(*) FROM catalog_item WHERE deleted = 0", [], |r| r.get(0))?,
        links: conn.query_row("SELECT count(*) FROM link WHERE deleted = 0", [], |r| r.get(0))?,
        mentions: conn.query_row("SELECT count(*) FROM catalog_mention", [], |r| r.get(0))?,
        ..Default::default()
    };
    let mut stmt = conn.prepare("SELECT id, from_type, from_id, link_type, to_type, to_id FROM link WHERE deleted = 0")?;
    let links: Vec<(String, String, String, String, String, String)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
    for (id, ft, fid, lt, tt, tid) in links {
        for (ty, eid) in [(&ft, &fid), (&tt, &tid)] {
            if !crate::links::exists(conn, ty, eid)? {
                rep.broken.push(format!("link {id} ({lt}): {ty} {eid} is missing"));
            }
        }
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;

    fn fresh() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        (dir, conn)
    }

    #[test]
    fn the_seed_workbooks_are_embedded() {
        let cat = embedded();
        assert!(cat.rows.len() > 1000, "expected the full catalog, got {} rows", cat.rows.len());
        assert!(cat.rows.iter().any(|r| r.sheet == "2b Herbal Remedies"));
        assert!(cat.rows.iter().all(|r| r.sheet != "Dropdown options"));
    }

    #[test]
    fn every_seed_row_maps_to_a_category() {
        let e = entries(&embedded().rows).unwrap();
        assert_eq!(e.len(), embedded().rows.len());
        let ids: std::collections::HashSet<_> = e.iter().map(|x| &x.id).collect();
        assert_eq!(ids.len(), e.len(), "entry ids must be unique");
    }

    #[test]
    fn all_seed_rows_import_with_zero_broken_links() {
        let (_d, conn) = fresh();
        sync(&conn).unwrap();
        let rep = link_check(&conn).unwrap();
        assert_eq!(rep.entries as usize, embedded().rows.len());
        assert!(rep.links > 0);
        assert!(rep.broken.is_empty(), "broken links: {:#?}", rep.broken);
    }

    #[test]
    fn reimport_updates_instead_of_duplicating() {
        let (_d, conn) = fresh();
        let cat = embedded();
        import(&conn, "a", &cat.rows).unwrap();
        let links: i64 = conn.query_row("SELECT count(*) FROM link", [], |r| r.get(0)).unwrap();
        import(&conn, "b", &cat.rows).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM catalog_item WHERE deleted = 0", [], |r| r.get(0)).unwrap();
        let links2: i64 = conn.query_row("SELECT count(*) FROM link", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, cat.rows.len());
        assert_eq!(links, links2);
        // An entry dropped from the seed is marked deleted, never erased.
        import(&conn, "c", &cat.rows[1..]).unwrap();
        let gone: i64 = conn.query_row("SELECT count(*) FROM catalog_item WHERE deleted = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(gone, 1);
        assert!(link_check(&conn).unwrap().broken.is_empty());
    }

    #[test]
    fn herbal_columns_are_kept() {
        let (_d, conn) = fresh();
        sync(&conn).unwrap();
        let extra: String = conn
            .query_row("SELECT extra FROM catalog_item WHERE sheet = '2b Herbal Remedies' AND name LIKE 'Propolis%'", [], |r| r.get(0))
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&extra).unwrap();
        assert!(v.get("Cautions and interactions").is_some());
        assert!(v.get("Look-alike warning").is_some());
    }

    #[test]
    fn matching_is_conservative() {
        assert_eq!(normalize("Ammo cans & desiccant"), "ammo can and desiccant");
        assert_eq!(normalize("Shotgun shells (birdshot; buckshot)"), "shotgun shell");
        assert_eq!(normalize("Batteries"), "battery");
        assert_eq!(normalize("Glass"), "glass");
    }

    /// Writes docs/seed-link-report.md. Run with `npm run seed:report`.
    #[test]
    #[ignore]
    fn write_seed_report() {
        let (_d, conn) = fresh();
        sync(&conn).unwrap();
        let rep = link_check(&conn).unwrap();
        let mut by_tab: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
        let mut stmt = conn
            .prepare(
                "SELECT c.workbook || ' › ' || c.sheet, c.name, m.relation, m.phrase FROM catalog_mention m
                 JOIN catalog_item c ON c.id = m.catalog_item_id ORDER BY c.workbook, c.sheet, c.name",
            )
            .unwrap();
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap() {
            let (tab, item, rel, phrase) = row.unwrap();
            by_tab.entry(tab).or_default().push((item, rel, phrase));
        }
        let mut md = format!(
            "# Seed catalog link report\n\nGenerated by `npm run seed:report` from the workbooks in `data/seed/`.\n\n\
             - Catalog entries: **{}**\n- Typed links created: **{}**\n- Broken links: **{}**\n\
             - Phrases kept as plain-text mentions (not catalog entries): **{}**\n\n\
             A phrase becomes a link only when it names exactly one catalog entry. The phrases below did not. \
             Most are general ideas (\"Boiling\", \"Rotating every 6 months\") and are fine as text. A phrase that \
             *should* be a link can be fixed by adding the item to the catalog, or by matching its wording to an \
             existing item's name.\n",
            rep.entries, rep.links, rep.broken.len(), rep.mentions
        );
        md.push_str("\n## Links created\n\n| Item | Link | Item |\n| --- | --- | --- |\n");
        let mut ls = conn
            .prepare(
                "SELECT a.name || ' (' || a.sheet || ')', l.link_type, b.name || ' (' || b.sheet || ')' FROM link l
                 JOIN catalog_item a ON a.id = l.from_id JOIN catalog_item b ON b.id = l.to_id
                 WHERE l.origin = 'seed' ORDER BY a.workbook, a.sheet, a.name",
            )
            .unwrap();
        for row in ls.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).unwrap() {
            let (a, t, b) = row.unwrap();
            let label = crate::links::KINDS.iter().find(|k| k.0 == t).map(|k| k.1).unwrap_or("?");
            md.push_str(&format!("| {} | {label} | {} |\n", a.replace('|', "/"), b.replace('|', "/")));
        }
        md.push_str("\n# Phrases kept as text\n");
        for (tab, rows) in by_tab {
            md.push_str(&format!("\n## {tab} ({})\n\n| Item | Column | Phrase |\n| --- | --- | --- |\n", rows.len()));
            for (item, rel, phrase) in rows {
                let col = if rel == "substitute_for" { "Substitutes" } else { "Works with" };
                md.push_str(&format!("| {} | {col} | {} |\n", item.replace('|', "/"), phrase.replace('|', "/")));
            }
        }
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/seed-link-report.md"), md).unwrap();
    }
}
