//! CSV export, used only when the household asks for it (exports are readable
//! outside the app). Format, per the spec: UTF-8, ISO dates, plain numbers.
//!
//! A UTF-8 "byte order mark" is written first. Excel needs it to read accents
//! and symbols correctly; Apple Numbers and Python's pandas ignore it.

use std::io::Write;
use std::path::Path;

pub fn write_csv<I, R>(path: &Path, headers: &[&str], rows: I) -> Result<usize, std::io::Error>
where
    I: IntoIterator<Item = R>,
    R: IntoIterator<Item = String>,
{
    let mut file = std::fs::File::create(path)?;
    file.write_all(b"\xEF\xBB\xBF")?;
    let mut w = csv::Writer::from_writer(file);
    w.write_record(headers)?;
    let mut n = 0;
    for row in rows {
        w.write_record(row)?;
        n += 1;
    }
    w.flush()?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_utf8_with_quoting_and_iso_dates() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("out.csv");
        let rows = vec![
            vec!["2026-11-13".to_string(), "Crème fraîche, 2 tubs".to_string(), "12.5".to_string()],
            vec!["2026-11-14".to_string(), "He said \"hi\"".to_string(), "3".to_string()],
        ];
        assert_eq!(write_csv(&p, &["date", "item", "qty"], rows).unwrap(), 2);
        let text = std::fs::read_to_string(&p).unwrap();
        let text = text.strip_prefix('\u{FEFF}').expect("BOM first");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "date,item,qty");
        assert_eq!(lines[1], "2026-11-13,\"Crème fraîche, 2 tubs\",12.5");
        assert_eq!(lines[2], "2026-11-14,\"He said \"\"hi\"\"\",3");
    }
}
