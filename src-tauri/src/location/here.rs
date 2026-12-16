//! "Where am I now" (author, 2026-11-24): if the car breaks down and the household
//! is walking, it should know where it is. The place can be given as a postal code
//! (any North American country), a town with its state or province, coordinates
//! read from a phone or GPS (both work with no signal), a U.S. National Grid
//! reference, or a click on the map. The app then says where that is, how far and
//! which way home and each meeting point are, and what towns are in reach on foot.
//!
//! Walking pace: FM 21-18, Foot Marches (Department of the Army, 1 June 1990):
//! foot troops march 4 km an hour on roads by day (2.4 cross-country), 20 to 32 km
//! a day; a normal march day is 8 hours, 32 km. A household is not a trained unit,
//! so it is counted at the low end, 20 km (12.4 miles) a day; with a young child or
//! someone in care setting the pace, half that (the app's estimate, said so).

use super::grid::{from_usng, parse_coords, to_dms, to_usng};
use super::na::{self, normalize};
use super::{nearest_zip, places, zip_place};
use crate::bugout::towns::{self, distance_bearing, zip_point};
use crate::db::{self, now_iso};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const FM_21_18: &str = "FM 21-18, Foot Marches (Department of the Army, 1 June 1990), Figure 3-1 and paragraph 4-20: foot troops march 4 km an hour on roads by day, 20 to 32 km a day; a normal march day is 8 hours.";
/// A day's walk for a household (the low end of FM 21-18's normal day).
pub const DAY_KM: f64 = 20.0;
/// With a young child or someone in care: half (the app's estimate).
pub const SLOW_DAY_KM: f64 = 10.0;
pub const KM_PER_MILE: f64 = 1.609344;

/// A place, however it was given.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    /// "Omaha, Nebraska, United States"; "T0A 0A0 (Abee, Alberta, Canada)"; "41.26270, -96.05350".
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    /// "postal", "town", "coords", "grid" or "map".
    pub kind: String,
    pub country: String,
    /// "US-NE", "CA-AB", "BZ"... when known.
    pub region: Option<String>,
}

fn bad(msg: &str) -> InvError {
    InvError::Invalid(msg.into())
}

fn us_region(state: &str) -> String {
    format!("US-{state}")
}

/// Towns in all of North America matching what was typed: the whole name first,
/// then names starting with it, larger places first; in one region if given.
pub fn find_towns(query: &str, region: Option<&str>) -> Vec<Spot> {
    let q = query.trim().to_lowercase();
    if q.chars().count() < 2 {
        return vec![];
    }
    let region = region.map(str::trim).filter(|r| !r.is_empty());
    // U.S. Census places (every size), then the rest of North America.
    let mut hits: Vec<(u8, i64, Spot)> = vec![];
    for p in places() {
        let r = us_region(&p.state);
        if region.is_some_and(|w| w != r && w != "US") {
            continue;
        }
        let n = p.name.to_lowercase();
        let rank = if n == q { 0 } else if n.starts_with(&q) { 1 } else { continue };
        hits.push((rank, (p.sqmi * 1000.0) as i64, Spot { label: na::label(&p.name, &r, "US"), lat: p.lat, lon: p.lon, kind: "town".into(), country: "US".into(), region: Some(r) }));
    }
    for p in na::places() {
        if region.is_some_and(|w| w != p.region && w != p.country) {
            continue;
        }
        let n = p.name.to_lowercase();
        let rank = if n == q { 0 } else if n.starts_with(&q) { 1 } else { continue };
        hits.push((rank, p.pop, Spot { label: na::label(&p.name, &p.region, &p.country), lat: p.lat, lon: p.lon, kind: "town".into(), country: p.country.clone(), region: Some(p.region.clone()) }));
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.label.cmp(&b.2.label)));
    hits.into_iter().take(10).map(|h| h.2).collect()
}

