//! A kit checked against its purpose (bug-out part B; docs/bugout-design.md: "content
//! follows from definition and purpose"). Each item serves a function, from its category;
//! each kind of kit needs certain functions, from the Ready.gov kit lists [design sources
//! 1-3]. A gap reads "Go-bag, Jacob: no water", not "missing item 14".

use serde::Serialize;

/// The function an item serves, from its category code and subcategory.
pub fn function_of(code: i64, sub: Option<&str>, name: &str) -> &'static str {
    let n = name.to_lowercase();
    if ["passport", "birth certificate", "deed", "document", "cash", "insurance", "id card", "license"].iter().any(|k| n.contains(k)) {
        return "documents";
    }
    // Growing, catching and trapping food (not food itself): seed, fishing tackle, snares.
    if (code != 1 && code != 2) && ["seed", "fishing", "fish hook", "tackle", "snare", "trap", "trotline", "gill net"].iter().any(|k| n.contains(k)) {
        return "food_production";
    }
    match (code, sub.unwrap_or("")) {
        (1, "Water") | (1, "Filters") => "water",
        (1, _) => "food",
        (2, _) => "medicine",
        (3, "Lighting") | (3, "Power") => "light",
        (3, "Heating and cooling") | (3, "Firewood") | (3, "Fuel") => "warmth",
        (3, "Cooking") => "food",
        (3, "Sanitation") => "hygiene",
        (4, "Books and manuals") => "knowledge",
        (4, "Gardening and food production") => "food_production",
        (4, _) => "tools",
        (5, "Knives and edged tools") => "tools",
        (5, "Protective gear") => "warmth",
        (5, "Home security") => "other",
        (5, _) => "defense",
        (6, _) => "communications",
        (7, "Diapers and wipes") | (7, "Hygiene and skin care") => "hygiene",
        (7, "Feeding gear") => "food",
        (7, "Comfort items") => "morale",
        (7, _) => "warmth",
        (8, "Cleaning and disinfection") | (8, "Paper goods") | (8, "Personal hygiene") | (8, "Laundry") => "hygiene",
        (8, "Kitchen consumables") => "tools",
        (8, _) => "warmth",
        (9, _) => "morale",
        _ => "other",
    }
}

pub const FUNCTIONS: &[(&str, &str)] = &[
    ("water", "Water"),
    ("food", "Food"),
    ("warmth", "Warmth and shelter"),
    ("light", "Light and power"),
    ("communications", "Communications"),
    ("medicine", "First aid and medicine"),
    ("hygiene", "Hygiene and sanitation"),
    ("documents", "Documents and cash"),
    ("tools", "Tools"),
    ("defense", "Defense"),
    ("knowledge", "Knowledge"),
    ("food_production", "Food production"),
    ("morale", "Morale"),
];

pub fn function_label(k: &str) -> &'static str {
    FUNCTIONS.iter().find(|f| f.0 == k).map(|f| f.1).unwrap_or("Other")
}

