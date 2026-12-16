//! Build-time tool: fills data/photos/ with openly licensed photos for every
//! plant and fungus in data/reference/plants.json (spec: Photo library).
//!
//! Source: iNaturalist (api.inaturalist.org): first the taxon's curated
//! photos, then, if those are not openly licensed, photos from research-grade
//! observations (identity agreed by the community), most-voted first. Each
//! photo carries its own license and attribution. Only CC0, CC BY and
//! CC BY-SA are kept; "all rights reserved" and non-commercial licenses are
//! skipped. Each photo is re-encoded as WebP (quality 72, at most 800 px on
//! the long side) and recorded in data/photos/manifest.json with its license,
//! photographer and source page, for on-screen credit.
//!
//! Usage (from the project folder):
//!   cargo run --release --manifest-path tools/photo-fetch/Cargo.toml -- [max per item, default 4]
//!
//! Re-running keeps photos already downloaded. It asks iNaturalist at most
//! about one request a second, as their API guidelines ask.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

const UA: &str = "AdjuvandumBuildTool/0.1 (offline household preparedness app; photo library build)";
const KEEP: &[&str] = &["cc0", "cc-by", "cc-by-sa"];
const MAX_SIDE: u32 = 1024;

fn get_json(agent: &ureq::Agent, url: &str) -> Result<Value, String> {
    std::thread::sleep(Duration::from_millis(1100));
    agent.get(url).call().map_err(|e| format!("{url}: {e}"))?.into_json::<Value>().map_err(|e| e.to_string())
}

fn get_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    std::thread::sleep(Duration::from_millis(600));
    let mut buf = Vec::new();
    agent.get(url).call().map_err(|e| format!("{url}: {e}"))?.into_reader().read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

use std::io::Read;

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// The iNaturalist taxon whose name is exactly `sci` (species or genus).
fn taxon_id(agent: &ureq::Agent, sci: &str) -> Result<Option<i64>, String> {
    let url = format!("https://api.inaturalist.org/v1/taxa?q={}&per_page=10", sci.replace(' ', "%20").replace('×', "%C3%97"));
    let v = get_json(agent, &url)?;
    let want = sci.to_lowercase().replace("× ", "× ").replace(" x ", " × ");
    for t in v["results"].as_array().cloned().unwrap_or_default() {
        let name = t["name"].as_str().unwrap_or("").to_lowercase();
        if name == want || name.replace('×', "x") == want.replace('×', "x") {
            return Ok(t["id"].as_i64());
        }
    }
    Ok(None)
}

fn encode_webp(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > MAX_SIDE { img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3) } else { img };
    let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
    let enc = webp::Encoder::from_image(&rgb).map_err(|e| e.to_string())?;
    Ok(enc.encode(72.0).to_vec())
}