/// Everything a typed place could be: a grid reference, coordinates, a postal code
/// (in every country that has it), or a town ("Abee" or "Abee, Alberta").
pub fn locate(query: &str, region: Option<&str>) -> Result<Vec<Spot>, InvError> {
    let q = query.trim();
    if q.is_empty() {
        return Err(bad("Type a postal code, a town, coordinates or a grid reference."));
    }
    if let Some((lat, lon)) = from_usng(q) {
        return Ok(vec![Spot { label: format!("Grid {}", q.to_uppercase()), lat, lon, kind: "grid".into(), country: country_at(lat, lon), region: None }]);
    }
    if q.chars().any(|c| c.is_ascii_digit()) {
        if let Some((lat, lon)) = parse_coords(q) {
            return Ok(vec![Spot { label: format!("{lat:.5}, {lon:.5}"), lat, lon, kind: "coords".into(), country: country_at(lat, lon), region: None }]);
        }
        let mut out = vec![];
        let code = normalize(q);
        if code.len() == 5 && code.chars().all(|c| c.is_ascii_digit()) {
            if let Some((lat, lon)) = zip_point(&code) {
                let near = zip_place(&code).map(|z| format!(" ({}, {})", z.town, z.state)).unwrap_or_default();
                out.push(Spot { label: format!("ZIP {code}{near}"), lat, lon, kind: "postal".into(), country: "US".into(), region: None });
            }
        }
        for r in na::postal_lookup(&code) {
            out.push(Spot {
                label: format!("{} ({})", r.code, na::label(&r.place, &r.region, &r.country)),
                lat: r.lat,
                lon: r.lon,
                kind: "postal".into(),
                country: r.country.clone(),
                region: Some(r.region),
            });
        }
        if out.is_empty() {
            return Err(bad("That postal code isn't in the lists. Check it, or type the town instead."));
        }
        return Ok(out);
    }
    // "Town, Region": the part after the comma narrows by region name or code.
    let (town, within) = match q.split_once(',') {
        Some((t, r)) => (t.trim(), Some(r.trim().to_lowercase())),
        None => (q, None),
    };
    let mut hits = find_towns(town, region);
    if let Some(w) = within.filter(|w| !w.is_empty()) {
        hits.retain(|s| s.label.to_lowercase().contains(&w) || s.region.as_deref().is_some_and(|r| r.to_lowercase().ends_with(&w)));
    }
    if hits.is_empty() {
        return Err(bad("No town by that name. Try the first few letters, or choose its state or province on the map."));
    }
    Ok(hits)
}

/// The country a point is in, roughly: the country of the nearest known town.
fn country_at(lat: f64, lon: f64) -> String {
    nearest_town(lat, lon).map(|t| t.country).unwrap_or_else(|| "US".into())
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NearTown {
    pub label: String,
    pub country: String,
    pub miles: f64,
    /// From the town to here: "2.3 miles northwest of Bennington".
    pub direction: String,
}

/// Compass words for a bearing in degrees.
pub fn compass(b: f64) -> &'static str {
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][((b / 45.0).round() as usize) % 8]
}

