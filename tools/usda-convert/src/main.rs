//! Builds data/reference/usda-foods.tsv from USDA FoodData Central CSV downloads.
//!
//! Usage (from the project folder):
//!   cargo run --release --manifest-path tools/usda-convert/Cargo.toml -- <SR Legacy folder> <Foundation Foods folder> data/reference/usda-foods.tsv
//!
//! Downloads (public domain, CC0): https://fdc.nal.usda.gov/download-datasets
//!   SR Legacy CSV (2018-04, final release) and Foundation Foods CSV.
//!
//! Keeps one row per food: its description and category, the nutrients the
//! app tracks per 100 g (keys match data/reference/category-templates.json),
//! and its household portions with gram weights. Blank means not measured.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// (app key, USDA nutrient ids in order of preference, multiply by)
const NUTRIENTS: &[(&str, &[u32], f64)] = &[
    ("calories", &[1008, 2048, 2047], 1.0),
    ("protein_g", &[1003], 1.0),
    ("total_fat_g", &[1004, 1085], 1.0), // 1085 "Total fat (NLEA)", Foundation only
    ("carbs_g", &[1005, 1050], 1.0), // 1050 "by summation", Foundation only
    ("fiber_g", &[1079, 2033], 1.0), // 2033 "AOAC 2011.25": how newer Foundation foods report it
    ("total_sugars_g", &[2000, 1063], 1.0),
    ("added_sugars_g", &[1235], 1.0),
    ("saturated_fat_g", &[1258], 1.0),
    ("trans_fat_g", &[1257], 1.0),
    ("mono_fat_g", &[1292], 1.0),
    ("poly_fat_g", &[1293], 1.0),
    ("omega3_ala_g", &[1404, 1270], 1.0),
    ("omega3_epa_mg", &[1278, 2023], 1000.0), // grams in the data, milligrams on labels
    ("omega3_dha_mg", &[1272, 2025], 1000.0),
    ("omega6_la_g", &[1316, 1269], 1.0),
    ("cholesterol_mg", &[1253], 1.0),
    ("sodium_mg", &[1093], 1.0),
    ("potassium_mg", &[1092], 1.0),
    ("magnesium_mg", &[1090], 1.0),
    ("calcium_mg", &[1087], 1.0),
    ("vitamin_c_mg", &[1162], 1.0),
    ("zinc_mg", &[1095], 1.0),
    ("thiamin_mg", &[1165], 1.0),
    ("riboflavin_mg", &[1166], 1.0),
    ("niacin_mg", &[1167], 1.0),
    ("pantothenic_acid_mg", &[1170], 1.0),
    ("vitamin_b6_mg", &[1175], 1.0),
    ("biotin_ug", &[1176], 1.0),
    ("folate_food_ug", &[1187], 1.0), // "Folate, food" (natural), not 1177 "Folate, total"
    ("folic_acid_ug", &[1186], 1.0),
    ("vitamin_b12_ug", &[1178], 1.0),
    ("iron_mg", &[1089], 1.0),
    ("vitamin_d_ug", &[1114], 1.0),
    ("phosphorus_mg", &[1091], 1.0),
    ("vitamin_a_ug", &[1106], 1.0), // RAE, as labels and the DRIs use; not IU (1104)
    ("vitamin_e_mg", &[1109], 1.0), // alpha-tocopherol
    ("selenium_ug", &[1103], 1.0),
    ("choline_mg", &[1180], 1.0),
    ("vitamin_k_ug", &[1185], 1.0), // phylloquinone (K1)
    ("copper_ug", &[1098], 1000.0), // mg in the data; the DRI table is in mcg
    ("manganese_mg", &[1101], 1.0),
    ("iodine_ug", &[1100], 1.0),     // Foundation only, few foods
    ("molybdenum_ug", &[1102], 1.0), // Foundation only, few foods
    ("fluoride_mg", &[1099], 0.001), // mcg in the data; the DRI table is in mg
];
// Chromium and chloride have DRIs but neither USDA set measures them: label values only.

fn find(dir: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            if let Ok(f) = find(&p, name) {
                return Ok(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Ok(p);
        }
    }
    Err(format!("{name} not found under {}", dir.display()).into())
}

fn reader(p: &Path) -> Result<csv::Reader<File>, Box<dyn Error>> {
    Ok(csv::ReaderBuilder::new().flexible(true).from_path(p)?)
}