/// What each kind of kit needs, from its purpose (Ready.gov "Build A Kit", "Car Safety",
/// "Evacuation"; the start-over list from the user's round-2 decisions).
pub fn needs(kind: &str) -> &'static [&'static str] {
    match kind {
        "go_bag" => &["water", "food", "warmth", "light", "communications", "medicine", "hygiene", "documents", "tools"],
        "household" => &["water", "food", "warmth", "light", "communications", "medicine", "hygiene", "tools"],
        "vehicle" => &["water", "food", "warmth", "light", "communications", "medicine", "tools"],
        "get_home" => &["water", "food", "medicine", "warmth", "light"],
        "child" => &["food", "hygiene", "warmth", "morale"],
        "medical" => &["medicine"],
        "documents" => &["documents"],
        "hygiene" => &["hygiene"],
        "shelter_in_place" => &["tools", "communications", "water", "light"],
        "pet" => &["food", "water"],
        "start_over" => &["documents", "water", "warmth", "food_production", "tools", "light", "communications", "defense", "knowledge", "medicine", "hygiene", "morale"],
        _ => &[],
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FunctionCheck {
    pub key: String,
    pub label: String,
    /// The items in the kit that serve it.
    pub have: Vec<String>,
    pub ok: bool,
}

/// The kit's needs, each with what serves it. `items` is (name, function) for each item.
pub fn check(kind: &str, items: &[(String, String)]) -> Vec<FunctionCheck> {
    needs(kind)
        .iter()
        .map(|k| {
            let have: Vec<String> = items.iter().filter(|(_, f)| f == k).map(|(n, _)| n.clone()).collect();
            FunctionCheck { key: k.to_string(), label: function_label(k).into(), ok: !have.is_empty(), have }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_serve_functions_and_kits_name_their_gaps() {
        assert_eq!(function_of(1, Some("Water"), "Water jug"), "water");
        assert_eq!(function_of(1, Some("Canned"), "Beans"), "food");
        assert_eq!(function_of(4, Some("Hand tools"), "Fishing kit"), "food_production");
        assert_eq!(function_of(4, Some("Repair supplies"), "Snare wire"), "food_production");
        assert_eq!(function_of(1, Some("Dry goods"), "Sunflower seeds"), "food", "seeds to eat are food");
        assert_eq!(function_of(3, Some("Lighting"), "Headlamp"), "light");
        assert_eq!(function_of(6, Some("Receivers"), "Crank radio"), "communications");
        assert_eq!(function_of(9, Some("Books"), "Passport copies"), "documents", "documents by name");
        let c = check("go_bag", &[("Water jug".into(), "water".into()), ("Headlamp".into(), "light".into())]);
        assert_eq!(c.len(), 9);
        assert!(c.iter().find(|f| f.key == "water").unwrap().ok);
        let gaps: Vec<&str> = c.iter().filter(|f| !f.ok).map(|f| f.label.as_str()).collect();
        assert!(gaps.contains(&"Food") && gaps.contains(&"Documents and cash"));
        assert_eq!(check("medical", &[]).len(), 1);
    }
}

// ------------------------------------------------------- the start-over list

#[derive(Debug, serde::Deserialize)]
struct StartFile {
    lines: Vec<StartDef>,
}

#[derive(Debug, serde::Deserialize)]
struct StartDef {
    n: i64,
    title: String,
    functions: Vec<String>,
    items: String,
    source: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Have {
    pub name: String,
    /// The kit it's packed in, if any.
    pub kit: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StartLine {
    pub n: i64,
    pub title: String,
    pub recommend: String,
    pub source: String,
    /// What the household has toward it, anywhere in inventory.
    pub have: Vec<Have>,
    /// Something toward it is already packed in a kit.
    pub packed: bool,
}

/// The start-over essentials (data/reference/startover.json), each with what the household
/// already has toward it and whether any of it is packed in a kit.
pub fn start_over(conn: &rusqlite::Connection) -> Result<Vec<StartLine>, crate::inventory::InvError> {
    let defs: StartFile = serde_json::from_str(include_str!("../../../data/reference/startover.json")).expect("data/reference/startover.json");
    let mut stmt = conn.prepare(
        "SELECT COALESCE(p.brand || ' ', '') || p.name, c.code, s.name,
                (SELECT group_concat(DISTINCT lo.name) FROM lot_on_hand h JOIN kit k ON k.location_id = h.location_id AND k.deleted = 0
                   JOIN location lo ON lo.id = k.location_id WHERE h.product_id = p.id AND h.on_hand > 1e-9)
         FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND p.active = 1
           AND (SELECT COALESCE(sum(h.on_hand), 0) FROM lot_on_hand h WHERE h.product_id = p.id) > 1e-9
         ORDER BY 1",
    )?;
    let items: Vec<(String, &'static str, Option<String>)> = stmt
        .query_map([], |r| {
            let name: String = r.get(0)?;
            let f = function_of(r.get(1)?, r.get::<_, Option<String>>(2)?.as_deref(), &name);
            Ok((name, f, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(defs
        .lines
        .into_iter()
        .map(|d| {
            let have: Vec<Have> = items.iter().filter(|(_, f, _)| d.functions.iter().any(|x| x == f)).map(|(n, _, k)| Have { name: n.clone(), kit: k.clone() }).collect();
            StartLine { packed: have.iter().any(|h| h.kit.is_some()), n: d.n, title: d.title, recommend: d.items, source: d.source, have }
        })
        .collect())
}

#[cfg(test)]
mod start_tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::inventory::{create_entry, LotInput, ProductInput};

    #[test]
    fn the_start_over_list_shows_what_the_household_has_toward_each_line() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let p = ProductInput {
            name: "Water filter".into(),
            category_id: "ca000000-0000-4000-8000-000000000001".into(),
            subcategory_id: Some(crate::templates::subcategory_id(1, "Filters")),
            ..Default::default()
        };
        let lot = LotInput { quantity: 1.0, acquired_on: "2026-11-01".into(), date_type: Some("none".into()), ..Default::default() };
        create_entry(&c, &p, Some(&lot), &[]).unwrap();
        let beans = ProductInput {
            name: "Black beans".into(),
            category_id: "ca000000-0000-4000-8000-000000000001".into(),
            subcategory_id: Some(crate::templates::subcategory_id(1, "Canned")),
            ..Default::default()
        };
        create_entry(&c, &beans, Some(&lot), &[]).unwrap();
        let s = start_over(&c).unwrap();
        assert!(s.iter().find(|l| l.title == "Food production").unwrap().have.is_empty(), "canned food is not food production");
        assert_eq!(s.len(), 12);
        let water = s.iter().find(|l| l.title == "Water").unwrap();
        assert_eq!(water.have[0].name, "Water filter");
        assert!(!water.packed, "not in a kit yet");
        assert!(s.iter().find(|l| l.title == "Defense").unwrap().have.is_empty());
    }
}
