fn main() {
    // Stamp the build date (UTC, ISO format) into the binary for the About screen.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    println!("cargo:rustc-env=ADJ_BUILD_DATE={y:04}-{m:02}-{d:02}");
    seed_catalog();
    tauri_build::build()
}

/// Seed catalog: read every tab of every workbook in data/seed/ and write
/// OUT_DIR/catalog.json, which src/catalog/ embeds in the app. Re-running the
/// build after replacing a workbook refreshes the catalog (spec: "Refresh").
fn seed_catalog() {
    use calamine::{open_workbook_auto, Data, Reader};
    use serde_json::{json, Map, Value};

    let seed_dir = std::path::Path::new("../data/seed");
    println!("cargo:rerun-if-changed=../data/seed");
    let mut files: Vec<_> = std::fs::read_dir(seed_dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xlsx")));
    files.sort();

    let mut rows = Vec::new();
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let workbook = path.file_stem().unwrap().to_string_lossy().into_owned();
        let mut wb = open_workbook_auto(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        for sheet in wb.sheet_names().to_owned() {
            if sheet == "Dropdown options" {
                continue; // the Sheets app's own helper tab, not catalog data
            }
            let range = wb.worksheet_range(&sheet).unwrap();
            let mut it = range.rows();
            let Some(header) = it.next() else { continue };
            let header: Vec<String> = header.iter().map(|c| c.to_string().trim().to_string()).collect();
            for (i, row) in it.enumerate() {
                let mut cols = Map::new();
                for (h, cell) in header.iter().zip(row) {
                    let v = match cell {
                        Data::Empty => continue,
                        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
                        other => other.to_string().trim().to_string(),
                    };
                    if !h.is_empty() && !v.is_empty() {
                        cols.insert(h.clone(), Value::String(v));
                    }
                }
                if cols.contains_key("Item") {
                    rows.push(json!({ "workbook": workbook, "sheet": sheet, "row": i + 2, "cols": cols }));
                }
            }
        }
    }
    let body = serde_json::to_string(&rows).unwrap();
    // FNV-1a fingerprint: tells an existing database whether the catalog changed.
    let hash = body.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("catalog.json");
    std::fs::write(out, format!("{{\"version\":\"{hash:016x}\",\"rows\":{body}}}")).unwrap();
}

// Howard Hinnant's days-to-civil algorithm, so build.rs needs no date crate.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
