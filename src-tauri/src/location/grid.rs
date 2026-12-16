//! Coordinates as people write them (batch W): decimal degrees, degrees-minutes-
//! seconds, and the U.S. National Grid (USNG; the military grid reference system
//! on WGS 84, as printed on USGS topographic maps and taught in FM 21-26).
//!
//! The UTM and grid-letter arithmetic follows the proj4js "mgrs" library (MIT
//! license), whose outputs are the test vectors in tests.rs.

const ECC_SQUARED: f64 = 0.00669438;
const SCALE: f64 = 0.9996;
const A: f64 = 6378137.0;
const E_OFFSET: f64 = 500000.0;
const N_OFFSET: f64 = 10000000.0;
const BANDS: &[u8] = b"CDEFGHJKLMNPQRSTUVWX";

fn band(lat: f64) -> char {
    if (72.0..=84.0).contains(&lat) {
        'X'
    } else {
        BANDS[(((lat + 80.0) / 8.0).floor() as usize).min(19)] as char
    }
}

/// UTM: (zone, band, easting, northing), truncated to the meter.
fn to_utm(lat: f64, lon: f64) -> (i32, char, f64, f64) {
    let mut zone = ((lon + 180.0) / 6.0).floor() as i32 + 1;
    if lon >= 180.0 {
        zone = 60;
    }
    if (56.0..64.0).contains(&lat) && (3.0..12.0).contains(&lon) {
        zone = 32;
    }
    if (72.0..84.0).contains(&lat) {
        zone = match lon {
            l if (0.0..9.0).contains(&l) => 31,
            l if (9.0..21.0).contains(&l) => 33,
            l if (21.0..33.0).contains(&l) => 35,
            l if (33.0..42.0).contains(&l) => 37,
            _ => zone,
        };
    }
    let lon0 = ((zone - 1) * 6 - 180 + 3) as f64;
    let (latr, lonr, lon0r) = (lat.to_radians(), lon.to_radians(), lon0.to_radians());
    let ep2 = ECC_SQUARED / (1.0 - ECC_SQUARED);
    let n = A / (1.0 - ECC_SQUARED * latr.sin().powi(2)).sqrt();
    let t = latr.tan().powi(2);
    let c = ep2 * latr.cos().powi(2);
    let a = latr.cos() * (lonr - lon0r);
    let e = ECC_SQUARED;
    let m = A
        * ((1.0 - e / 4.0 - 3.0 * e * e / 64.0 - 5.0 * e * e * e / 256.0) * latr - (3.0 * e / 8.0 + 3.0 * e * e / 32.0 + 45.0 * e * e * e / 1024.0) * (2.0 * latr).sin()
            + (15.0 * e * e / 256.0 + 45.0 * e * e * e / 1024.0) * (4.0 * latr).sin()
            - (35.0 * e * e * e / 3072.0) * (6.0 * latr).sin());
    let easting = SCALE * n * (a + (1.0 - t + c) * a.powi(3) / 6.0 + (5.0 - 18.0 * t + t * t + 72.0 * c - 58.0 * ep2) * a.powi(5) / 120.0) + E_OFFSET;
    let mut northing = SCALE * (m + n * latr.tan() * (a * a / 2.0 + (5.0 - t + 9.0 * c + 4.0 * c * c) * a.powi(4) / 24.0 + (61.0 - 58.0 * t + t * t + 600.0 * c - 330.0 * ep2) * a.powi(6) / 720.0));
    if lat < 0.0 {
        northing += N_OFFSET;
    }
    (zone, band(lat), easting.trunc(), northing.trunc())
}

