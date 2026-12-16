//! A report as a PDF, written directly (no library, nothing online).
//!
//! US Letter, 0.75-inch margins, black text on white with gray rules and table
//! headers, so it prints correctly on light paper in grayscale (spec, Phase 8
//! "done when"). The two standard PDF fonts Helvetica and Helvetica-Bold are
//! used; every PDF reader has them, so nothing is embedded. Text is written in
//! the WinAnsi encoding, which covers English and Western European letters;
//! anything else prints as "?".
//!
//! Layout is simple and predictable: a title, the "Needs action" list, the
//! trend chart (a line per series), then each section with its table. Long
//! cells wrap; a table that runs past the page continues on the next with its
//! header repeated. Each page ends with "Adjuvandum · <report> · page N of M".

use super::{Report, Table, Trend};

const W: f64 = 612.0;
const H: f64 = 792.0;
const M: f64 = 54.0;
const BOTTOM: f64 = 60.0;

// Helvetica and Helvetica-Bold widths (per 1000 units of font size) for ASCII 32-126, from the Adobe AFM files.
const REG: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584,
    584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278,
    278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500,
    500, 334, 260, 334, 584,
];
const BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584,
    584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333,
    278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556,
    500, 389, 280, 389, 584,
];

/// One character in WinAnsi, with its width.
fn ansi(c: char, bold: bool) -> (u8, u16) {
    let table = if bold { &BOLD } else { &REG };
    match c {
        ' '..='~' => (c as u8, table[c as usize - 32]),
        '\u{2013}' => (150, 556),
        '\u{2014}' => (151, 1000),
        '\u{2018}' => (145, if bold { 278 } else { 222 }),
        '\u{2019}' => (146, if bold { 278 } else { 222 }),
        '\u{201C}' => (147, if bold { 500 } else { 333 }),
        '\u{201D}' => (148, if bold { 500 } else { 333 }),
        '\u{2022}' => (149, 350),
        '\u{2026}' => (133, 1000),
        '\u{00B7}' => (183, 278),
        '\u{00B0}' => (176, 400),
        '\u{2212}' => (b'-', 333),
        '\u{2192}' => (b'>', 584),
        '\u{00A0}'..='\u{00FF}' => (c as u32 as u8, 556),
        _ => (b'?', 556),
    }
}

fn width(s: &str, size: f64, bold: bool) -> f64 {
    s.chars().map(|c| ansi(c, bold).1 as f64).sum::<f64>() * size / 1000.0
}

/// Split text into lines no wider than `max`.
fn wrap(s: &str, size: f64, bold: bool, max: f64) -> Vec<String> {
    let mut out = vec![];
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if width(&candidate, size, bold) <= max || line.is_empty() {
                line = candidate;
                // A single word longer than the line is cut.
                while width(&line, size, bold) > max && line.chars().count() > 1 {
                    let mut cut = String::new();
                    for ch in line.chars() {
                        if width(&format!("{cut}{ch}"), size, bold) > max {
                            break;
                        }
                        cut.push(ch);
                    }
                    let rest: String = line.chars().skip(cut.chars().count()).collect();
                    out.push(cut);
                    line = rest;
                }
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        out.push(line);
    }
    out
}

fn pdf_text(s: &str, bold: bool) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in s.chars() {
        let (b, _) = ansi(c, bold);
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

struct Pages {
    pages: Vec<Vec<u8>>,
    y: f64,
    title: String,
}

impl Pages {
    fn new(title: &str) -> Pages {
        let mut p = Pages { pages: vec![], y: 0.0, title: title.into() };
        p.page();
        p
    }
    fn page(&mut self) {
        self.pages.push(vec![]);
        self.y = H - M;
    }
    fn cur(&mut self) -> &mut Vec<u8> {
        self.pages.last_mut().unwrap()
    }
    /// Make room for `h` points, starting a new page if needed. True if a page was started.
    fn need(&mut self, h: f64) -> bool {
        if self.y - h < BOTTOM {
            self.page();
            true
        } else {
            false
        }
    }
    fn text_at(&mut self, x: f64, y: f64, s: &str, size: f64, bold: bool, gray: f64) {
        let mut cmd = format!("{gray:.2} g BT /{} {size:.1} Tf {x:.2} {y:.2} Td ", if bold { "F2" } else { "F1" }).into_bytes();
        cmd.extend(pdf_text(s, bold));
        cmd.extend(b" Tj ET\n");
        self.cur().extend(cmd);
    }
    /// A wrapped paragraph at the left margin (indented by `indent`).
    fn para(&mut self, s: &str, size: f64, bold: bool, indent: f64, gray: f64) {
        let lead = size * 1.3;
        for line in wrap(s, size, bold, W - 2.0 * M - indent) {
            self.need(lead);
            self.y -= lead;
            self.text_at(M + indent, self.y + size * 0.25, &line, size, bold, gray);
        }
    }
    fn heading(&mut self, s: &str) {
        self.need(36.0);
        self.y -= 8.0;
        self.para(s, 12.0, true, 0.0, 0.0);
        let y = self.y - 2.0;
        self.cur().extend(format!("0.45 G 0.6 w {M:.2} {y:.2} m {:.2} {y:.2} l S\n", W - M).into_bytes());
        self.y -= 4.0;
    }
    fn rect_fill(&mut self, x: f64, y: f64, w: f64, h: f64, gray: f64) {
        self.cur().extend(format!("{gray:.2} g {x:.2} {y:.2} {w:.2} {h:.2} re f\n").into_bytes());
    }
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, gray: f64, wd: f64) {
        self.cur().extend(format!("{gray:.2} G {wd:.2} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n").into_bytes());
    }
}

