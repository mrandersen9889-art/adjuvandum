//! Newer public data: finding the newest release, refusing a changed layout, and
//! building the new table with SR Legacy kept. No network here: the zip is made in memory.

use super::*;
use std::io::Write;

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, text) in files {
            z.start_file(format!("FoodData_Central_foundation_food_csv_2026-10-29/{name}"), o).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

const FOOD: &str = "\"fdc_id\",\"data_type\",\"description\",\"food_category_id\",\"publication_date\"\n\"900001\",\"foundation_food\",\"Beans, test, dry\",\"16\",\"2026-10-29\"\n\"900002\",\"sample_food\",\"not a foundation food\",\"16\",\"2026-10-29\"\n";
const NUTR: &str = "\"id\",\"fdc_id\",\"nutrient_id\",\"amount\"\n\"1\",\"900001\",\"1008\",\"340\"\n\"2\",\"900001\",\"1003\",\"21.5\"\n\"3\",\"900001\",\"1098\",\"0.8\"\n";
const CAT: &str = "\"id\",\"code\",\"description\"\n\"16\",\"1600\",\"Legumes and Legume Products\"\n";
const PORTION: &str = "\"id\",\"fdc_id\",\"seq_num\",\"amount\",\"measure_unit_id\",\"portion_description\",\"modifier\",\"gram_weight\"\n\"1\",\"900001\",\"1\",\"1\",\"1000\",\"\",\"\",\"184\"\n";
const UNIT: &str = "\"id\",\"name\"\n\"1000\",\"cup\"\n";
const FF: &str = "\"fdc_id\",\"NDB_number\",\"footnote\"\n\"900001\",\"\",\"\"\n";

fn good() -> Vec<(&'static str, &'static str)> {
    vec![("food.csv", FOOD), ("food_nutrient.csv", NUTR), ("food_category.csv", CAT), ("food_portion.csv", PORTION), ("measure_unit.csv", UNIT), ("foundation_food.csv", FF)]
}

#[test]
fn finds_the_newest_release_on_the_page() {
    let page = r#"<a href="/x/FoodData_Central_foundation_food_csv_2025-12-18.zip">x</a> foundation_food_csv_2026-10-29.zip foundation_food_csv_2026-04-30.zip foundation_food_csv_bad"#;
    assert_eq!(newest_release(page).as_deref(), Some("2026-10-29"));
    assert_eq!(newest_release("nothing here"), None);
}

#[test]
fn builds_rows_in_the_tables_layout() {
    let f = files(&zip_of(&good())).unwrap();
    assert!(layout_problems(&f).is_empty());
    let lines = foundation_lines(&f);
    assert_eq!(lines.len(), 1, "only foundation foods are kept");
    let l = &lines[&900001];
    assert!(l.starts_with("900001\tFoundation\tBeans, test, dry\tLegumes and Legume Products\t340\t21.5\t"));
    assert!(l.contains("\t800\t"), "copper mg becomes mcg: {l}");
    assert!(l.ends_with("\t1 cup=184"));
}

#[test]
fn a_changed_layout_is_named_and_refused() {
    let moved = "\"fdc_id\",\"nutrient\",\"value\",\"amount\"\n";
    let mut fs = good();
    fs[1] = ("food_nutrient.csv", moved);
    fs.retain(|(n, _)| *n != "measure_unit.csv");
    let p = layout_problems(&files(&zip_of(&fs)).unwrap());
    assert!(p.iter().any(|x| x.contains("measure_unit.csv is missing")), "{p:?}");
    assert!(p.iter().any(|x| x.contains("food_nutrient.csv") && x.contains("nutrient_id")), "{p:?}");
    assert!(files(b"not a zip").is_err());
}

#[test]
fn new_table_keeps_sr_legacy_and_replaces_foundation() {
    let f = files(&zip_of(&good())).unwrap();
    let text = build_table(usda::built_in_text(), "2026-10-29", &foundation_lines(&f));
    assert_eq!(usda::release_of(&text).as_deref(), Some("2026-10-29"));
    assert_eq!(usda::header_of(&text), usda::header_of(usda::built_in_text()));
    let new = usda::parse(&text);
    let old = usda::parse(usda::built_in_text());
    let sr = |t: &Table| t.foods.iter().filter(|x| x.source == "SR Legacy").count();
    assert_eq!(sr(&new), sr(&old));
    assert_eq!(new.foods.iter().filter(|x| x.source == "Foundation").count(), 1);
    let beans = new.foods.iter().find(|x| x.fdc_id == 900001).unwrap();
    assert_eq!(beans.values[0], Some(340.0));
}

#[test]
fn compare_reports_how_household_items_move() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
    crate::templates::sync(&conn).unwrap();
    let old = usda::parse(usda::built_in_text());
    let food = old.foods.iter().find(|x| x.source == "Foundation" && x.values[0].is_some()).unwrap();
    conn.execute(
        "INSERT INTO product (id, category_id, name, attributes, created_at, modified_at)
         VALUES ('p1', (SELECT id FROM category LIMIT 1), 'Pantry beans', json_object('reference_fdc_id', ?1, 'serving_size_g', 100), '2026-12-02', '2026-12-02')",
        [food.fdc_id as i64],
    )
    .unwrap();
    // The same table: nothing moves.
    let (a, r, c, items) = compare(&conn, &old, &usda::parse(usda::built_in_text())).unwrap();
    assert_eq!((a, r, c, items.len()), (0, 0, 0, 0));
    // A table without that food: the item's estimate goes away, and is reported.
    let gone: String = usda::built_in_text().lines().filter(|l| !l.starts_with(&format!("{}\t", food.fdc_id))).collect::<Vec<_>>().join("\n");
    let (_, removed, _, items) = compare(&conn, &old, &usda::parse(&gone)).unwrap();
    assert_eq!(removed, 1);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].product, "Pantry beans");
    assert!(items[0].before.is_some() && items[0].after.is_none());
}

