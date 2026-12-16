//! Category templates: each category's subcategories and fields, as data.
//!
//! The template file (data/reference/category-templates.json) is compiled in.
//! On unlock, `sync` writes it into `subcategory` and `field_def` if this
//! version has not been applied yet. Field ids derive from category,
//! subcategory and key, so re-syncing updates fields instead of duplicating
//! them, and a field removed from the file is marked deleted (product values
//! stored under its key are kept).

use crate::db::{self, DbError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const JSON: &str = include_str!("../../../data/reference/category-templates.json");
const NS: uuid::Uuid = uuid::uuid!("0b6f4f0e-6a3c-4d9a-9b41-3f2a7d5e8c10");
/// Must match the namespace catalog/ uses for subcategories, so both name the same row.
const SUB_NS: uuid::Uuid = uuid::uuid!("6d2f1c84-9a0e-4b7e-bf55-0c3a9e41d2a7");

#[derive(Deserialize)]
struct File {
    revision: u32,
    groups: HashMap<String, Vec<FieldSpec>>,
    collapsed_sections: Vec<String>,
    /// Category code -> (catalog subcategory -> template subcategory).
    #[serde(default)]
    catalog_subcategories: HashMap<String, HashMap<String, String>>,
    categories: Vec<CategorySpec>,
}

#[derive(Deserialize)]
struct CategorySpec {
    code: i64,
    subcategories: Vec<String>,
    fields: Vec<FieldSpec>,
}

#[derive(Deserialize, Clone)]
struct FieldSpec {
    key: Option<String>,
    label: Option<String>,
    kind: Option<String>,
    unit: Option<String>,
    options: Option<Vec<String>>,
    help: Option<String>,
    section: Option<String>,
    sub: Option<Vec<String>>,
    #[serde(rename = "use")]
    use_group: Option<String>,
}

/// The template subcategory a catalog subcategory maps to, if the template file names one.
pub fn map_catalog_subcategory(code: i64, catalog_name: &str) -> Option<String> {
    static MAP: std::sync::OnceLock<HashMap<String, HashMap<String, String>>> = std::sync::OnceLock::new();
    let map = MAP.get_or_init(|| serde_json::from_str::<File>(JSON).map(|f| f.catalog_subcategories).unwrap_or_default());
    map.get(&code.to_string())?.get(catalog_name).cloned()
}

pub fn subcategory_id(code: i64, name: &str) -> String {
    uuid::Uuid::new_v5(&SUB_NS, format!("sub/{code}/{name}").as_bytes()).to_string()
}

fn version() -> String {
    let h = JSON.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

/// One row to write: (category code, subcategory name or None, field).
struct Row {
    code: i64,
    sub: Option<String>,
    f: FieldSpec,
    sort: i64,
}

fn expand(file: &File) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for c in &file.categories {
        let mut sort = 0;
        // A key the category places itself (e.g. sodium in the food label's
        // Nutrition Facts) is skipped when a shared group brings it in again.
        let own: std::collections::HashSet<&str> = c.fields.iter().filter_map(|f| f.key.as_deref()).collect();
        for f in &c.fields {
            let list: Vec<FieldSpec> = match &f.use_group {
                Some(g) => file
                    .groups
                    .get(g)
                    .ok_or_else(|| format!("category {}: unknown group \"{g}\"", c.code))?
                    .iter()
                    .filter(|gf| !gf.key.as_deref().is_some_and(|k| own.contains(k)))
                    .map(|gf| FieldSpec { sub: f.sub.clone(), ..gf.clone() })
                    .collect(),
                None => vec![f.clone()],
            };
            for f in list {
                let key = f.key.as_deref().ok_or_else(|| format!("category {}: a field has no key", c.code))?;
                let kind = f.kind.as_deref().unwrap_or("text");
                if !["text", "number", "integer", "date", "choice", "yesno", "rating"].contains(&kind) {
                    return Err(format!("{key}: unknown kind \"{kind}\""));
                }
                if kind == "choice" && f.options.as_ref().is_none_or(|o| o.is_empty()) {
                    return Err(format!("{key}: a choice field needs options"));
                }
                sort += 1;
                match &f.sub {
                    None => rows.push(Row { code: c.code, sub: None, f: f.clone(), sort }),
                    Some(subs) => {
                        for s in subs {
                            if !c.subcategories.contains(s) {
                                return Err(format!("{key}: \"{s}\" is not a subcategory of category {}", c.code));
                            }
                            rows.push(Row { code: c.code, sub: Some(s.clone()), f: f.clone(), sort });
                        }
                    }
                }
            }
        }
    }
    Ok(rows)
}

pub fn sync(conn: &Connection) -> Result<(), DbError> {
    let v = version();
    let have: Option<String> =
        conn.query_row("SELECT value FROM app_meta WHERE key = 'templates_version'", [], |r| r.get(0)).optional()?;
    if have.as_deref() == Some(v.as_str()) {
        return Ok(());
    }
    let file: File = serde_json::from_str(JSON).map_err(|e| DbError::Sql(rusqlite::Error::InvalidParameterName(e.to_string())))?;
    let rows = expand(&file).map_err(|e| DbError::Sql(rusqlite::Error::InvalidParameterName(e)))?;
    let now = db::now_iso();
    let tx = db::Atomic::begin(conn)?;
    let cat_id = |code: i64| -> Result<String, rusqlite::Error> { tx.query_row("SELECT id FROM category WHERE code = ?1", [code], |r| r.get(0)) };

    for c in &file.categories {
        let cid = cat_id(c.code)?;
        for (i, s) in c.subcategories.iter().enumerate() {
            tx.execute(
                "INSERT INTO subcategory (id, category_id, name, sort, source, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, 'template', ?5, ?5)
                 ON CONFLICT(id) DO UPDATE SET source = 'template', sort = excluded.sort, deleted = 0, modified_at = excluded.modified_at",
                params![subcategory_id(c.code, s), cid, s, i as i64, now],
            )?;
        }
    }
    tx.execute("UPDATE field_def SET deleted = 1, modified_at = ?1 WHERE deleted = 0", [&now])?;
    for r in &rows {
        let key = r.f.key.as_deref().unwrap();
        let sub_id = r.sub.as_deref().map(|s| subcategory_id(r.code, s));
        let id = uuid::Uuid::new_v5(&NS, format!("field/{}/{}/{key}", r.code, r.sub.as_deref().unwrap_or("")).as_bytes()).to_string();
        let collapsed = r.f.section.as_ref().is_some_and(|s| file.collapsed_sections.contains(s));
        tx.execute(
            "INSERT INTO field_def (id, category_id, subcategory_id, key, label, kind, unit, options, help, sort, section, collapsed, created_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)
             ON CONFLICT(id) DO UPDATE SET label=excluded.label, kind=excluded.kind, unit=excluded.unit, options=excluded.options,
               help=excluded.help, sort=excluded.sort, section=excluded.section, collapsed=excluded.collapsed,
               modified_at=excluded.modified_at, deleted=0",
            params![
                id, cat_id(r.code)?, sub_id, key, r.f.label.as_deref().unwrap_or(key), r.f.kind.as_deref().unwrap_or("text"),
                r.f.unit, r.f.options.as_ref().map(|o| serde_json::to_string(o).unwrap()), r.f.help, r.sort, r.f.section,
                collapsed as i64, now
            ],
        )?;
    }
    tx.execute(
        "INSERT INTO app_meta (key, value) VALUES ('templates_version', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&v],
    )?;
    db::log_change(&tx, "templates", None, "imported", &format!("Category templates applied (revision {}, {} fields)", file.revision, rows.len()))?;
    tx.commit()?;
    Ok(())
}

// ------------------------------------------------------------------ reading

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub unit: Option<String>,
    pub options: Option<Vec<String>>,
    pub help: Option<String>,
    pub section: Option<String>,
    pub collapsed: bool,
}