/// The nearest town to a point, by straight line (the U.S. Census list and the rest of North America).
pub fn nearest_town(lat: f64, lon: f64) -> Option<NearTown> {
    let p = (lat, lon);
    let mut best: Option<(String, String, f64, (f64, f64))> = None;
    let mut consider = |label: &dyn Fn() -> String, country: &str, at: (f64, f64)| {
        if (at.0 - lat).abs() > 1.5 || (at.1 - lon).abs() > 2.5 {
            return;
        }
        let d = distance_bearing(at, p).0;
        if best.as_ref().is_none_or(|b| d < b.2) {
            best = Some((label(), country.to_string(), d, at));
        }
    };
    for t in places() {
        consider(&|| na::label(&t.name, &us_region(&t.state), "US"), "US", (t.lat, t.lon));
    }
    for t in na::places() {
        consider(&|| na::label(&t.name, &t.region, &t.country), &t.country, (t.lat, t.lon));
    }
    best.map(|(label, country, d, at)| {
        let short = label.split(',').next().unwrap_or(&label).to_string();
        let b = distance_bearing(at, p).1;
        NearTown {
            direction: if d < 0.5 { format!("In {short}") } else { format!("{:.1} miles {} of {short}", d, compass(b)) },
            label,
            country,
            miles: (d * 10.0).round() / 10.0,
        }
    })
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Leg {
    pub miles: f64,
    pub km: f64,
    /// "east-northeast" kept simple: one of 8 compass words, from here to there.
    pub direction: String,
    /// Straight-line miles x 1.25: the road estimate used for Towns in reach.
    pub road_miles: f64,
}

pub fn leg(from: (f64, f64), to: (f64, f64)) -> Leg {
    let (d, b) = distance_bearing(from, to);
    Leg { miles: (d * 10.0).round() / 10.0, km: (d * KM_PER_MILE * 10.0).round() / 10.0, direction: compass(b).into(), road_miles: (d * towns::CIRCUITY * 10.0).round() / 10.0 }
}

// ------------------------------------------------------- the current location

const CURRENT: &str = "current_location";
/// The batch's earlier temporary ZIP, read as a current location if no other is set.
const OLD_CURRENT: &str = "current_zip";

#[derive(Serialize, Deserialize)]
struct Saved {
    spot: Spot,
    set_at: String,
}

pub fn current(conn: &Connection) -> Result<Option<(Spot, String)>, InvError> {
    let v: Option<String> = conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [CURRENT], |r| r.get(0)).optional()?;
    if let Some(s) = v.and_then(|v| serde_json::from_str::<Saved>(&v).ok()) {
        return Ok(Some((s.spot, s.set_at)));
    }
    let old: Option<(String, String)> = conn.query_row("SELECT value, modified_at FROM household_setting WHERE key = ?1", [OLD_CURRENT], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(old.and_then(|(z, at)| locate(&z, None).ok().and_then(|v| v.into_iter().next()).map(|s| (s, at))))
}

/// Set (Some) or clear (None) where the household is now.
pub fn set_current(conn: &Connection, spot: Option<&Spot>) -> Result<(), InvError> {
    conn.execute("DELETE FROM household_setting WHERE key IN (?1, ?2)", params![CURRENT, OLD_CURRENT])?;
    match spot {
        Some(s) => {
            if !(-90.0..=90.0).contains(&s.lat) || !(-180.0..=180.0).contains(&s.lon) {
                return Err(bad("That point is not on the map."));
            }
            let v = serde_json::to_string(&Saved { spot: s.clone(), set_at: now_iso() }).expect("json");
            conn.execute("INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)", params![CURRENT, v, now_iso()])?;
            db::log_change(conn, "settings", None, "updated", &format!("Where we are now: {}", s.label))?;
        }
        None => db::log_change(conn, "settings", None, "updated", "Where we are now: back home")?,
    }
    Ok(())
}

/// Home as a place: the home ZIP or postal code.
pub fn home(conn: &Connection) -> Result<Option<Spot>, InvError> {
    let Some(code) = towns::home_zip(conn)? else { return Ok(None) };
    Ok(locate(&code, None).ok().and_then(|v| v.into_iter().next()).map(|mut s| {
        s.kind = "home".into();
        s
    }))
}

/// The home postal code: a U.S. ZIP or any North American postal code.
pub fn set_home(conn: &Connection, code: &str) -> Result<(), InvError> {
    let code = normalize(code);
    let found = locate(&code, None)?;
    if !found.iter().any(|s| s.kind == "postal") {
        return Err(bad("Enter a ZIP or postal code from the lists, or find it from the town."));
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('home_zip', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![code, now_iso()],
    )?;
    db::log_change(conn, "settings", None, "updated", "Home ZIP or postal code set")?;
    Ok(())
}

// ------------------------------------------------------------ on foot

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub km_per_day: f64,
    pub miles_per_day: f64,
    /// Who sets the pace, in words.
    pub set_by: String,
    pub basis: String,
}

pub fn pace(conn: &Connection, today: &str) -> Result<Pace, InvError> {
    let t = parse_date(today)?;
    let slow: Vec<String> = conn
        .prepare("SELECT name, birth_date, needs_care FROM person WHERE deleted = 0 AND circle_id = ?1 ORDER BY name")?
        .query_map([HOUSEHOLD], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)? == 1)))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|(_, b, care)| *care || b.as_deref().and_then(|b| parse_date(b).ok()).is_some_and(|b| crate::profile::age_years(b, t) < 10))
        .map(|(n, _, _)| n)
        .collect();
    let km = if slow.is_empty() { DAY_KM } else { SLOW_DAY_KM };
    Ok(Pace {
        km_per_day: km,
        miles_per_day: (km / KM_PER_MILE * 10.0).round() / 10.0,
        set_by: if slow.is_empty() {
            "The adults' pace: the low end of a normal march day.".into()
        } else {
            format!("{} set the pace: half a day's march (the app's estimate).", slow.join(", "))
        },
        basis: FM_21_18.into(),
    })
}

