//! A report as CSV (spec: UTF-8, ISO dates). One file holds the whole report:
//! a "Needs action" block first, then each section's table under a line with
//! the section's title, separated by blank lines. A byte order mark comes
//! first so Excel reads accents and symbols correctly.

use super::Report;

pub fn bytes(r: &Report) -> Result<Vec<u8>, std::io::Error> {
    let mut out: Vec<u8> = b"\xEF\xBB\xBF".to_vec();
    {
        let mut w = csv::WriterBuilder::new().flexible(true).from_writer(&mut out);
        w.write_record([r.title.as_str(), &format!("made {}", r.made_on)])?;
        w.write_record([""])?;
        w.write_record(["Needs action"])?;
        if r.exceptions.is_empty() {
            w.write_record([super::ALL_WELL])?;
        }
        for e in &r.exceptions {
            w.write_record([e.as_str()])?;
        }
        if !r.exceptions.is_empty() && !r.recommendations.is_empty() {
            w.write_record([""])?;
            w.write_record(["Recommendations", "Where"])?;
            for x in &r.recommendations {
                w.write_record([x.text.as_str(), x.place.as_deref().unwrap_or("")])?;
            }
        }
        if let Some(t) = &r.trend {
            w.write_record([""])?;
            w.write_record([t.title.as_str()])?;
            w.write_record(["series", "date", &format!("value ({})", t.unit)])?;
            for s in &t.series {
                for (d, v) in &s.points {
                    w.write_record([s.label.as_str(), d, &v.to_string()])?;
                }
            }
        }
        for s in &r.sections {
            w.write_record([""])?;
            w.write_record([s.title.as_str()])?;
            if let Some(n) = &s.note {
                w.write_record([n.as_str()])?;
            }
            for l in &s.lines {
                w.write_record([l.as_str()])?;
            }
            if let Some(t) = &s.table {
                w.write_record(&t.columns)?;
                for row in &t.rows {
                    w.write_record(row)?;
                }
            }
        }
        if !r.sources.is_empty() {
            w.write_record([""])?;
            w.write_record(["Sources"])?;
            for (i, s) in r.sources.iter().enumerate() {
                w.write_record([format!("{}. {s}", i + 1)])?;
            }
        }
        w.flush()?;
    }
    Ok(out)
}