/// The fields for a category, or for one of its subcategories (category-wide
/// fields plus that subcategory's own), in form order.
pub fn fields_for(conn: &Connection, category_id: &str, subcategory_id: Option<&str>) -> Result<Vec<FieldDef>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT key, label, kind, unit, options, help, section, collapsed FROM field_def
         WHERE deleted = 0 AND category_id = ?1 AND (subcategory_id IS NULL OR subcategory_id = ?2)
         ORDER BY sort, subcategory_id IS NOT NULL",
    )?;
    let rows = stmt
        .query_map(params![category_id, subcategory_id], |r| {
            let opts: Option<String> = r.get(4)?;
            Ok(FieldDef {
                key: r.get(0)?,
                label: r.get(1)?,
                kind: r.get(2)?,
                unit: r.get(3)?,
                options: opts.and_then(|o| serde_json::from_str(&o).ok()),
                help: r.get(5)?,
                section: r.get(6)?,
                collapsed: r.get::<_, i64>(7)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    // A key can appear both category-wide and per subcategory; keep the first.
    let mut seen = std::collections::HashSet::new();
    Ok(rows.into_iter().filter(|f| seen.insert(f.key.clone())).collect())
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
    fn the_template_file_is_valid_and_covers_all_nine_categories() {
        let file: File = serde_json::from_str(JSON).unwrap();
        let rows = expand(&file).unwrap();
        for code in 1..=9 {
            assert!(rows.iter().any(|r| r.code == code), "category {code} has no fields");
        }
    }

    #[test]
    fn subcategory_forms_get_their_own_fields() {
        let (_d, c) = fresh();
        sync(&c).unwrap();
        let food: String = c.query_row("SELECT id FROM category WHERE code = 1", [], |r| r.get(0)).unwrap();
        let canned = subcategory_id(1, "Canned");
        let water = subcategory_id(1, "Water");
        let f = fields_for(&c, &food, Some(&canned)).unwrap();
        assert!(f.iter().any(|x| x.key == "calories"));
        let micro = f.iter().find(|x| x.key == "folic_acid_ug").unwrap();
        assert!(micro.collapsed, "micronutrients start collapsed");
        let w = fields_for(&c, &food, Some(&water)).unwrap();
        assert!(w.iter().any(|x| x.key == "filled_gal"));
        assert!(!w.iter().any(|x| x.key == "calories"));
    }

    #[test]
    fn micronutrient_keys_match_the_dri_table() {
        let file: File = serde_json::from_str(JSON).unwrap();
        let dri = crate::profile::dri::table();
        for f in &file.groups["micros"] {
            let k = f.key.as_deref().unwrap();
            if k.starts_with("folate_") || k == "folic_acid_ug" {
                continue; // stored as two parts, scored together as folate (DFE)
            }
            assert!(dri.columns.iter().any(|c| c == k), "{k} is not a DRI column");
        }
    }

    #[test]
    fn catalog_subcategories_map_onto_real_template_subcategories() {
        let file: File = serde_json::from_str(JSON).unwrap();
        for (code, map) in &file.catalog_subcategories {
            let cat = file.categories.iter().find(|c| c.code.to_string() == *code).expect("category");
            for (from, to) in map {
                assert!(cat.subcategories.contains(to), "category {code}: {from} -> {to} is not a template subcategory");
            }
        }
    }

    /// The reported bug: a catalog food (Canned beans, catalog subcategory
    /// "Legumes") showed no nutrition fields. Now it lands in a template
    /// subcategory that has them.
    #[test]
    fn catalog_foods_get_the_nutrition_fields() {
        let (_d, c) = fresh();
        crate::catalog::sync(&c).unwrap();
        sync(&c).unwrap();
        let (cat, sub, extra): (String, Option<String>, String) = c
            .query_row("SELECT category_id, subcategory_id, extra FROM catalog_item WHERE name LIKE 'Canned beans%' AND deleted = 0", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        let f = fields_for(&c, &cat, sub.as_deref()).unwrap();
        assert!(f.iter().any(|x| x.key == "calories"), "no nutrition fields for Canned beans");
        assert!(extra.contains("\"Group\""), "the catalog's own subcategory is kept as the group");
    }

    /// Food fields follow a U.S. Nutrition Facts label top to bottom, and the
    /// shared micronutrient group doesn't repeat the label's minerals.
    #[test]
    fn food_nutrition_follows_the_label() {
        let (_d, c) = fresh();
        sync(&c).unwrap();
        let food: String = c.query_row("SELECT id FROM category WHERE code = 1", [], |r| r.get(0)).unwrap();
        let f = fields_for(&c, &food, Some(&subcategory_id(1, "Canned"))).unwrap();
        let label: Vec<&str> = f.iter().filter(|x| x.section.as_deref() == Some("Nutrition Facts")).map(|x| x.key.as_str()).collect();
        assert_eq!(
            label,
            [
                "servings_per_container", "serving_size_measure", "serving_size_g", "calories", "total_fat_g", "saturated_fat_g", "trans_fat_g", "poly_fat_g",
                "mono_fat_g", "cholesterol_mg", "sodium_mg", "carbs_g", "fiber_g", "total_sugars_g", "added_sugars_g", "protein_g",
                "vitamin_d_ug", "calcium_mg", "iron_mg", "potassium_mg"
            ]
        );
        assert!(f.iter().filter(|x| x.key == "sodium_mg").count() == 1);
        assert!(f.iter().any(|x| x.key == "magnesium_mg" && x.collapsed), "the rest of the micronutrients stay, collapsed");
        // Supplements still get the full micronutrient group.
        let med: String = c.query_row("SELECT id FROM category WHERE code = 2", [], |r| r.get(0)).unwrap();
        let s = fields_for(&c, &med, Some(&subcategory_id(2, "Supplements"))).unwrap();
        assert!(s.iter().any(|x| x.key == "sodium_mg" && x.section.as_deref() == Some("Micronutrients: electrolytes")));
    }

    #[test]
    fn resync_is_idempotent() {
        let (_d, c) = fresh();
        sync(&c).unwrap();
        let n1: i64 = c.query_row("SELECT count(*) FROM field_def WHERE deleted = 0", [], |r| r.get(0)).unwrap();
        c.execute("DELETE FROM app_meta WHERE key = 'templates_version'", []).unwrap();
        sync(&c).unwrap();
        let n2: i64 = c.query_row("SELECT count(*) FROM field_def WHERE deleted = 0", [], |r| r.get(0)).unwrap();
        assert_eq!(n1, n2);
    }
}