// ------------------------------------------------------------ where am I

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeetingLeg {
    pub which: String,
    pub text: String,
    /// The place the text was read as, when it could be.
    pub found: Option<String>,
    pub leg: Option<Leg>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WhereNow {
    /// Where the household is: the current location if set, else home.
    pub here: Option<Spot>,
    /// A current location is set (not home).
    pub away: bool,
    pub since: Option<String>,
    pub home: Option<Spot>,
    pub nearest: Option<NearTown>,
    /// The nearest ZIP or postal code, and its distance.
    pub postal: Option<(String, f64)>,
    pub decimal: Option<String>,
    pub dms: Option<String>,
    pub usng: Option<String>,
    pub to_home: Option<Leg>,
    pub meeting: Vec<MeetingLeg>,
    pub pace: Pace,
    /// Outside the U.S., distances also show in kilometers.
    pub metric_too: bool,
}

pub fn where_now(conn: &Connection, today: &str) -> Result<WhereNow, InvError> {
    let cur = current(conn)?;
    let home = home(conn)?;
    let (here, away, since) = match (&cur, &home) {
        (Some((s, at)), _) => (Some(s.clone()), true, Some(at.chars().take(10).collect())),
        (None, Some(h)) => (Some(h.clone()), false, None),
        _ => (None, false, None),
    };
    let p = here.as_ref().map(|s| (s.lat, s.lon));
    let nearest = p.and_then(|(lat, lon)| nearest_town(lat, lon));
    // In the U.S. the Census ZIP list answers; the rest of North America's codes are read only when needed.
    let in_us = nearest.as_ref().is_some_and(|n| n.country == "US");
    let postal = p.and_then(|(lat, lon)| {
        let us = Some(nearest_zip((lat, lon))).filter(|z| !z.0.is_empty() && z.1 < 30.0);
        let other = if in_us { None } else { na::nearest_postal(lat, lon).map(|(r, d)| (r.code, d)) };
        match (us, other) {
            (Some(u), Some(o)) => Some(if u.1 <= o.1 { u } else { o }),
            (u, o) => u.or(o),
        }
        .map(|(c, d)| (c, (d * 10.0).round() / 10.0))
    });
    let plans = crate::emergency::plans(conn, today)?;
    let mut meeting = vec![];
    for (which, text) in [
        ("Near home", plans.iter().find_map(|p| p.input.meet_near.clone().filter(|s| !s.trim().is_empty()))),
        ("Outside the neighborhood", plans.iter().find_map(|p| p.input.meet_far.clone().filter(|s| !s.trim().is_empty()))),
        ("Out of region", plans.iter().find_map(|p| p.input.destination.clone().filter(|s| !s.trim().is_empty()))),
    ] {
        let Some(text) = text else { continue };
        let found = locate(&text, None).ok().and_then(|v| v.into_iter().next());
        meeting.push(MeetingLeg {
            which: which.into(),
            text: text.clone(),
            leg: match (p, &found) {
                (Some(a), Some(f)) => Some(leg(a, (f.lat, f.lon))),
                _ => None,
            },
            found: found.map(|f| f.label),
        });
    }
    Ok(WhereNow {
        nearest,
        postal,
        decimal: p.map(|(lat, lon)| format!("{lat:.5}, {lon:.5}")),
        dms: p.map(|(lat, lon)| to_dms(lat, lon)),
        usng: p.and_then(|(lat, lon)| to_usng(lat, lon)),
        to_home: match (away, &home, p) {
            (true, Some(h), Some(a)) => Some(leg(a, (h.lat, h.lon))),
            _ => None,
        },
        metric_too: here.as_ref().is_some_and(|s| s.country != "US"),
        meeting,
        pace: pace(conn, today)?,
        here,
        away,
        since,
        home,
    })
}

/// Towns in reach on foot from where the household is: one day's walk and three.
pub fn on_foot(conn: &Connection, today: &str, days: f64) -> Result<towns::Reach, InvError> {
    let w = where_now(conn, today)?;
    let here = w.here.ok_or_else(|| bad("Set where you are first, or the home ZIP or postal code."))?;
    towns::in_reach_from((here.lat, here.lon), &here.label, w.pace.miles_per_day * days)
}

/// A point (a map click, a reading): labeled by its nearest town.
pub fn spot_at(lat: f64, lon: f64, kind: &str) -> Spot {
    let near = nearest_town(lat, lon);
    Spot {
        label: match &near {
            Some(n) => format!("{lat:.5}, {lon:.5} ({})", n.direction),
            None => format!("{lat:.5}, {lon:.5}"),
        },
        lat,
        lon,
        kind: kind.into(),
        country: near.map(|n| n.country).unwrap_or_else(|| "US".into()),
        region: None,
    }
}

/// The nearest ZIP or postal code to a point, for a town picked outside the U.S.
pub fn postal_near(lat: f64, lon: f64) -> Option<String> {
    let us = Some(nearest_zip((lat, lon))).filter(|z| !z.0.is_empty() && z.1 < 15.0);
    us.map(|z| z.0).or_else(|| na::nearest_postal(lat, lon).map(|(r, _)| r.code))
}