fn from_utm(zone: i32, band: char, easting: f64, northing: f64) -> (f64, f64) {
    let e = ECC_SQUARED;
    let e1 = (1.0 - (1.0 - e).sqrt()) / (1.0 + (1.0 - e).sqrt());
    let x = easting - E_OFFSET;
    let y = if band < 'N' { northing - N_OFFSET } else { northing };
    let lon0 = ((zone - 1) * 6 - 180 + 3) as f64;
    let ep2 = e / (1.0 - e);
    let mu = y / SCALE / (A * (1.0 - e / 4.0 - 3.0 * e * e / 64.0 - 5.0 * e * e * e / 256.0));
    let phi = mu + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin() + (21.0 * e1 * e1 / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin() + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin();
    let n1 = A / (1.0 - e * phi.sin().powi(2)).sqrt();
    let t1 = phi.tan().powi(2);
    let c1 = ep2 * phi.cos().powi(2);
    let r1 = A * (1.0 - e) / (1.0 - e * phi.sin().powi(2)).powf(1.5);
    let d = x / (n1 * SCALE);
    let lat = phi - (n1 * phi.tan() / r1) * (d * d / 2.0 - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * ep2) * d.powi(4) / 24.0 + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * ep2 - 3.0 * c1 * c1) * d.powi(6) / 720.0);
    let lon = (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0 + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1 + 8.0 * ep2 + 24.0 * t1 * t1) * d.powi(5) / 120.0) / phi.cos();
    (lat.to_degrees(), lon0 + lon.to_degrees())
}

/// The 100 km square letters (the "AA" lettering of USNG on WGS 84).
fn square_letters(zone: i32, easting: f64, northing: f64) -> String {
    const COLS: [&[u8]; 3] = [b"STUVWXYZ", b"ABCDEFGH", b"JKLMNPQR"];
    const ROWS: &[u8] = b"ABCDEFGHJKLMNPQRSTUV";
    let col = COLS[(zone % 3) as usize][((easting / 100000.0).floor() as usize).clamp(1, 8) - 1] as char;
    let shift = if zone % 2 == 0 { 5 } else { 0 };
    let row = ROWS[((northing / 100000.0).floor() as usize + shift) % 20] as char;
    format!("{col}{row}")
}

/// "18S UJ 23478 06483": to the meter. North America only (80 S to 84 N).
pub fn to_usng(lat: f64, lon: f64) -> Option<String> {
    if !(-80.0..=84.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let (zone, band, e, n) = to_utm(lat, lon);
    let five = |v: f64| format!("{:05}", (v as i64).rem_euclid(100000));
    Some(format!("{zone}{band} {} {} {}", square_letters(zone, e, n), five(e), five(n)))
}

/// The lowest northing of each latitude band (from the mgrs library's table).
fn min_northing(band: char) -> Option<f64> {
    Some(match band {
        'C' => 1100000.0,
        'D' => 2000000.0,
        'E' => 2800000.0,
        'F' => 3700000.0,
        'G' => 4600000.0,
        'H' => 5500000.0,
        'J' => 6400000.0,
        'K' => 7300000.0,
        'L' => 8200000.0,
        'M' => 9100000.0,
        'N' => 0.0,
        'P' => 800000.0,
        'Q' => 1700000.0,
        'R' => 2600000.0,
        'S' => 3500000.0,
        'T' => 4400000.0,
        'U' => 5300000.0,
        'V' => 6200000.0,
        'W' => 7000000.0,
        'X' => 7900000.0,
        _ => return None,
    })
}

/// A USNG reference ("18S UJ 2348 0648", spaces optional) to the center of its square.
pub fn from_usng(s: &str) -> Option<(f64, f64)> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    let digits_end = s.find(|c: char| !c.is_ascii_digit())?;
    let zone: i32 = s[..digits_end].parse().ok().filter(|z| (1..=60).contains(z))?;
    let rest: Vec<char> = s[digits_end..].chars().collect();
    if rest.len() < 3 {
        return None;
    }
    let (band, c, r) = (rest[0], rest[1], rest[2]);
    let min_n = min_northing(band)?;
    let nums: String = rest[3..].iter().collect();
    if !nums.len().is_multiple_of(2) || nums.len() > 10 || !nums.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    const COLS: [&[u8]; 3] = [b"STUVWXYZ", b"ABCDEFGH", b"JKLMNPQR"];
    const ROWS: &[u8] = b"ABCDEFGHJKLMNPQRSTUV";
    let col = COLS[(zone % 3) as usize].iter().position(|&x| x as char == c)? as f64 + 1.0;
    let shift = if zone % 2 == 0 { 5 } else { 0 };
    let row_i = ROWS.iter().position(|&x| x as char == r)?;
    let row = ((row_i + 20 - shift) % 20) as f64;
    let half = nums.len() / 2;
    let unit = if half == 0 { 100000.0 } else { 10f64.powi(5 - half as i32) };
    let (e_in, n_in) = if half == 0 { (0.0, 0.0) } else { (nums[..half].parse::<f64>().ok()? * unit, nums[half..].parse::<f64>().ok()? * unit) };
    let easting = col * 100000.0 + e_in + unit / 2.0;
    let mut northing = row * 100000.0 + n_in + unit / 2.0;
    while northing < min_n {
        northing += 2000000.0;
    }
    Some(from_utm(zone, band, easting, northing))
}

