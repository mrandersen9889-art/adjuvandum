//! The Library by Maslow level and trade (author, 2026-12-07: the Ordinis crosswalk, "let the knowledge
//! base be built accordingly for each respective app"). The same file Doce Me reads,
//! data/manuals/library-index.json, written by scripts/library-index.mjs from the manifest and the
//! skills catalog. Books stay shelved by the order of knowledge; this is a second way in, by need.

use serde::{Deserialize, Serialize};

pub const INDEX: &str = include_str!("../../../data/manuals/library-index.json");

#[derive(Deserialize)]
struct Index {
    maslow: Vec<Level>,
    trades: Vec<TradeIn>,
    books: Vec<BookIn>,
}
#[derive(Deserialize)]
struct Level {
    tier: i64,
    name: String,
}
#[derive(Deserialize)]
struct TradeIn {
    name: String,
    tier: i64,
}
#[derive(Deserialize)]
struct BookIn {
    key: String,
    title: String,
    trades: Vec<String>,
    level: Option<i64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NeedBook {
    /// The guide's id in the Library (seed_id of its key).
    pub id: String,
    pub title: String,
    /// This trade is at the book's own (most basic) level; otherwise it is listed here as well.
    pub home: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NeedTrade {
    pub name: String,
    pub books: Vec<NeedBook>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NeedLevel {
    pub tier: i64,
    pub name: String,
    pub trades: Vec<NeedTrade>,
}

fn index() -> Index {
    serde_json::from_str(INDEX).expect("data/manuals/library-index.json")
}

/// Maslow level › trade › book, most basic level first; trades in the skills catalog's order.
pub fn by_need() -> Vec<NeedLevel> {
    let ix = index();
    ix.maslow
        .iter()
        .map(|l| NeedLevel {
            tier: l.tier,
            name: l.name.clone(),
            trades: ix
                .trades
                .iter()
                .filter(|t| t.tier == l.tier)
                .filter_map(|t| {
                    let mut books: Vec<NeedBook> = ix
                        .books
                        .iter()
                        .filter(|b| b.trades.iter().any(|x| x.eq_ignore_ascii_case(&t.name)))
                        .map(|b| NeedBook { id: super::seed_id(&b.key), title: b.title.clone(), home: b.level == Some(l.tier) })
                        .collect();
                    books.sort_by(|a, b| a.title.cmp(&b.title));
                    (!books.is_empty()).then(|| NeedTrade { name: t.name.clone(), books })
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The index is the manifest's books and the skills catalog's trades, no more and no fewer
    /// (if this fails, run node scripts/library-index.mjs).
    #[test]
    fn the_index_matches_the_manifest_and_the_skills_catalog() {
        let ix = index();
        let keys: std::collections::BTreeSet<String> = ix.books.iter().map(|b| b.key.clone()).collect();
        let refs = super::super::seed_refs();
        let want: std::collections::BTreeSet<String> = refs.keys().filter(|k| k.starts_with("manual-")).cloned().collect();
        assert_eq!(keys.len(), ix.books.len(), "one entry per book");
        assert_eq!(keys, want, "run node scripts/library-index.mjs");
        let lib = crate::library::library();
        for t in &ix.trades {
            assert!(lib.entries.iter().any(|e| e.family == t.name), "{} is not a trade in skills.json", t.name);
        }
        let levels = by_need();
        assert_eq!(levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Physiological", "Safety", "Belonging", "Esteem", "Self-actualization"]);
        let water = levels[0].trades.iter().find(|t| t.name == "Water").expect("Water is physiological");
        assert!(water.books.iter().all(|b| b.home));
    }
}