struct Food {
    source: &'static str,
    description: String,
    category: String,
    values: HashMap<u32, f64>,
    portions: Vec<(String, f64)>,
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r', '|'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn load(dir: &Path, source: &'static str, only_ids_from: Option<&str>, foods: &mut BTreeMap<u64, Food>) -> Result<(), Box<dyn Error>> {
    let mut cats = HashMap::new();
    for r in reader(&find(dir, "food_category.csv")?)?.records() {
        let r = r?;
        cats.insert(r[0].to_string(), r[2].to_string());
    }
    let keep: Option<HashSet<u64>> = match only_ids_from {
        Some(f) => Some(reader(&find(dir, f)?)?.records().filter_map(|r| r.ok()?.get(0)?.parse().ok()).collect()),
        None => None,
    };
    let mut units = HashMap::new();
    for r in reader(&find(dir, "measure_unit.csv")?)?.records() {
        let r = r?;
        units.insert(r[0].to_string(), r[1].to_string());
    }
    let mut n = 0;
    for r in reader(&find(dir, "food.csv")?)?.records() {
        let r = r?;
        let Ok(id) = r[0].parse::<u64>() else { continue };
        if keep.as_ref().is_some_and(|k| !k.contains(&id)) {
            continue;
        }
        let category = cats.get(&r[3]).cloned().unwrap_or_default();
        foods.insert(id, Food { source, description: clean(&r[2]), category, values: HashMap::new(), portions: vec![] });
        n += 1;
    }
    let wanted: HashSet<u32> = NUTRIENTS.iter().flat_map(|(_, ids, _)| ids.iter().copied()).collect();
    for r in reader(&find(dir, "food_nutrient.csv")?)?.records() {
        let r = r?;
        let (Ok(id), Ok(nid), Ok(amount)) = (r[1].parse::<u64>(), r[2].parse::<u32>(), r[3].parse::<f64>()) else { continue };
        if !wanted.contains(&nid) {
            continue;
        }
        if let Some(f) = foods.get_mut(&id) {
            f.values.insert(nid, amount);
        }
    }
    for r in reader(&find(dir, "food_portion.csv")?)?.records() {
        let r = r?;
        let Ok(id) = r[1].parse::<u64>() else { continue };
        let Some(f) = foods.get_mut(&id) else { continue };
        let Ok(grams) = r[7].parse::<f64>() else { continue };
        if !(grams > 0.0) {
            continue;
        }
        let amount = r[3].trim();
        let unit = units.get(&r[4]).filter(|u| u.as_str() != "undetermined").cloned().unwrap_or_default();
        let label = clean(&[amount, unit.as_str(), r[5].trim(), r[6].trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "));
        if !label.is_empty() && !f.portions.iter().any(|(l, _)| *l == label) {
            f.portions.push((label, grams));
        }
    }
    eprintln!("{source}: {n} foods");
    Ok(())
}

fn fmt(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        return Err("usage: usda-convert <SR Legacy folder> <Foundation Foods folder> <output.tsv>".into());
    }
    let mut foods = BTreeMap::new();
    load(Path::new(&args[1]), "SR Legacy", None, &mut foods)?;
    load(Path::new(&args[2]), "Foundation", Some("foundation_food.csv"), &mut foods)?;

    let mut out = BufWriter::new(File::create(&args[3])?);
    writeln!(out, "# USDA FoodData Central reference foods, per 100 g of food.")?;
    writeln!(out, "# Source: U.S. Department of Agriculture, Agricultural Research Service, FoodData Central")?;
    writeln!(out, "# (https://fdc.nal.usda.gov), SR Legacy (April 2018) and Foundation Foods (April 2026). Public domain (CC0 1.0).")?;
    writeln!(out, "# Built by tools/usda-convert. Blank = not measured. EPA and DHA are in mg; portions are 'label=grams' joined by '|'.")?;
    write!(out, "fdc_id\tsource\tdescription\tcategory")?;
    for (k, _, _) in NUTRIENTS {
        write!(out, "\t{k}")?;
    }
    writeln!(out, "\tportions")?;
    let mut rows = 0;
    for (id, f) in &foods {
        write!(out, "{id}\t{}\t{}\t{}", f.source, f.description, clean(&f.category))?;
        for (_, ids, mult) in NUTRIENTS {
            let v = ids.iter().find_map(|i| f.values.get(i)).map(|v| fmt(v * mult)).unwrap_or_default();
            write!(out, "\t{v}")?;
        }
        let portions: Vec<String> = f.portions.iter().map(|(l, g)| format!("{}={}", l.replace('=', " "), fmt(*g))).collect();
        writeln!(out, "\t{}", portions.join("|"))?;
        rows += 1;
    }
    eprintln!("wrote {rows} foods to {}", args[3]);
    Ok(())
}