/// "41° 15′ 46″ N, 96° 3′ 13″ W".
pub fn to_dms(lat: f64, lon: f64) -> String {
    let one = |v: f64, pos: char, neg: char| {
        let a = v.abs();
        let mut d = a.floor();
        let mut m = ((a - d) * 60.0).floor();
        let mut s = ((a - d) * 3600.0 - m * 60.0).round();
        if s >= 60.0 {
            s -= 60.0;
            m += 1.0;
        }
        if m >= 60.0 {
            m -= 60.0;
            d += 1.0;
        }
        format!("{d}° {m}′ {s}″ {}", if v < 0.0 { neg } else { pos })
    };
    format!("{}, {}", one(lat, 'N', 'S'), one(lon, 'E', 'W'))
}

/// Reads coordinates as typed: "41.2627, -96.0535", "41.2627 N 96.0535 W",
/// "41° 15' 46\" N, 96° 3' 13\" W", or "41 15 46 N 96 3 13 W". In North America a
/// longitude written without a sign or W is still west.
pub fn parse_coords(s: &str) -> Option<(f64, f64)> {
    let up = s.to_uppercase().replace(['°', '′', '″', '\'', '"', ','], " ");
    // Split into the latitude part and the longitude part at the N/S letter, or at the middle.
    let tokens: Vec<&str> = up.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut parts: Vec<(Vec<f64>, Option<char>)> = vec![(vec![], None)];
    for t in tokens {
        let (num, letter) = match t.chars().last() {
            Some(c @ ('N' | 'S' | 'E' | 'W')) => (&t[..t.len() - 1], Some(c)),
            _ => (t, None),
        };
        if !num.is_empty() {
            let v: f64 = num.parse().ok()?;
            if parts.last().unwrap().1.is_some() {
                parts.push((vec![], None));
            }
            parts.last_mut().unwrap().0.push(v);
        }
        if let Some(c) = letter {
            parts.last_mut().unwrap().1 = Some(c);
            parts.push((vec![], None));
        }
    }
    parts.retain(|p| !p.0.is_empty());
    // No letters: split the numbers evenly (decimal pair, or two degree-minute-second triples).
    if parts.len() == 1 {
        let v = parts[0].0.clone();
        if !v.len().is_multiple_of(2) || v.is_empty() {
            return None;
        }
        let h = v.len() / 2;
        parts = vec![(v[..h].to_vec(), None), (v[h..].to_vec(), None)];
    }
    if parts.len() != 2 {
        return None;
    }
    let deg = |p: &(Vec<f64>, Option<char>)| -> Option<f64> {
        let v = &p.0;
        if v.len() > 3 || v.iter().skip(1).any(|x| *x < 0.0 || *x >= 60.0) {
            return None;
        }
        let sign = if v[0] < 0.0 { -1.0 } else { 1.0 };
        let mut d = v[0].abs() + v.get(1).copied().unwrap_or(0.0) / 60.0 + v.get(2).copied().unwrap_or(0.0) / 3600.0;
        if matches!(p.1, Some('S' | 'W')) {
            d = -d;
        }
        Some(d * sign)
    };
    let mut lat = deg(&parts[0])?;
    let mut lon = deg(&parts[1])?;
    // Letters given in the other order ("96 W 41 N").
    if matches!(parts[0].1, Some('E' | 'W')) && matches!(parts[1].1, Some('N' | 'S')) {
        std::mem::swap(&mut lat, &mut lon);
    }
    // North America: an unsigned longitude with no E is west.
    if lon > 0.0 && parts[1].1.is_none() && !matches!(parts[0].1, Some('E')) {
        lon = -lon;
    }
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}