fn main() {
    let max: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4);
    let root = Path::new(".");
    let plants: Value = serde_json::from_str(&std::fs::read_to_string(root.join("data/reference/plants.json")).expect("run from the project folder"))
        .expect("plants.json");
    let out_dir = root.join("data/photos");
    std::fs::create_dir_all(&out_dir).unwrap();
    let manifest_path = out_dir.join("manifest.json");
    let mut existing: BTreeMap<String, Value> = BTreeMap::new();
    if let Ok(t) = std::fs::read_to_string(&manifest_path) {
        if let Ok(v) = serde_json::from_str::<Value>(&t) {
            for p in v["photos"].as_array().cloned().unwrap_or_default() {
                if out_dir.join(p["file"].as_str().unwrap_or("")).exists() {
                    existing.insert(p["file"].as_str().unwrap().to_string(), p);
                }
            }
        }
    }
    let agent = ureq::AgentBuilder::new().user_agent(UA).timeout(Duration::from_secs(60)).build();
    let mut photos: Vec<Value> = existing.values().cloned().collect();
    let mut missing: Vec<String> = vec![];
    let items = plants["items"].as_object().unwrap();
    for (item, info) in items {
        if info["kind"] == "other" {
            continue;
        }
        let have = photos.iter().filter(|p| p["item"] == *item).count();
        if have >= max {
            continue;
        }
        let mut got = have;
        for sci in info["sci"].as_array().cloned().unwrap_or_default() {
            let sci = sci.as_str().unwrap();
            if got >= max {
                break;
            }
            let id = match taxon_id(&agent, sci) {
                Ok(Some(id)) => id,
                Ok(None) => {
                    missing.push(format!("{item}: no iNaturalist taxon named {sci}"));
                    continue;
                }
                Err(e) => {
                    missing.push(format!("{item}: {e}"));
                    continue;
                }
            };
            let t = match get_json(&agent, &format!("https://api.inaturalist.org/v1/taxa/{id}")) {
                Ok(t) => t,
                Err(e) => {
                    missing.push(format!("{item}: {e}"));
                    continue;
                }
            };
            // Split the taxon's photos between its scientific names, so a group gets each species.
            let per_name = max.div_ceil(info["sci"].as_array().map(|a| a.len()).unwrap_or(1)).max(1);
            let mut from_this = 0;
            let mut candidates: Vec<Value> =
                t["results"][0]["taxon_photos"].as_array().cloned().unwrap_or_default().into_iter().map(|tp| tp["photo"].clone()).collect();
            let open = candidates.iter().filter(|p| KEEP.contains(&p["license_code"].as_str().unwrap_or("").to_lowercase().as_str())).count();
            if open < per_name {
                let url = format!(
                    "https://api.inaturalist.org/v1/observations?taxon_id={id}&quality_grade=research&photo_license=cc0,cc-by,cc-by-sa&photos=true&order_by=votes&per_page=12"
                );
                if let Ok(obs) = get_json(&agent, &url) {
                    for o in obs["results"].as_array().cloned().unwrap_or_default() {
                        if let Some(ph) = o["photos"].as_array().and_then(|a| a.first()) {
                            candidates.push(ph.clone());
                        }
                    }
                }
            }
            for p in &candidates {
                if got >= max || from_this >= per_name {
                    break;
                }
                let license = p["license_code"].as_str().unwrap_or("").to_lowercase();
                if !KEEP.contains(&license.as_str()) {
                    continue;
                }
                let pid = p["id"].as_i64().unwrap_or(0);
                let file = format!("{}-{pid}.webp", slug(item));
                if existing.contains_key(&file) {
                    continue;
                }
                let url = p["url"].as_str().unwrap_or("").replace("/square.", "/large.").replace("/medium.", "/large.");
                let bytes = match get_bytes(&agent, &url).and_then(|b| encode_webp(&b)) {
                    Ok(b) => b,
                    Err(e) => {
                        missing.push(format!("{item}: photo {pid}: {e}"));
                        continue;
                    }
                };
                std::fs::write(out_dir.join(&file), &bytes).unwrap();
                println!("{item}: {file} ({} KB, {license})", bytes.len() / 1024);
                photos.push(json!({
                    "file": file,
                    "item": item,
                    "species": t["results"][0]["name"],
                    "common": t["results"][0]["preferred_common_name"],
                    "license": license,
                    "attribution": p["attribution"],
                    "source": format!("https://www.inaturalist.org/photos/{pid}"),
                    "via": "iNaturalist"
                }));
                got += 1;
                from_this += 1;
            }
        }
        if got == 0 {
            missing.push(format!("{item}: no openly licensed photo found"));
        }
    }
    photos.sort_by(|a, b| (a["item"].as_str(), a["file"].as_str()).cmp(&(b["item"].as_str(), b["file"].as_str())));
    let total: u64 = photos.iter().filter_map(|p| std::fs::metadata(out_dir.join(p["file"].as_str().unwrap())).ok()).map(|m| m.len()).sum();
    let manifest = json!({
        "about": "Generated by npm run fetch:photos (tools/photo-fetch). Do not edit by hand. Licenses: CC0, CC BY, CC BY-SA only.",
        "photos": photos,
        "missing": missing,
    });
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    println!("\n{} photos, {:.1} MB. {} items with gaps:", manifest["photos"].as_array().unwrap().len(), total as f64 / 1e6, missing.len());
    for m in &missing {
        println!("  {m}");
    }
}