#[test]
fn radio_diff_names_what_came_and_went() {
    let b = vec![("noaa".to_string(), "NOAA 162.4: Omaha".to_string()), ("fm".to_string(), "FM 89.7: KIOS".to_string())];
    let a = vec![("noaa".to_string(), "NOAA 162.4: Omaha".to_string()), ("fm".to_string(), "FM 90.7: KVNO".to_string())];
    let d = radio_diff(&b, &a);
    assert_eq!(d.added, vec!["FM 90.7: KVNO"]);
    assert_eq!(d.removed, vec!["FM 89.7: KIOS"]);
}

/// Against USDA itself (network): run by hand with `cargo test --lib updates -- --ignored --nocapture`.
/// 1. The newest release: converts, or its layout problems are named.
/// 2. The release built into the app converts to exactly the rows that ship with it, so the
///    app's own conversion matches tools/usda-convert.
#[test]
#[ignore]
fn live_usda_release_converts() {
    let f = fetch_usda(usda::BUILT_IN_RELEASE).unwrap();
    let newest = f.newest.clone().expect("the page lists releases");
    eprintln!("newest on USDA's page: {newest}");
    if let Some(zip) = &f.zip {
        let files = files(zip).unwrap();
        let p = layout_problems(&files);
        if p.is_empty() {
            eprintln!("{newest}: {} foundation foods", foundation_lines(&files).len());
        } else {
            eprintln!("{newest} would be refused, old data kept: {p:?}");
        }
    }
    let zip = fetch_bytes(&usda_zip_url(usda::BUILT_IN_RELEASE), 64 * 1024 * 1024).unwrap();
    let files = files(&zip).unwrap();
    assert!(layout_problems(&files).is_empty(), "{:?}", layout_problems(&files));
    let ours = foundation_lines(&files);
    let shipped: BTreeMap<u64, String> = usda::built_in_text()
        .lines()
        .filter(|l| l.split('\t').nth(1) == Some("Foundation"))
        .map(|l| (l.split('\t').next().unwrap().parse().unwrap(), l.to_string()))
        .collect();
    assert_eq!(ours.len(), shipped.len());
    let differ: Vec<_> = ours.iter().filter(|(k, v)| shipped.get(k) != Some(v)).map(|(k, _)| k).take(5).collect();
    assert!(differ.is_empty(), "rows differ from the shipped table: {differ:?}");
    eprintln!("{}: {} foundation rows, identical to the shipped table", usda::BUILT_IN_RELEASE, ours.len());
}