const CELL: f64 = 8.5;
const PAD: f64 = 2.2;

fn col_widths(t: &Table, total: f64) -> Vec<f64> {
    let n = t.columns.len().max(1);
    // Each column wants its widest cell (headers bold), capped; then scale to fit.
    let mut want: Vec<f64> = (0..n)
        .map(|i| {
            let head = width(&t.columns[i], CELL, true);
            let body = t.rows.iter().filter_map(|r| r.get(i)).map(|c| width(c, CELL, false)).fold(0.0, f64::max);
            head.max(body).clamp(30.0, 220.0) + 2.0 * PAD
        })
        .collect();
    let sum: f64 = want.iter().sum();
    if sum > total || sum < total * 0.6 {
        let k = total / sum;
        want.iter_mut().for_each(|w| *w *= k);
    }
    want
}

fn table(p: &mut Pages, t: &Table) {
    let total = W - 2.0 * M;
    let widths = col_widths(t, total);
    let lead = CELL * 1.18;
    let draw_row = |p: &mut Pages, cells: &[String], bold: bool, fill: Option<f64>| {
        let wrapped: Vec<Vec<String>> = cells.iter().enumerate().map(|(i, c)| wrap(c, CELL, bold, widths[i] - 2.0 * PAD)).collect();
        let lines = wrapped.iter().map(|w| w.len()).max().unwrap_or(1) as f64;
        let h = lines * lead + 2.0 * PAD;
        let started = p.need(h);
        let top = p.y;
        if let Some(g) = fill {
            p.rect_fill(M, top - h, total, h, g);
        }
        let mut x = M;
        for (i, w) in wrapped.iter().enumerate() {
            let num = t.numeric.get(i).copied().unwrap_or(false);
            for (k, line) in w.iter().enumerate() {
                let y = top - PAD - (k as f64 + 1.0) * lead + CELL * 0.3;
                let tx = if num { x + widths[i] - PAD - width(line, CELL, bold) } else { x + PAD };
                p.text_at(tx, y, line, CELL, bold, 0.0);
            }
            x += widths[i];
        }
        p.line(M, top - h, M + total, top - h, 0.6, 0.4);
        p.y = top - h;
        started
    };
    p.need(lead * 3.0);
    p.line(M, p.y, M + total, p.y, 0.6, 0.4);
    draw_row(p, &t.columns, true, Some(0.88));
    for row in &t.rows {
        let mut cells = row.clone();
        cells.resize(t.columns.len(), String::new());
        // A row that starts a new page repeats the header above it.
        let lines = cells.iter().enumerate().map(|(i, c)| wrap(c, CELL, false, widths[i] - 2.0 * PAD).len()).max().unwrap_or(1) as f64;
        if p.y - (lines * lead + 2.0 * PAD) < BOTTOM {
            p.page();
            p.line(M, p.y, M + total, p.y, 0.6, 0.4);
            draw_row(p, &t.columns, true, Some(0.88));
        }
        draw_row(p, &cells, false, None);
    }
    p.y -= 4.0;
}

