//! Inventory › Radio (author, 2026-11-30): the frequencies around home, and which of them our own
//! radios can hear or talk on.
//!
//! ```text
//!  built in ─────► the channel plans that are the same everywhere (FCC rules; NOAA; the
//!                  international marine and aviation emergency channels; ham calling frequencies)
//!  "Download" ───► pressed by the household, never on its own (the one exception to "fully offline"):
//!     NOAA Weather Radio transmitters near home, and the home state's counties with their SAME codes
//!         (weather.gov/source/nwr/JS/CCL.js, U.S. government, public domain)
//!     airports within 50 miles and their frequencies (OurAirports, public domain)
//!     AM and FM broadcast stations near home, and the strongest AM stations that carry far at night
//!         (FCC AM and FM Query, licensed stations; U.S. government, public; author, 2026-11-30)
//!  the household marks the stations its state's Emergency Alert System plan names (Local Primary,
//!  State Primary, a Primary Entry Point): kept across downloads, by call sign
//!  our entries ──► ham repeaters and local nets the household knows (the repeater directories
//!                  may not be copied)
//!  our radios ───► what each hears and talks on ─► every frequency marked: hear / talk / neither
//! ```

use crate::db::{new_id, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::io::Read as _;

fn bad(m: &str) -> InvError {
    InvError::Invalid(m.into())
}

pub const NOAA_URL: &str = "https://www.weather.gov/source/nwr/JS/CCL.js";
pub const AIRPORTS_URL: &str = "https://davidmegginson.github.io/ourairports-data/airports.csv";
pub const AIRPORT_FREQS_URL: &str = "https://davidmegginson.github.io/ourairports-data/airport-frequencies.csv";
/// NOAA: reception "typically extends in about a 40 mile radius from the transmitter"; a little more
/// is kept, since a high antenna or a strong transmitter reaches further.
pub const NOAA_MILES: f64 = 75.0;
pub const AIRPORT_MILES: f64 = 50.0;
/// FCC AM and FM Query, every licensed station in the country, as text (filtered here to what is near).
pub const FM_URL: &str = "https://transition.fcc.gov/fcc-bin/fmq?state=&call=&arn=&city=&freq=0.0&fre2=107.9&serv=FM&vac=3&status=3&list=4&size=9";
pub const AM_URL: &str = "https://transition.fcc.gov/fcc-bin/amq?state=&call=&arn=&city=&freq=530&fre2=1700&type=3&list=4&size=9";
/// FM reaches about 30 to 60 miles; a little more is kept for a good antenna.
pub const FM_MILES: f64 = 65.0;
/// AM by day: the stations near home.
pub const AM_MILES: f64 = 100.0;
/// AM at night: the strongest (Class A, the clear channels) carry hundreds of miles by skywave.
pub const AM_NIGHT_MILES: f64 = 600.0;
/// What the household may mark a station as, from its state's EAS plan.
pub const EAS_ROLES: &[(&str, &str)] = &[
    ("PEP", "Primary Entry Point: carries national alerts first, with backup power"),
    ("SP", "State Primary: carries the state's alerts"),
    ("LP-1", "Local Primary 1: the station the others in this area listen to for alerts"),
    ("LP-2", "Local Primary 2: the backup to LP-1"),
    ("OURS", "The station this household listens to first"),
];

/// The services a frequency belongs to, and what a radio can be said to hear or talk on.
pub const SERVICES: &[(&str, &str, &str)] = &[
    ("noaa", "NOAA Weather Radio", "Weather and hazard alerts, 24 hours. Receive only."),
    ("frs", "FRS", "Family Radio Service: no license, short range handhelds."),
    ("gmrs", "GMRS", "General Mobile Radio Service: an FCC license (no test) covers the family; repeaters reach further."),
    ("murs", "MURS", "Multi-Use Radio Service: no license, 2 watts, VHF: carries better outdoors than FRS."),
    ("cb", "CB", "Citizens Band: no license, 27 MHz, highway and long range in good conditions."),
    ("ham_vhf_uhf", "Ham 2 m / 70 cm", "Amateur radio, VHF and UHF: needs an FCC amateur license (Technician or higher) to talk."),
    ("ham_hf", "Ham HF", "Amateur radio, shortwave bands: hundreds to thousands of miles. General license or higher for most of it."),
    ("marine", "Marine VHF", "Boats and the Coast Guard."),
    ("aviation", "Aviation", "Airports and aircraft (AM). Listen only unless licensed."),
    ("am", "AM broadcast", "News and Emergency Alert System alerts on any AM radio. Receive only. At night the strongest AM stations carry hundreds of miles."),
    ("fm", "FM broadcast", "Local news and Emergency Alert System alerts. Receive only; about 30 to 60 miles."),
    ("shortwave", "Shortwave and time", "Time signals and international broadcasts. Receive only."),
];

/// (service, channel, MHz, what it is for)
pub const PLANS: &[(&str, &str, f64, &str)] = &[
    // NOAA Weather Radio: the seven channels (the WX numbers most radios use).
    ("noaa", "WX1", 162.550, "Weather radio channel"),
    ("noaa", "WX2", 162.400, "Weather radio channel"),
    ("noaa", "WX3", 162.475, "Weather radio channel"),
    ("noaa", "WX4", 162.425, "Weather radio channel"),
    ("noaa", "WX5", 162.450, "Weather radio channel"),
    ("noaa", "WX6", 162.500, "Weather radio channel"),
    ("noaa", "WX7", 162.525, "Weather radio channel"),
    // FRS and GMRS share 22 channels (FCC Part 95). 8-14 are FRS low power and GMRS 0.5 W.
    ("frs", "1", 462.5625, "Shared with GMRS"),
    ("frs", "2", 462.5875, "Shared with GMRS"),
    ("frs", "3", 462.6125, "Shared with GMRS; often used for neighborhood groups"),
    ("frs", "4", 462.6375, "Shared with GMRS"),
    ("frs", "5", 462.6625, "Shared with GMRS"),
    ("frs", "6", 462.6875, "Shared with GMRS"),
    ("frs", "7", 462.7125, "Shared with GMRS"),
    ("frs", "8", 467.5625, "Low power (0.5 W)"),
    ("frs", "9", 467.5875, "Low power (0.5 W)"),
    ("frs", "10", 467.6125, "Low power (0.5 W)"),
    ("frs", "11", 467.6375, "Low power (0.5 W)"),
    ("frs", "12", 467.6625, "Low power (0.5 W)"),
    ("frs", "13", 467.6875, "Low power (0.5 W)"),
    ("frs", "14", 467.7125, "Low power (0.5 W)"),
    ("frs", "15", 462.5500, "Shared with GMRS"),
    ("frs", "16", 462.5750, "Shared with GMRS"),
    ("frs", "17", 462.6000, "Shared with GMRS"),
    ("frs", "18", 462.6250, "Shared with GMRS"),
    ("frs", "19", 462.6500, "Shared with GMRS"),
    ("frs", "20", 462.6750, "Shared with GMRS; by custom a calling and emergency channel"),
    ("frs", "21", 462.7000, "Shared with GMRS"),
    ("frs", "22", 462.7250, "Shared with GMRS"),
    // GMRS repeaters listen 5 MHz above channels 15-22.
    ("gmrs", "15R in", 467.5500, "Repeater input for channel 15"),
    ("gmrs", "16R in", 467.5750, "Repeater input for channel 16"),
    ("gmrs", "17R in", 467.6000, "Repeater input for channel 17"),
    ("gmrs", "18R in", 467.6250, "Repeater input for channel 18"),
    ("gmrs", "19R in", 467.6500, "Repeater input for channel 19"),
    ("gmrs", "20R in", 467.6750, "Repeater input for channel 20"),
    ("gmrs", "21R in", 467.7000, "Repeater input for channel 21"),
    ("gmrs", "22R in", 467.7250, "Repeater input for channel 22"),
    ("murs", "1", 151.820, "Narrow band"),
    ("murs", "2", 151.880, "Narrow band"),
    ("murs", "3", 151.940, "Narrow band"),
    ("murs", "4", 154.570, "Wide or narrow band (blue dot)"),
    ("murs", "5", 154.600, "Wide or narrow band (green dot)"),
    ("cb", "9", 27.065, "Emergencies and traveler help"),
    ("cb", "19", 27.185, "Highway and truckers"),
    ("cb", "1-40", 26.965, "40 channels, 26.965 to 27.405 MHz; AM, and SSB on 36-40 by custom"),
    ("ham_vhf_uhf", "2 m calling", 146.520, "National FM simplex calling frequency"),
    ("ham_vhf_uhf", "70 cm calling", 446.000, "National FM simplex calling frequency"),
    ("ham_vhf_uhf", "1.25 m calling", 223.500, "National FM simplex calling frequency"),
    ("ham_vhf_uhf", "6 m calling", 52.525, "National FM simplex calling frequency"),
    ("ham_hf", "10 m FM calling", 29.600, "FM simplex calling"),
    ("ham_hf", "40 m band", 7.000, "7.000-7.300 MHz: regional, day and night"),
    ("ham_hf", "80 m band", 3.500, "3.500-4.000 MHz: regional, night; many state emergency nets"),
    ("ham_hf", "20 m band", 14.000, "14.000-14.350 MHz: long distance by day"),
    ("marine", "16", 156.800, "Distress, safety and calling: listen here"),
    ("marine", "9", 156.450, "Boater calling"),
    ("marine", "22A", 157.100, "Coast Guard liaison and safety broadcasts"),
    ("marine", "13", 156.650, "Bridge to bridge, navigation safety"),
    ("marine", "6", 156.300, "Ship-to-ship safety"),
    ("marine", "68", 156.425, "Recreational, non-commercial"),
    ("marine", "70", 156.525, "Digital selective calling only: no voice"),
    ("aviation", "Guard", 121.500, "Aircraft emergency: monitored by air traffic control and many aircraft"),
    ("aviation", "Air to air", 122.750, "Airplanes talking to each other"),
    ("shortwave", "WWV", 10.000, "NIST time and frequency (also 2.5, 5, 15 and 20 MHz): exact time, and a check on what the shortwave bands are reaching"),
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub service: String,
    pub service_label: String,
    pub channel: String,
    pub freq_mhz: f64,
    pub purpose: String,
    pub distance_mi: Option<f64>,
    pub notes: Option<String>,
    /// "plan" (built in), "local" (downloaded) or "ours" (added by the household).
    pub source: String,
    pub custom_id: Option<String>,
    pub can_hear: bool,
    pub can_talk: bool,
    /// A broadcast station marked from the state's EAS plan (LP-1, PEP...), by the household.
    #[serde(default)]
    pub eas: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gear {
    pub id: String,
    pub name: String,
    pub hears: Vec<String>,
    pub talks: Vec<String>,
    pub antenna: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct County {
    pub same: String,
    pub county: String,
    pub transmitters: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RadioView {
    pub home: Option<String>,
    pub downloaded_on: Option<String>,
    pub download_note: Option<String>,
    pub entries: Vec<Entry>,
    pub gear: Vec<Gear>,
    pub counties: Vec<County>,
    pub county: Option<County>,
    pub services: Vec<(String, String, String)>,
}

/// Aviation frequency codes in plain words (author, 2026-11-30: "a lot of acronyms ... translate what
/// those would mean"). From the FAA's and ICAO's usage, as OurAirports lists them.
pub const AVIATION_CODES: &[(&str, &str)] = &[
    ("TWR", "Control tower: takeoffs and landings"),
    ("GND", "Ground control: taxiing on the airport"),
    ("ATIS", "Recorded airport information: weather, runway in use"),
    ("CTAF", "Common traffic frequency: pilots announce themselves where there is no tower"),
    ("UNIC", "UNICOM: the airport's own desk (fuel, services; also traffic calls)"),
    ("UNICOM", "UNICOM: the airport's own desk (fuel, services; also traffic calls)"),
    ("APP", "Approach control: aircraft arriving in the area"),
    ("DEP", "Departure control: aircraft leaving the area"),
    ("A/D", "Approach and departure control"),
    ("ARR", "Arrivals control"),
    ("CNTR", "Air route center: aircraft cruising between cities"),
    ("CTR", "Air route center: aircraft cruising between cities"),
    ("ACC", "Area control center: aircraft cruising between cities"),
    ("CLD", "Clearance delivery: route permission before departure"),
    ("AWOS", "Automated weather report, spoken"),
    ("ASOS", "Automated weather report, spoken"),
    ("AFIS", "Airport flight information (no control)"),
    ("FIS", "Flight information service"),
    ("FSS", "Flight service station: weather briefings and flight plans"),
    ("RCO", "Remote outlet to a flight service station"),
    ("A/G", "Air to ground: a radio operator on the ground"),
    ("A/A", "Air to air: aircraft talking to each other"),
    ("RDO", "Radio station on the ground"),
    ("RADIO", "Radio station on the ground"),
    ("OPS", "Operations: the airport or operator's office"),
    ("PMSV", "Military weather service"),
    ("PTD", "Pilot to dispatcher"),
    ("ATF", "Aerodrome traffic frequency: pilots announce themselves"),
    ("MF", "Mandatory frequency: pilots must announce themselves"),
    ("MISC", "Other"),
    ("INFO", "Information"),
    ("RDR", "Radar"),
    ("GCA", "Ground-controlled approach (radar talk-down)"),
    ("DIR", "Director: radar sequencing of arrivals"),
    ("RMP", "Ramp control: the apron and gates"),
    ("PAL", "Pilot-activated runway lights (clicking the microphone turns them on)"),
    ("ARCAL", "Pilot-activated runway lights (clicking the microphone turns them on)"),
    ("EMR", "Emergency"),
    ("EMERG", "Emergency"),
    ("MULTICOM", "Air to air where there is no airport desk"),
    ("TCA", "Terminal control area"),
    ("POST", "Military command post"),
];

/// "TWR (Tower)" → "Control tower: takeoffs and landings (TWR; Tower)"; "A/D (OMAHA APP/DEP)" →
/// "Approach and departure control (A/D; Omaha approach/departure)".
pub fn plain_aviation(purpose: &str) -> String {
    let (code, desc) = match purpose.split_once(" (") {
        Some((c, d)) => (c.trim(), Some(d.trim_end_matches(')').trim())),
        None => (purpose.trim(), None),
    };
    let meaning = AVIATION_CODES.iter().find(|(k, _)| k.eq_ignore_ascii_case(code)).map(|(_, m)| *m);
    let desc = desc.filter(|d| !d.eq_ignore_ascii_case(code)).map(|d| {
        d.split(' ')
            .map(|w| {
                w.split('/')
                    .map(|part| match part.to_uppercase().as_str() {
                        "APP" => "approach".to_string(),
                        "DEP" => "departure".to_string(),
                        "TWR" => "tower".to_string(),
                        "GND" => "ground".to_string(),
                        "CTAF" => "common traffic".to_string(),
                        "UNICOM" | "UNIC" => "airport desk (UNICOM)".to_string(),
                        "CNTR" | "CTR" => "center".to_string(),
                        _ if part.len() > 3 && part.chars().all(|c| c.is_ascii_uppercase()) => {
                            let mut c = part.to_lowercase().chars().collect::<Vec<_>>();
                            c[0] = c[0].to_ascii_uppercase();
                            c.into_iter().collect()
                        }
                        _ => part.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect::<Vec<_>>()
            .join(" ")
    });
    match (meaning, desc) {
        (Some(m), Some(d)) => format!("{m} ({code}; {d})"),
        (Some(m), None) => format!("{m} ({code})"),
        (None, Some(d)) => format!("{code}: {d}"),
        (None, None) => code.to_string(),
    }
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, InvError> {
    Ok(conn.query_row("SELECT value FROM household_setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), InvError> {
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![key, value, now_iso()],
    )?;
    Ok(())
}

fn label_of(service: &str) -> String {
    SERVICES.iter().find(|s| s.0 == service).map(|s| s.1.to_string()).unwrap_or_else(|| service.to_string())
}

pub fn gear(conn: &Connection) -> Result<Vec<Gear>, InvError> {
    let rows: Vec<(String, String, String, String, Option<String>, Option<String>)> = conn
        .prepare("SELECT id, name, hears, talks, antenna, notes FROM radio_gear WHERE deleted = 0 ORDER BY created_at")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, name, h, t, antenna, notes)| Gear { id, name, hears: serde_json::from_str(&h).unwrap_or_default(), talks: serde_json::from_str(&t).unwrap_or_default(), antenna, notes })
        .collect())
}

pub fn view(conn: &Connection) -> Result<RadioView, InvError> {
    let gear = gear(conn)?;
    let hear = |s: &str| gear.iter().any(|g| g.hears.iter().any(|x| x == s) || g.talks.iter().any(|x| x == s));
    let talk = |s: &str| gear.iter().any(|g| g.talks.iter().any(|x| x == s));
    let mut entries: Vec<Entry> = vec![];
    // Ours first (repeaters and nets), then what is local, then the plans.
    let custom: Vec<(String, String, f64, String, Option<String>)> = conn
        .prepare("SELECT id, service, freq_mhz, label, notes FROM radio_custom WHERE deleted = 0 ORDER BY freq_mhz")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    for (id, service, f, label, notes) in custom {
        entries.push(Entry { service_label: label_of(&service), can_hear: hear(&service), can_talk: talk(&service), service, channel: String::new(), freq_mhz: f, purpose: label, distance_mi: None, notes, source: "ours".into(), custom_id: Some(id), eas: None });
    }
    let eas = eas_marks(conn)?;
    let local: Vec<(String, f64, String, String, Option<f64>, Option<String>)> = conn
        .prepare("SELECT service, freq_mhz, label, purpose, distance_mi, notes FROM radio_station ORDER BY service, distance_mi, freq_mhz")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    for (service, f, label, purpose, d, notes) in local {
        let purpose = if service == "aviation" { plain_aviation(&purpose) } else { purpose };
        let mark = if service == "am" || service == "fm" { eas.get(&label.to_uppercase()).cloned() } else { None };
        entries.push(Entry { service_label: label_of(&service), can_hear: hear(&service), can_talk: talk(&service), service, channel: label, freq_mhz: f, purpose, distance_mi: d, notes, source: "local".into(), custom_id: None, eas: mark });
    }
    for (service, ch, f, purpose) in PLANS {
        entries.push(Entry { service: service.to_string(), service_label: label_of(service), channel: ch.to_string(), freq_mhz: *f, purpose: purpose.to_string(), distance_mi: None, notes: None, source: "plan".into(), custom_id: None, can_hear: hear(service), can_talk: talk(service), eas: None });
    }
    let counties: Vec<County> = conn
        .prepare("SELECT same, county, group_concat(transmitters, '; ') FROM radio_county GROUP BY same, county ORDER BY county")?
        .query_map([], |r| Ok(County { same: r.get(0)?, county: r.get(1)?, transmitters: r.get(2)? }))?
        .collect::<Result<_, _>>()?;
    let chosen = setting(conn, "radio_same")?;
    Ok(RadioView {
        home: crate::location::here::home(conn)?.map(|h| h.label),
        downloaded_on: setting(conn, "radio_downloaded_on")?,
        download_note: setting(conn, "radio_download_note")?,
        county: chosen.and_then(|s| counties.iter().find(|c| c.same == s).cloned()),
        counties,
        entries,
        gear,
        services: SERVICES.iter().map(|(k, l, w)| (k.to_string(), l.to_string(), w.to_string())).collect(),
    })
}

fn clean_services(v: &[String]) -> Result<Vec<String>, InvError> {
    for s in v {
        if !SERVICES.iter().any(|x| x.0 == s) {
            return Err(bad("Unknown radio service."));
        }
    }
    Ok(v.to_vec())
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GearInput {
    pub name: String,
    pub hears: Vec<String>,
    pub talks: Vec<String>,
    pub antenna: Option<String>,
    pub notes: Option<String>,
}

pub fn save_gear(conn: &Connection, id: Option<&str>, g: &GearInput) -> Result<String, InvError> {
    if g.name.trim().is_empty() {
        return Err(bad("Name the radio (\"Baofeng handheld\", \"kitchen weather radio\")."));
    }
    let (h, t) = (serde_json::to_string(&clean_services(&g.hears)?).unwrap(), serde_json::to_string(&clean_services(&g.talks)?).unwrap());
    let clean = |x: &Option<String>| x.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let now = now_iso();
    Ok(match id {
        Some(id) => {
            conn.execute("UPDATE radio_gear SET name=?2, hears=?3, talks=?4, antenna=?5, notes=?6, modified_at=?7 WHERE id=?1", params![id, g.name.trim(), h, t, clean(&g.antenna), clean(&g.notes), now])?;
            id.to_string()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO radio_gear (id, name, hears, talks, antenna, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![id, g.name.trim(), h, t, clean(&g.antenna), clean(&g.notes), now],
            )?;
            id
        }
    })
}

pub fn delete_gear(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE radio_gear SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

pub fn save_custom(conn: &Connection, service: &str, freq: f64, label: &str, notes: Option<&str>) -> Result<String, InvError> {
    clean_services(&[service.to_string()])?;
    if !(freq > 0.0 && freq < 3000.0) {
        return Err(bad("Give the frequency in MHz, for example 146.940."));
    }
    if label.trim().is_empty() {
        return Err(bad("Say what it is (\"County ARES repeater\")."));
    }
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO radio_custom (id, service, freq_mhz, label, notes, created_at, modified_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
        params![id, service, freq, label.trim(), notes.map(str::trim).filter(|n| !n.is_empty()), now],
    )?;
    Ok(id)
}

pub fn delete_custom(conn: &Connection, id: &str) -> Result<(), InvError> {
    conn.execute("UPDATE radio_custom SET deleted = 1, modified_at = ?2 WHERE id = ?1", params![id, now_iso()])?;
    Ok(())
}

pub fn set_county(conn: &Connection, same: &str) -> Result<(), InvError> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM radio_county WHERE same = ?1", [same], |r| r.get(0))?;
    if n == 0 {
        return Err(bad("Choose a county from the list."));
    }
    set_setting(conn, "radio_same", same)
}

// ------------------------------------------------------------ the download (pressed only)

fn miles(a: (f64, f64), b: (f64, f64)) -> f64 {
    crate::location::here::leg(a, b).miles
}

/// NOAA's county coverage list, as weather.gov publishes it: `NAME[i] = "value";` lines.
pub struct NoaaRow {
    pub state: String,
    pub county: String,
    pub same: String,
    pub site: String,
    pub freq: f64,
    pub call: String,
    pub lat: f64,
    pub lon: f64,
    pub power: String,
    pub status: String,
}

pub fn parse_noaa(js: &str) -> Vec<NoaaRow> {
    use std::collections::BTreeMap;
    let mut cols: BTreeMap<usize, BTreeMap<&str, String>> = BTreeMap::new();
    for line in js.lines() {
        let line = line.trim();
        let Some((name, rest)) = line.split_once('[') else { continue };
        let Some((idx, rest)) = rest.split_once("] = ") else { continue };
        let Ok(i) = idx.parse::<usize>() else { continue };
        let v = rest.trim_end_matches(';').trim().trim_matches('"').to_string();
        cols.entry(i).or_default().insert(name, v);
    }
    cols.into_values()
        .filter_map(|c| {
            let g = |k: &str| c.get(k).cloned().unwrap_or_default();
            Some(NoaaRow {
                state: g("ST"),
                county: g("COUNTY"),
                same: g("SAME"),
                site: g("SITENAME"),
                freq: g("FREQ").parse().ok()?,
                call: g("CALLSIGN"),
                lat: g("LAT").parse().ok()?,
                lon: g("LON").parse().ok()?,
                power: g("PWR"),
                status: g("STATUS"),
            })
        })
        .collect()
}

/// One CSV line into fields (quoted fields may hold commas; "" is a quote).
fn csv_fields(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

pub struct Found {
    pub noaa: Vec<(f64, String, String, f64, String)>,
    pub counties: Vec<(String, String, String, String)>,
    pub airports: Vec<(f64, String, String, f64, String)>,
    /// (service "am" or "fm", MHz, call sign, what it is, miles, notes)
    pub broadcast: Vec<(String, f64, String, String, f64, String)>,
}

/// One licensed AM or FM station from the FCC's text lists (pipe-separated; positions are the same for both).
#[derive(Debug, Clone, PartialEq)]
pub struct Broadcast {
    pub call: String,
    /// MHz (AM: kHz ÷ 1000).
    pub mhz: f64,
    pub hours: String,
    pub class: String,
    pub city: String,
    pub state: String,
    pub kw: f64,
    pub lat: f64,
    pub lon: f64,
}

fn dms(deg: &str, min: &str, sec: &str, neg: bool) -> Option<f64> {
    let v = deg.trim().parse::<f64>().ok()? + min.trim().parse::<f64>().ok()? / 60.0 + sec.trim().parse::<f64>().ok()? / 3600.0;
    Some(if neg { -v } else { v })
}

/// The FCC's AM or FM list: licensed stations only.
pub fn parse_fcc(text: &str) -> Vec<Broadcast> {
    let mut out = vec![];
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 27 || f[9].trim() != "LIC" {
            continue;
        }
        let freq = f[2].trim();
        let mhz = if let Some(k) = freq.strip_suffix("kHz") { k.trim().parse::<f64>().ok().map(|k| k / 1000.0) } else { freq.trim_end_matches("MHz").trim().parse::<f64>().ok() };
        let kw = |s: &str| s.trim().trim_end_matches("kW").trim().parse::<f64>().ok();
        let (Some(mhz), Some(lat), Some(lon)) = (mhz, dms(f[20], f[21], f[22], f[19].trim() == "S"), dms(f[24], f[25], f[26], f[23].trim() == "W")) else { continue };
        out.push(Broadcast {
            call: f[1].trim().to_string(),
            mhz,
            hours: f[5].trim().to_string(),
            class: f[7].trim().to_string(),
            city: title(f[10].trim()),
            state: f[11].trim().to_string(),
            kw: kw(f[14]).or_else(|| kw(f[15])).unwrap_or(0.0),
            lat,
            lon,
        });
    }
    out
}

fn title(s: &str) -> String {
    s.split_whitespace().map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

fn kw_words(kw: f64) -> String {
    if kw >= 1.0 { format!("{} kW", crate::community::table::trim_num(kw)) } else { format!("{} watts", (kw * 1000.0).round()) }
}

/// AM and FM stations near home; the clear-channel AM stations that reach far at night. One line a station.
pub fn near_broadcast(home: (f64, f64), am: &str, fm: &str) -> Vec<(String, f64, String, String, f64, String)> {
    let mut out = vec![];
    let mut fm_seen = std::collections::BTreeSet::new();
    for b in parse_fcc(fm) {
        let d = miles(home, (b.lat, b.lon));
        if d <= FM_MILES && fm_seen.insert(b.call.clone()) {
            out.push(("fm".to_string(), b.mhz, b.call.clone(), format!("{}, {}", b.city, b.state), d, format!("{} (class {})", kw_words(b.kw), b.class)));
        }
    }
    // AM: day and night are separate lines at the FCC; one station, its powers together.
    let mut am_by: std::collections::BTreeMap<String, (Broadcast, Vec<(String, f64)>, f64)> = Default::default();
    for b in parse_fcc(am) {
        let d = miles(home, (b.lat, b.lon));
        let far = b.class == "A" && d <= AM_NIGHT_MILES;
        if d > AM_MILES && !far {
            continue;
        }
        let e = am_by.entry(b.call.clone()).or_insert_with(|| (b.clone(), vec![], d));
        let when = match b.hours.as_str() { "DAY" => "day", "NIG" | "NIGHT" => "night", "CH" => "critical hours", _ => "day and night" };
        if !e.1.iter().any(|(w, _)| w == when) {
            e.1.push((when.to_string(), b.kw));
        }
    }
    for (call, (b, powers, d)) in am_by {
        let p = powers.iter().map(|(w, k)| format!("{} {w}", kw_words(*k))).collect::<Vec<_>>().join(", ");
        let reach = if b.class == "A" { "; class A: carries hundreds of miles at night" } else { "" };
        out.push(("am".to_string(), b.mhz, call, format!("{}, {}", b.city, b.state), d, format!("{p} (class {}){reach}", b.class)));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.4.total_cmp(&b.4)));
    out
}

/// The household's marks from its state's EAS plan, by call sign.
pub fn eas_marks(conn: &Connection) -> Result<std::collections::BTreeMap<String, String>, InvError> {
    Ok(setting(conn, "radio_eas")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn mark_eas(conn: &Connection, call: &str, role: Option<&str>) -> Result<(), InvError> {
    let call = call.trim().to_uppercase();
    if call.is_empty() {
        return Err(bad("Which station?"));
    }
    let mut m = eas_marks(conn)?;
    match role.map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) if EAS_ROLES.iter().any(|(k, _)| *k == r) => {
            m.insert(call.clone(), r.to_string());
        }
        Some(r) => return Err(bad(&format!("Unknown EAS role \"{r}\"."))),
        None => {
            m.remove(&call);
        }
    }
    set_setting(conn, "radio_eas", &serde_json::to_string(&m).expect("json"))?;
    crate::db::log_change(conn, "household_setting", None, "saved", &format!("Radio: {call} marked {}", role.unwrap_or("(none)")))?;
    Ok(())
}

/// Keep only what is near home: NOAA transmitters within reach, the home state's counties, and
/// airport frequencies within 50 miles. (Separate from the fetching, so it can be tested offline.)
pub fn near(home: (f64, f64), state: Option<&str>, noaa_js: &str, airports_csv: &str, freqs_csv: &str) -> Found {
    let rows = parse_noaa(noaa_js);
    let mut noaa: Vec<(f64, String, String, f64, String)> = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for r in &rows {
        let d = miles(home, (r.lat, r.lon));
        if d <= NOAA_MILES && seen.insert(r.call.clone()) {
            noaa.push((r.freq, format!("{} {}", r.call, r.site), "Weather and hazard alerts".into(), d, format!("{} watts{}", r.power, if r.status != "NORMAL" { format!("; status: {}", r.status.to_lowercase()) } else { String::new() })));
        }
    }
    let counties = rows
        .iter()
        .filter(|r| state.is_some_and(|s| r.state == s))
        .map(|r| (r.same.clone(), r.county.clone(), r.state.clone(), format!("{} {:.3} ({})", r.call, r.freq, r.site)))
        .collect();
    let mut ids: std::collections::HashMap<String, (String, f64)> = std::collections::HashMap::new();
    for line in airports_csv.lines().skip(1) {
        let f = csv_fields(line);
        if f.len() < 6 || f[2] == "closed" {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (f[4].parse::<f64>(), f[5].parse::<f64>()) else { continue };
        let d = miles(home, (lat, lon));
        if d <= AIRPORT_MILES {
            ids.insert(f[0].clone(), (format!("{} {}", f[1], f[3]), d));
        }
    }
    let mut airports = vec![];
    for line in freqs_csv.lines().skip(1) {
        let f = csv_fields(line);
        if f.len() < 6 {
            continue;
        }
        let Some((name, d)) = ids.get(&f[1]) else { continue };
        let Ok(mhz) = f[5].parse::<f64>() else { continue };
        let what = if f[4].trim().is_empty() { f[3].clone() } else { format!("{} ({})", f[3], f[4]) };
        airports.push((mhz, name.clone(), what, *d, String::new()));
    }
    Found { noaa, counties, airports, broadcast: vec![] }
}

pub fn fetch(url: &str) -> Result<String, InvError> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(60)).user_agent("Adjuvandum (offline preparedness app)").build();
    let mut reader = agent
        .get(url)
        .call()
        .map_err(|e| bad(&format!("Could not download {url}: {e}. Is this computer connected to the internet?")))?
        .into_reader()
        // The airport list is about 13 MB: read it whole, up to 64 MB.
        .take(64 * 1024 * 1024);
    let mut out = String::new();
    std::io::Read::read_to_string(&mut reader, &mut out).map_err(|e| bad(&format!("Could not read {url}: {e}")))?;
    Ok(out)
}

/// Where home is, for the download: (lat, lon, two-letter state).
pub fn home_for_download(conn: &Connection) -> Result<(f64, f64, Option<String>), InvError> {
    let home = crate::location::here::home(conn)?.ok_or_else(|| bad("Set the home ZIP code first (Settings), so the app knows what is near."))?;
    Ok((home.lat, home.lon, home.region.as_deref().and_then(|r| r.strip_prefix("US-")).map(String::from)))
}

/// The files, fetched (no database held meanwhile). Pressed by the household only.
pub struct Downloads {
    pub noaa: String,
    pub airports: String,
    pub freqs: String,
    pub am: String,
    pub fm: String,
}

pub fn fetch_all() -> Result<Downloads, InvError> {
    Ok(Downloads { noaa: fetch(NOAA_URL)?, airports: fetch(AIRPORTS_URL)?, freqs: fetch(AIRPORT_FREQS_URL)?, am: fetch(AM_URL)?, fm: fetch(FM_URL)? })
}


// ------------------------------------------------------------ radio files by stick (author, 2026-12-04)
// A household with no internet: a connected computer saves the five public files to a stick as they
// came (nothing about either household in them), and the offline computer loads them and keeps what
// is near its own home, exactly as a download would.

/// The folder made on the stick, and the five files in it.
pub const STICK_FOLDER: &str = "Adjuvandum radio files";
const STICK_FILES: [&str; 5] = ["noaa-weather-radio.js", "airports.csv", "airport-frequencies.csv", "fcc-am.txt", "fcc-fm.txt"];

impl Downloads {
    fn parts(&self) -> [&String; 5] {
        [&self.noaa, &self.airports, &self.freqs, &self.am, &self.fm]
    }
    pub fn size(&self) -> usize {
        self.parts().iter().map(|s| s.len()).sum()
    }
}

/// Write the five files (and a short read-me) into `<folder>\Adjuvandum radio files`. Returns that folder.
pub fn write_stick(folder: &std::path::Path, d: &Downloads, today: &str) -> Result<std::path::PathBuf, InvError> {
    let dir = folder.join(STICK_FOLDER);
    std::fs::create_dir_all(&dir).map_err(|e| bad(&format!("Could not make {} on the stick: {e}", dir.display())))?;
    for (name, text) in STICK_FILES.iter().zip(d.parts()) {
        std::fs::write(dir.join(name), text).map_err(|e| bad(&format!("Could not write {name} to the stick: {e}")))?;
    }
    let readme = format!(
        "Adjuvandum radio files, downloaded {today}.\r\n\r\n\
         Public lists for the whole United States: NOAA Weather Radio transmitters (weather.gov), licensed AM and FM\r\n\
         stations (FCC), and airport frequencies (OurAirports). Nothing about any household is in them.\r\n\r\n\
         To use them on a computer without internet: open Adjuvandum, go to Inventory > Radio, press\r\n\
         \"Load radio files from a stick\" and choose this stick (or this folder). The app keeps only what is near\r\n\
         that household's home.\r\n"
    );
    std::fs::write(dir.join("read-me.txt"), readme).map_err(|e| bad(&format!("Could not write the read-me to the stick: {e}")))?;
    Ok(dir)
}

/// Read the five files from a folder: the stick itself or its `Adjuvandum radio files` folder.
pub fn read_stick(folder: &std::path::Path) -> Result<Downloads, InvError> {
    let dir = if folder.join(STICK_FOLDER).is_dir() { folder.join(STICK_FOLDER) } else { folder.to_path_buf() };
    let missing: Vec<&str> = STICK_FILES.iter().copied().filter(|f| !dir.join(f).is_file()).collect();
    if !missing.is_empty() {
        return Err(bad(&format!(
            "No radio files found in {}. Missing: {}. On a computer with internet, press \"Save radio files to a stick\" first.",
            dir.display(),
            missing.join(", ")
        )));
    }
    let read = |name: &str| -> Result<String, InvError> {
        let f = std::fs::File::open(dir.join(name)).map_err(|e| bad(&format!("Could not open {name}: {e}")))?;
        let mut out = String::new();
        f.take(64 * 1024 * 1024).read_to_string(&mut out).map_err(|e| bad(&format!("Could not read {name}: {e}")))?;
        Ok(out)
    };
    Ok(Downloads { noaa: read(STICK_FILES[0])?, airports: read(STICK_FILES[1])?, freqs: read(STICK_FILES[2])?, am: read(STICK_FILES[3])?, fm: read(STICK_FILES[4])? })
}
/// Returns the sources that came back empty and kept their old stations.
pub fn store(conn: &Connection, found: &Found, today: &str, downloaded: usize) -> Result<Vec<String>, InvError> {
    store_from(conn, found, today, downloaded, "Downloaded")
}

/// As `store`; `how` begins the note ("Downloaded", or "Loaded from a stick" for radio files by stick).
pub fn store_from(conn: &Connection, found: &Found, today: &str, downloaded: usize, how: &str) -> Result<Vec<String>, InvError> {
    let tx = crate::db::Atomic::begin(conn)?;
    let before = crate::updates::radio_stations(&tx)?;
    // A source that came back empty (down, or its layout changed) keeps what was already
    // here, and the note says so (Phase 10, author 2026-11-24: keep the old data).
    let mut kept = vec![];
    let counts = [
        ("noaa", "weather radio", found.noaa.len()),
        ("aviation", "airport", found.airports.len()),
        ("am", "AM", found.broadcast.iter().filter(|b| b.0 == "am").count()),
        ("fm", "FM", found.broadcast.iter().filter(|b| b.0 == "fm").count()),
    ];
    for (service, words, n) in counts {
        let had = before.iter().filter(|b| b.0 == service).count();
        if n == 0 && had > 0 {
            kept.push(format!("the {had} {words} entries already saved"));
        } else {
            tx.execute("DELETE FROM radio_station WHERE service = ?1", [service])?;
        }
    }
    if !found.counties.is_empty() {
        tx.execute("DELETE FROM radio_county", [])?;
    }
    for (service, list) in [("noaa", &found.noaa), ("aviation", &found.airports)] {
        for (f, label, purpose, d, notes) in list {
            tx.execute(
                "INSERT INTO radio_station (id, service, freq_mhz, label, purpose, distance_mi, notes) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![new_id(), service, f, label, purpose, (d * 10.0).round() / 10.0, (!notes.is_empty()).then_some(notes)],
            )?;
        }
    }
    for (service, f, call, what, d, notes) in &found.broadcast {
        tx.execute(
            "INSERT INTO radio_station (id, service, freq_mhz, label, purpose, distance_mi, notes) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![new_id(), service, f, call, what, (d * 10.0).round() / 10.0, (!notes.is_empty()).then_some(notes)],
        )?;
    }
    for (same, county, state, tx_) in &found.counties {
        tx.execute("INSERT OR IGNORE INTO radio_county (same, county, state, transmitters) VALUES (?1,?2,?3,?4)", params![same, county, state, tx_])?;
    }
    set_setting(&tx, "radio_downloaded_on", today)?;
    let mut note = format!(
        "{how} about {:.0} MB; kept {} weather radio transmitters, {} AM and {} FM stations, and {} airport frequencies near home, and {} counties of the home state.",
        downloaded as f64 / 1e6,
        found.noaa.len(),
        found.broadcast.iter().filter(|b| b.0 == "am").count(),
        found.broadcast.iter().filter(|b| b.0 == "fm").count(),
        found.airports.len(),
        found.counties.len()
    );
    // What changed since the last download (none to report on the first one).
    if !before.is_empty() {
        let d = crate::updates::radio_diff(&before, &crate::updates::radio_stations(&tx)?);
        let list = |v: &[String]| {
            let mut s = v.iter().take(8).cloned().collect::<Vec<_>>().join("; ");
            if v.len() > 8 {
                s.push_str(&format!("; and {} more", v.len() - 8));
            }
            s
        };
        if d.added.is_empty() && d.removed.is_empty() {
            note.push_str(" No stations changed since the last download.");
        }
        if !d.added.is_empty() {
            note.push_str(&format!(" New since last time: {}.", list(&d.added)));
        }
        if !d.removed.is_empty() {
            note.push_str(&format!(" Gone since last time: {}.", list(&d.removed)));
        }
    }
    if !kept.is_empty() {
        note.push_str(&format!(
            " Some sources came back empty (the service may be down, or it changed its layout), so the app kept {}.",
            kept.join(" and ")
        ));
    }
    set_setting(&tx, "radio_download_note", &note)?;
    tx.commit()?;
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JS: &str = r#"var ST = [];
ST[0] = "NE";
COUNTY[0] = "Douglas";
SAME[0] = "031055";
SITENAME[0] = "Omaha";
FREQ[0] = "162.400";
CALLSIGN[0] = "KIH61";
LAT[0] = "41.31";
LON[0] = "-96.03";
PWR[0] = "1000";
STATUS[0] = "NORMAL";
ST[1] = "NE";
COUNTY[1] = "Sarpy";
SAME[1] = "031153";
SITENAME[1] = "Omaha";
FREQ[1] = "162.400";
CALLSIGN[1] = "KIH61";
LAT[1] = "41.31";
LON[1] = "-96.03";
PWR[1] = "1000";
STATUS[1] = "NORMAL";
ST[2] = "AK";
COUNTY[2] = "Far away";
SAME[2] = "002013";
SITENAME[2] = "Cold Bay";
FREQ[2] = "162.425";
CALLSIGN[2] = "KJY87";
LAT[2] = "55.25";
LON[2] = "-162.76";
PWR[2] = "5";
STATUS[2] = "NORMAL";
"#;

    /// Radio files by stick (author, 2026-12-04): what one computer saves, another reads back whole,
    /// from the stick or from the folder itself; a stick without them says what to do.
    #[test]
    fn radio_files_go_by_stick_and_come_back_whole() {
        let stick = tempfile::tempdir().unwrap();
        let d = Downloads { noaa: JS.into(), airports: "a\nb".into(), freqs: "f".into(), am: "am|x|".into(), fm: "fm|y|".into() };
        let dir = write_stick(stick.path(), &d, "2026-12-04").unwrap();
        assert!(dir.join("read-me.txt").is_file());
        for from in [stick.path(), dir.as_path()] {
            let back = read_stick(from).unwrap();
            assert_eq!((back.noaa.as_str(), back.airports.as_str(), back.freqs.as_str(), back.am.as_str(), back.fm.as_str()), (JS, "a\nb", "f", "am|x|", "fm|y|"));
            assert_eq!(back.size(), d.size());
        }
        let empty = tempfile::tempdir().unwrap();
        let e = format!("{:?}", read_stick(empty.path()).err().unwrap());
        assert!(e.contains("Save radio files to a stick"), "{e}");
    }
    const AIRPORTS: &str = "\"id\",\"ident\",\"type\",\"name\",\"latitude_deg\",\"longitude_deg\"\n1,\"KOMA\",\"large_airport\",\"Eppley Airfield, Omaha\",41.3032,-95.8941\n2,\"KDEN\",\"large_airport\",\"Denver\",39.86,-104.67\n3,\"XX\",\"closed\",\"Old strip\",41.26,-96.0\n";
    const FREQS: &str = "\"id\",\"airport_ref\",\"airport_ident\",\"type\",\"description\",\"frequency_mhz\"\n10,1,\"KOMA\",\"TWR\",\"Tower\",118.3\n11,2,\"KDEN\",\"TWR\",,119.5\n12,3,\"XX\",\"CTAF\",,122.9\n";

    /// The real files, fetched live (run by hand: cargo test radio -- --ignored).
    #[test]
    #[ignore]
    fn the_real_downloads_parse_for_omaha() {
        let f = near((41.2565, -95.9345), Some("NE"), &fetch(NOAA_URL).unwrap(), &fetch(AIRPORTS_URL).unwrap(), &fetch(AIRPORT_FREQS_URL).unwrap());
        eprintln!("noaa {:?}", f.noaa.iter().take(6).map(|x| (x.0, x.1.clone(), x.3.round())).collect::<Vec<_>>());
        eprintln!("counties {} e.g. {:?}", f.counties.len(), f.counties.iter().find(|c| c.1 == "Douglas"));
        eprintln!("airports {} e.g. {:?}", f.airports.len(), f.airports.iter().take(4).map(|x| (x.0, x.1.clone(), x.2.clone())).collect::<Vec<_>>());
        assert!(!f.noaa.is_empty() && !f.counties.is_empty() && !f.airports.is_empty());
    }

    #[test]
    fn aviation_codes_are_written_out_in_plain_words() {
        assert_eq!(plain_aviation("TWR (Tower)"), "Control tower: takeoffs and landings (TWR; Tower)");
        assert_eq!(plain_aviation("A/D (OMAHA APP/DEP)"), "Approach and departure control (A/D; Omaha approach/departure)");
        assert_eq!(plain_aviation("CTAF"), "Common traffic frequency: pilots announce themselves where there is no tower (CTAF)");
        assert_eq!(plain_aviation("UNIC (CTAF/UNICOM)"), "UNICOM: the airport's own desk (fuel, services; also traffic calls) (UNIC; common traffic/airport desk (UNICOM))");
        assert_eq!(plain_aviation("XYZ (Something)"), "XYZ: Something");
    }

    #[test]
    fn only_what_is_near_home_is_kept() {
        let f = near((41.2565, -95.9345), Some("NE"), JS, AIRPORTS, FREQS);
        assert_eq!(f.noaa.len(), 1, "one transmitter, listed once, the far one left out");
        assert_eq!(f.noaa[0].0, 162.4);
        assert_eq!(f.noaa[0].1, "KIH61 Omaha");
        assert_eq!(f.counties.len(), 2);
        assert!(f.counties.iter().any(|c| c.0 == "031055" && c.1 == "Douglas"));
        assert_eq!(f.airports.len(), 1, "Denver is too far; the closed strip is left out");
        assert_eq!((f.airports[0].0, f.airports[0].1.as_str(), f.airports[0].2.as_str()), (118.3, "KOMA Eppley Airfield, Omaha", "TWR (Tower)"));
    }

    #[test]
    fn a_source_that_comes_back_empty_keeps_its_old_stations() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
        store(&c, &near((41.2565, -95.9345), Some("NE"), JS, AIRPORTS, FREQS), "2026-11-30", 1_000_000).unwrap();
        // Next time NOAA's file is unreadable: its transmitter stays; airports are the same.
        store(&c, &near((41.2565, -95.9345), Some("NE"), "garbled", AIRPORTS, FREQS), "2026-12-02", 1_000_000).unwrap();
        let v = view(&c).unwrap();
        assert!(v.entries.iter().any(|e| e.source == "local" && e.service == "noaa"));
        let note = v.download_note.unwrap();
        assert!(note.contains("came back empty") && note.contains("1 weather radio"), "{note}");
        assert!(note.contains("No stations changed since the last download"), "{note}");
        assert_eq!(v.county.map(|x| x.county), None);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM radio_county", [], |r| r.get::<_, i64>(0)).unwrap(), 2, "counties kept too");
    }

    #[test]
    fn our_radios_mark_what_we_can_hear_and_talk_on() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
        store(&c, &near((41.2565, -95.9345), Some("NE"), JS, AIRPORTS, FREQS), "2026-11-30", 1_000_000).unwrap();
        save_gear(&c, None, &GearInput { name: "Kitchen weather radio".into(), hears: vec!["noaa".into()], ..Default::default() }).unwrap();
        save_gear(&c, None, &GearInput { name: "GMRS handhelds".into(), talks: vec!["gmrs".into(), "frs".into()], ..Default::default() }).unwrap();
        assert!(save_gear(&c, None, &GearInput { name: "x".into(), hears: vec!["tv".into()], ..Default::default() }).is_err());
        save_custom(&c, "ham_vhf_uhf", 146.94, "County ARES repeater", Some("-0.6 MHz, tone 131.8")).unwrap();
        set_county(&c, "031055").unwrap();
        let v = view(&c).unwrap();
        let w = v.entries.iter().find(|e| e.source == "local" && e.service == "noaa").unwrap();
        assert!(w.can_hear && !w.can_talk);
        let frs = v.entries.iter().find(|e| e.service == "frs" && e.channel == "20").unwrap();
        assert!(frs.can_hear && frs.can_talk, "a radio that talks on a service hears it too");
        let ham = v.entries.iter().find(|e| e.source == "ours").unwrap();
        assert!(!ham.can_hear && ham.purpose == "County ARES repeater");
        assert_eq!(v.county.as_ref().unwrap().county, "Douglas");
        assert!(v.download_note.unwrap().contains("kept 1 weather radio transmitters, 0 AM and 0 FM stations, and 1 airport frequencies"));
        assert!(set_county(&c, "999999").is_err());
    }

    /// Broadcast radio (author, 2026-11-30): real lines from the FCC's AM and FM lists. Licensed only; an
    /// AM station's day and night lines make one entry; Class A AM is kept far away (it carries at night).
    #[test]
    fn am_and_fm_stations_near_home_from_the_fcc_lists() {
        const AM: &str = r#"|WOW         |590   kHz |AM |    |DAY |Daytime             |B  |-  |LIC    |OMAHA                    |NE |US |BL-20101008ACZ         |5.0    kW |           |A       |-       |50313      |N |41 |18 |55.0  |W |95  |59 |53.1  |WALNUT RADIO, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |1403084   |00dcea55dd2b4ecaa7f9c1b6063ebeb7   |a12c301f243f4db18736c1b6063ebeb7   |
|WOW         |590   kHz |AM |    |NIG |Nighttime           |B  |-  |LIC    |OMAHA                    |NE |US |BL-20101008ACZ         |5.0    kW |           |A       |-       |50313      |N |41 |18 |55.0  |W |95  |59 |53.1  |WALNUT RADIO, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |1403084   |00dcea55dd2b4ecaa7f9c1b6063ebeb7   |eff55efa6b6e4d0ba7bfc1b6063ebeb7   |
|WHO         |1040  kHz |AM |    |DAY |Daytime             |A  |-  |LIC    |DES MOINES               |IA |US |BL-20021224ADP         |50.0   kW |           |H       |-       |51331      |N |41 |39 |10.0  |W |93  |21 |1.8   |IHM LICENSES, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |627371    |ca92bd206ece4bbb8925c1b6063ebeb7   |8a86254cb6a44cc888cac1b6063ebeb7   |
|WHO         |1040  kHz |AM |    |NIG |Nighttime           |A  |-  |LIC    |DES MOINES               |IA |US |BL-20021224ADP         |50.0   kW |           |H       |-       |51331      |N |41 |39 |10.0  |W |93  |21 |1.8   |IHM LICENSES, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |627371    |ca92bd206ece4bbb8925c1b6063ebeb7   |10678ba3595c4c5fa41dc1b6063ebeb7   |
|KFAB        |1110  kHz |AM |    |DAY |Daytime             |A  |A  |LIC    |OMAHA                    |NE |US |BL-9555                |50.0   kW |           |H       |-       |26931      |N |41 |7  |11.0  |W |96  |0  |7.1   |IHM LICENSES, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |307438    |41d3d69ade654ad48aa7c1b6063ebeb7   |981d0eaf2ca8415fae8ac1b6063ebeb7   |
|KFAB        |1110  kHz |AM |    |NIG |Nighttime           |A  |A  |LIC    |OMAHA                    |NE |US |BL-9555                |50.0   kW |Directional|H       |-       |26931      |N |41 |7  |11.0  |W |96  |0  |7.1   |IHM LICENSES, LLC                                                           |   0.00 km |   0.00 mi |  0.00 deg |307438    |41d3d69ade654ad48aa7c1b6063ebeb7   |798f49f2e3e04837af1dc1b6063ebeb7   |"#;
        const FM: &str = r#"|KCFD        |88.1  MHz |FM |201 |ND  |                    |A  |-  |LIC    |CRAWFORD                 |NE |US |BLED-20170426ABT    |0.1    kW |0.1    kW |-63.0   |-63.0   |176723     |N |42 |41 |5.3   |W |103 |24 |53.4  |SOUTHERN CULTURAL FOUNDATION                                                |   0.00 km |   0.00 mi |  0.00 deg |1136.  m|1136.0 m|-         |-       |-       |       m|201704267 |127ce577f0c942b8a1a9c1b6063ebeb7   |9c584ccbd16c40309f37c1b6063ebeb7   |
|KIWR        |89.7  MHz |FM |209 |DA  |                    |C  |-  |STA    |COUNCIL BLUFFS           |IA |US |0000290837          |100.   kW |100.   kW |326.0   |326.0   |29126      |N |41 |18 |39.9  |W |96  |1  |38.0  |IOWA WESTERN COMMUNITY COLLEGE                                              |   0.00 km |   0.00 mi |  0.00 deg |670.   m|670.0  m|-         |0.      |-       |       m|290837    |25076f919cdbaffc019cde83733a0158   |25076f919cdbaffc019cde837630015e   |
|KIWR        |89.7  MHz |FM |209 |DA  |                    |C  |-  |LIC    |COUNCIL BLUFFS           |IA |US |BLED-19810923AA     |100.   kW |100.   kW |326.0   |326.0   |29126      |N |41 |18 |39.9  |W |96  |1  |38.0  |IOWA WESTERN COMMUNITY COLLEGE                                              |   0.00 km |   0.00 mi |  0.00 deg |670.   m|670.0  m|-         |0.      |-       |       m|198109231 |6974c4fe7a1d426b875ec1b6063ebeb7   |9e6ce95e391246639a5fc1b6063ebeb7   |"#;
        let omaha = (41.26, -95.94);
        let b = near_broadcast(omaha, AM, FM);
        let calls: Vec<(&str, &str)> = b.iter().map(|x| (x.0.as_str(), x.2.as_str())).collect();
        assert_eq!(calls, [("am", "WOW"), ("am", "KFAB"), ("am", "WHO"), ("fm", "KIWR")], "Crawford, 400 miles away, is too far for FM");
        let wow = &b[0];
        assert!((wow.1 - 0.59).abs() < 1e-9);
        assert_eq!(wow.3, "Omaha, NE");
        assert_eq!(wow.5, "5 kW day, 5 kW night (class B)");
        let who = b.iter().find(|x| x.2 == "WHO").unwrap();
        assert!(who.4 > 100.0 && who.5.contains("class A: carries hundreds of miles at night"), "{who:?}");
        let kiwr = b.iter().find(|x| x.2 == "KIWR").unwrap();
        assert_eq!((kiwr.3.as_str(), kiwr.5.as_str()), ("Council Bluffs, IA", "100 kW (class C)"));
    }

    #[test]
    fn the_household_marks_its_eas_stations_and_the_marks_outlast_a_download() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
        mark_eas(&c, "kfab", Some("LP-1")).unwrap();
        assert!(mark_eas(&c, "KFAB", Some("BOSS")).is_err());
        let f = Found { noaa: vec![], counties: vec![], airports: vec![], broadcast: vec![("am".into(), 1.11, "KFAB".into(), "Omaha, NE".into(), 10.0, String::new())] };
        store(&c, &f, "2026-12-01", 0).unwrap();
        let v = view(&c).unwrap();
        let k = v.entries.iter().find(|e| e.channel == "KFAB").unwrap();
        assert_eq!((k.service.as_str(), k.eas.as_deref()), ("am", Some("LP-1")));
        store(&c, &f, "2026-12-02", 0).unwrap();
        assert_eq!(view(&c).unwrap().entries.iter().find(|e| e.channel == "KFAB").unwrap().eas.as_deref(), Some("LP-1"), "kept across downloads");
        mark_eas(&c, "KFAB", None).unwrap();
        assert_eq!(view(&c).unwrap().entries.iter().find(|e| e.channel == "KFAB").unwrap().eas, None);
    }
}