fn chart(p: &mut Pages, t: &Trend) {
    let (cw, ch) = (W - 2.0 * M - 40.0, 110.0);
    p.need(ch + 50.0);
    p.heading(&t.title);
    let x0 = M + 36.0;
    let y0 = p.y - ch - 6.0;
    let all: Vec<f64> = t.series.iter().flat_map(|s| s.points.iter().map(|x| x.1)).collect();
    let max = all.iter().copied().fold(0.0, f64::max).max(1.0);
    let dates: Vec<&String> = {
        let mut d: Vec<&String> = t.series.iter().flat_map(|s| s.points.iter().map(|x| &x.0)).collect();
        d.sort();
        d.dedup();
        d
    };
    p.line(x0, y0, x0 + cw, y0, 0.3, 0.6);
    p.line(x0, y0, x0, y0 + ch, 0.3, 0.6);
    p.text_at(M, y0 + ch - 6.0, &format!("{}", (max * 10.0).round() / 10.0), 7.0, false, 0.2);
    p.text_at(M, y0 + ch - 14.0, &t.unit, 7.0, false, 0.2);
    p.text_at(M, y0 - 2.0, "0", 7.0, false, 0.2);
    let xs = |d: &String| {
        let i = dates.iter().position(|x| *x == d).unwrap_or(0) as f64;
        x0 + if dates.len() > 1 { i / (dates.len() - 1) as f64 * cw } else { cw / 2.0 }
    };
    let ys = |v: f64| y0 + v / max * ch;
    // Grays and dashes tell the series apart without color.
    let styles = [("0.0", "[] 0"), ("0.35", "[4 2] 0"), ("0.55", "[1 2] 0"), ("0.2", "[6 2 1 2] 0")];
    for (k, s) in t.series.iter().enumerate() {
        let (g, dash) = styles[k % styles.len()];
        let mut cmd = format!("{g} G 1.4 w {dash} d ");
        for (i, (d, v)) in s.points.iter().enumerate() {
            cmd.push_str(&format!("{:.2} {:.2} {} ", xs(d), ys(*v), if i == 0 { "m" } else { "l" }));
        }
        cmd.push_str("S [] 0 d\n");
        if s.points.len() == 1 {
            let (d, v) = &s.points[0];
            cmd = format!("{g} g {:.2} {:.2} 3 3 re f\n", xs(d) - 1.5, ys(*v) - 1.5);
        }
        p.cur().extend(cmd.into_bytes());
    }
    // The legend, under the chart, one entry after another; dashes match the lines.
    let mut lx = x0;
    let ly = y0 - 24.0;
    for (k, s) in t.series.iter().enumerate() {
        let (g, dash) = styles[k % styles.len()];
        p.cur().extend(format!("{g} G 1.4 w {dash} d {lx:.2} {:.2} m {:.2} {:.2} l S [] 0 d
", ly + 2.5, lx + 22.0, ly + 2.5).into_bytes());
        p.text_at(lx + 26.0, ly, &s.label, 7.5, false, 0.0);
        lx += 40.0 + width(&s.label, 7.5, false);
    }
    if let (Some(a), Some(b)) = (dates.first(), dates.last()) {
        p.text_at(x0, y0 - 10.0, a, 7.0, false, 0.2);
        if dates.len() > 1 {
            p.text_at(x0 + cw - width(b, 7.0, false), y0 - 10.0, b, 7.0, false, 0.2);
        }
    }
    p.y = y0 - 32.0;
    for (label, change) in &t.since_last {
        p.para(&format!("{label}: {}{change} {} since last month.", if *change > 0.0 { "+" } else { "" }, t.unit), 9.0, false, 0.0, 0.0);
    }
}

pub fn bytes(r: &Report) -> Vec<u8> {
    let mut p = Pages::new(&r.title);
    p.para(&r.title, 18.0, true, 0.0, 0.0);
    p.para(&format!("{} · made {}", r.group, r.made_on), 9.0, false, 0.0, 0.25);
    p.y -= 3.0;
    p.para(&r.purpose, 10.0, false, 0.0, 0.0);
    if !r.how_to_read.is_empty() {
        p.para(&format!("How to read this: {}", r.how_to_read.join(" ")), 9.0, false, 0.0, 0.25);
    }
    p.heading("Needs action");
    if r.exceptions.is_empty() {
        p.para(super::ALL_WELL, 10.0, false, 0.0, 0.0);
    }
    for e in &r.exceptions {
        p.para(&format!("\u{2022} {e}"), 10.0, false, 6.0, 0.0);
    }
    if !r.exceptions.is_empty() && !r.recommendations.is_empty() {
        p.heading("Recommendations");
        for (i, x) in r.recommendations.iter().enumerate() {
            p.para(&format!("{}. {}", i + 1, super::rec_line(x)), 10.0, false, 6.0, 0.0);
        }
    }
    if let Some(t) = &r.trend {
        chart(&mut p, t);
    }
    for s in &r.sections {
        p.heading(&s.title);
        if let Some(n) = &s.note {
            p.para(n, 9.0, false, 0.0, 0.25);
        }
        for l in &s.lines {
            p.para(&format!("\u{2022} {l}"), 9.5, false, 6.0, 0.0);
        }
        if let Some(t) = &s.table {
            table(&mut p, t);
        }
    }
    if !r.sources.is_empty() {
        p.heading("Sources");
        for (i, s) in r.sources.iter().enumerate() {
            p.para(&format!("{}. {s}", i + 1), 8.5, false, 0.0, 0.0);
        }
    }
    let n = p.pages.len();
    let title = p.title.clone();
    for i in 0..n {
        let foot = format!("Adjuvandum \u{00B7} {title} \u{00B7} page {} of {n}", i + 1);
        let mut cmd = b"0.35 g BT /F1 7.5 Tf ".to_vec();
        cmd.extend(format!("{M:.2} 34 Td ").into_bytes());
        cmd.extend(pdf_text(&foot, false));
        cmd.extend(b" Tj ET\n");
        p.pages[i].extend(cmd);
    }
    assemble(&p.pages)
}

/// The PDF file: catalog, page tree, two fonts, then a page and its content per page.
fn assemble(pages: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    let n = pages.len();
    let page_id = |i: usize| 5 + i * 2;
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: Vec<u8>| {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", offsets.len()).into_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    obj(&mut out, &mut offsets, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    for (i, content) in pages.iter().enumerate() {
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                page_id(i) + 1
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend(content);
        s.extend(b"\nendstream");
        obj(&mut out, &mut offsets, s);
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).into_bytes());
    for o in &offsets {
        out.extend(format!("{o:010} 00000 n \n").into_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).into_bytes());
    out
}
