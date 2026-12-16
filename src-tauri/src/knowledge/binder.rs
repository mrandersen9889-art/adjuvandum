//! The printed binder and quick cards (spec: Reference library, grid-down access).
//!
//! `html` builds one self-contained, printable HTML page: quick cards (one per
//! printed page), guides, "Know on sight" (dangerous plants and deadly fungi),
//! herbs and fungi, and the household's own notes and recipes. Every section
//! has a number, and links between pages become "see §12", which still works
//! on paper. (HTML can't know printed page numbers, so sections stand in for
//! the spec's "see p. 142".)
//!
//! The file is an export the household asks for, so it is written unencrypted
//! wherever they choose; the screen says so. After a print, any change to a
//! guide, card or note brings a "Reprint the binder" reminder to the digest.

use super::{guide, guides, herbs, GuideRow};
use crate::db::DbError;
use crate::inventory::InvError;
use crate::rhythm::Reminder;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn paras(s: &str) -> String {
    s.split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>"))).collect()
}

const STYLE: &str = "
body { font-family: 'Atkinson Hyperlegible', Arial, sans-serif; font-size: 11pt; color: #000; background: #fff; margin: 0 auto; max-width: 7.5in; line-height: 1.35; }
h1 { font-size: 22pt; margin: 0 0 .2in; } h2 { font-size: 15pt; border-bottom: 2px solid #000; padding-bottom: 2pt; margin-top: .25in; }
h3 { font-size: 12pt; margin: .15in 0 .05in; } .n { font-weight: bold; margin-right: .5em; }
section { break-inside: avoid-page; } .card { break-before: page; border: 3px solid #000; padding: .2in; }
.danger { border: 3px double #000; padding: .1in; } .danger h3::before { content: '\\26A0  '; }
.src { font-size: 9pt; color: #333; } .tier { border-left: 3px solid #000; padding-left: .1in; margin: .05in 0; }
ol li, ul li { margin-bottom: 3pt; } .toc { columns: 2; font-size: 10pt; } .toc div { break-inside: avoid; }
.note { font-size: 10pt; border: 1px solid #000; padding: .08in; } @page { margin: .6in; }
.report { break-before: page; } .report table { border-collapse: collapse; width: 100%; font-size: 9.5pt; }
.report th, .report td { border: 1px solid #777; padding: 2pt 4pt; text-align: left; vertical-align: top; } .report th { background: #e6e6e6; }
.report .num { text-align: right; } .report .meta { font-size: 9pt; color: #333; }
";

/// The household reports printed at the front of the binder (spec, Reports: "Binder").
pub const BINDER_REPORTS: &[&str] = &["plans", "readiness", "locations", "medical"];
/// What those reports are built from: a change to any of these makes the binder due for a reprint.
const REPORT_SOURCES: &[&str] = &[
    "emergency_plan", "plan_role", "emergency_route", "child_pickup", "utility_shutoff", "drill", "location", "person", "person_relation",
    "household_setting", "stay",
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BinderStatus {
    pub printed_at: Option<String>,
    /// Guides, cards, notes and recipes changed since the last print.
    pub changed_since: Vec<String>,
    pub catalog_changed: bool,
    /// Plans, people, places or settings behind the binder's household reports changed since the last print.
    #[serde(default)]
    pub reports_changed: bool,
}

pub fn status(conn: &Connection) -> Result<BinderStatus, DbError> {
    let printed: Option<String> = conn.query_row("SELECT value FROM app_meta WHERE key = 'binder_printed_at'", [], |r| r.get(0)).optional()?;
    let at_print: Option<String> = conn.query_row("SELECT value FROM app_meta WHERE key = 'binder_catalog'", [], |r| r.get(0)).optional()?;
    let now_cat: Option<String> = conn.query_row("SELECT value FROM app_meta WHERE key = 'catalog_version'", [], |r| r.get(0)).optional()?;
    let changed_since = match &printed {
        Some(p) => conn
            .prepare("SELECT title FROM guide WHERE modified_at > ?1 AND kind <> 'manual' AND (deleted = 0 OR origin = 'household') ORDER BY title")?
            .query_map([p], |r| r.get(0))?
            .collect::<Result<_, _>>()?,
        None => vec![],
    };
    let reports_changed = match &printed {
        Some(p) => {
            let marks = vec!["?"; REPORT_SOURCES.len()].join(",");
            let sql = format!("SELECT count(*) FROM change_log WHERE occurred_at > ?1 AND entity IN ({marks})");
            let mut args: Vec<&dyn rusqlite::ToSql> = vec![p];
            for e in REPORT_SOURCES {
                args.push(e);
            }
            conn.query_row(&sql, args.as_slice(), |r| r.get::<_, i64>(0))? > 0
        }
        None => false,
    };
    Ok(BinderStatus { catalog_changed: printed.is_some() && at_print != now_cat, printed_at: printed, changed_since, reports_changed })
}

pub fn mark_printed(conn: &Connection) -> Result<(), DbError> {
    let now = crate::db::now_iso();
    super::set_meta(conn, "binder_printed_at", &now)?;
    let cat: Option<String> = conn.query_row("SELECT value FROM app_meta WHERE key = 'catalog_version'", [], |r| r.get(0)).optional()?;
    super::set_meta(conn, "binder_catalog", &cat.unwrap_or_default())?;
    crate::db::log_change(conn, "binder", None, "exported", "Binder printed or saved for printing")?;
    Ok(())
}

/// The digest's reprint prompt.
pub fn reminder(conn: &Connection) -> Result<Option<Reminder>, DbError> {
    let s = status(conn)?;
    let Some(at) = s.printed_at else { return Ok(None) };
    if s.changed_since.is_empty() && !s.catalog_changed && !s.reports_changed {
        return Ok(None);
    }
    let mut what: Vec<String> = s.changed_since.iter().take(5).cloned().collect();
    if s.changed_since.len() > 5 {
        what.push(format!("and {} more", s.changed_since.len() - 5));
    }
    if s.catalog_changed {
        what.push("the catalog was updated".into());
    }
    if s.reports_changed {
        what.push("plans, people or places in the household reports".into());
    }
    Ok(Some(Reminder {
        key: format!("binder:{at}"),
        tier: "info".into(),
        kind: "binder".into(),
        title: "Reprint the binder".into(),
        detail: format!("Changed since it was printed on {}: {}.", &at[..10.min(at.len())], what.join(", ")),
        checklist: vec![],
        since: None,
        new_since_last: false,
        screen: "library".into(),
        product_id: None,
        can_done: false,
        max_snooze_days: crate::rhythm::MAX_SNOOZE_DAYS,
    }))
}

/// Build the binder. `only` limits it to some guides and cards (printing one quick card).
pub fn html(conn: &Connection, only: Option<&[String]>, today: &str) -> Result<String, InvError> {
    let all = guides(conn)?;
    let pick = |g: &&GuideRow| only.is_none_or(|o| o.contains(&g.id));
    let cards: Vec<&GuideRow> = all.iter().filter(|g| g.kind == "quick_card").filter(pick).collect();
    let steps: Vec<&GuideRow> = all.iter().filter(|g| g.kind == "guide").filter(pick).collect();
    let notes: Vec<&GuideRow> = all.iter().filter(|g| matches!(g.kind.as_str(), "note" | "recipe" | "document")).filter(pick).collect();
    let manuals: Vec<&GuideRow> = all.iter().filter(|g| g.kind == "manual").filter(pick).collect();
    let herb_rows = if only.is_some() { vec![] } else { herbs(conn)? };
    let (danger, plants): (Vec<_>, Vec<_>) = herb_rows.iter().partition(|h| h.dangerous);

    // Number every section first, so cross-references can point forward.
    let mut num: HashMap<String, usize> = HashMap::new();
    let mut n = 0;
    for id in cards.iter().map(|g| &g.id).chain(steps.iter().map(|g| &g.id)).chain(danger.iter().map(|h| &h.id)).chain(plants.iter().map(|h| &h.id)).chain(notes.iter().map(|g| &g.id)) {
        n += 1;
        num.insert(id.clone(), n);
    }
    let see = |id: &str| num.get(id).map(|n| format!(" (see §{n})")).unwrap_or_default();

    let mut out = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Adjuvandum binder</title><style>{STYLE}</style></head><body>"
    );
    if only.is_none() {
        out.push_str(&format!(
            "<h1>Adjuvandum binder</h1><p>Printed {today}. Sections are numbered; \"see §12\" points to section 12.</p>\
             <p class=\"note\"><strong>Safety.</strong> The app and this binder never confirm a plant or mushroom as safe. \
             {} Never forage carrot-family plants. Log a mushroom find only after the identification checklist (§{}).</p>",
            super::photos::NEVER_PROOF,
            cards.iter().find(|c| c.title.starts_with("Mushroom")).and_then(|c| num.get(&c.id)).map(|n| n.to_string()).unwrap_or("—".into())
        ));
        out.push_str("<h2>Contents</h2><div class=\"toc\">");
        for (label, list) in [("Quick cards", &cards), ("Guides", &steps)] {
            if !list.is_empty() {
                out.push_str(&format!("<div><strong>{label}</strong></div>"));
            }
            for g in list.iter() {
                out.push_str(&format!("<div>§{} {}</div>", num[&g.id], esc(&g.title)));
            }
        }
        if !danger.is_empty() {
            out.push_str(&format!("<div><strong>Know on sight</strong>: §{}–§{}</div>", num[&danger[0].id], num[&danger[danger.len() - 1].id]));
        }
        if !plants.is_empty() {
            out.push_str(&format!("<div><strong>Herbs and fungi</strong>: §{}–§{}</div>", num[&plants[0].id], num[&plants[plants.len() - 1].id]));
        }
        for g in &notes {
            out.push_str(&format!("<div>§{} {}</div>", num[&g.id], esc(&g.title)));
        }
        out.push_str("</div>");
        // The household's own reports come first after the contents: they are what a grid-down day needs most.
        out.push_str("<p class=\"note\"><strong>Household reports</strong>, next: Emergency plans and drills; Readiness dashboard; Inventory by location; Medicines and medical safety.</p>");
        for key in BINDER_REPORTS {
            let r = crate::reports::build::build(conn, key, today)?;
            out.push_str(&crate::reports::html_body(&r));
        }
    }

    let guide_links = |gid: &str| -> Result<String, InvError> {
        let g = guide(conn, gid)?;
        let needs: Vec<String> =
            g.links.iter().filter(|l| l.link_type == "needs").map(|l| format!("{}{}", esc(&l.other_name), see(&l.other_id))).collect();
        Ok(if needs.is_empty() { String::new() } else { format!("<p><strong>Needs:</strong> {}</p>", needs.join("; ")) })
    };
    let source = |g: &super::Guide| {
        let s = g.row.source.clone().unwrap_or_default();
        let u = g.source_url.clone().map(|u| format!(" — {}", esc(&u))).unwrap_or_default();
        format!("<p class=\"src\">Source: {}{u}</p>", esc(&s))
    };

    for c in &cards {
        let g = guide(conn, &c.id)?;
        out.push_str(&format!("<section class=\"card\"><h2><span class=\"n\">§{}</span>{}</h2>", num[&c.id], esc(&g.row.title)));
        out.push_str(&paras(g.body.as_deref().unwrap_or("")));
        if !g.steps.is_empty() {
            out.push_str(&format!("<ol>{}</ol>", g.steps.iter().map(|s| format!("<li>{}</li>", esc(s))).collect::<String>()));
        }
        out.push_str(&guide_links(&c.id)?);
        out.push_str(&source(&g));
        out.push_str("</section>");
    }
    if !steps.is_empty() {
        out.push_str("<h2 style=\"break-before: page\">Guides</h2>");
    }
    for s in &steps {
        let g = guide(conn, &s.id)?;
        out.push_str(&format!("<section><h3><span class=\"n\">§{}</span>{}</h3>", num[&s.id], esc(&g.row.title)));
        if let Some(sum) = &g.row.summary {
            out.push_str(&format!("<p><em>{}</em></p>", esc(sum)));
        }
        out.push_str(&paras(g.body.as_deref().unwrap_or("")));
        out.push_str(&format!("<ol>{}</ol>", g.steps.iter().map(|s| format!("<li>{}</li>", esc(s))).collect::<String>()));
        if !g.practice_checklist.is_empty() {
            out.push_str(&format!(
                "<p><strong>Practice (for sign-off):</strong></p><ul>{}</ul>",
                g.practice_checklist.iter().map(|s| format!("<li>☐ {}</li>", esc(s))).collect::<String>()
            ));
        }
        out.push_str(&guide_links(&s.id)?);
        out.push_str(&source(&g));
        out.push_str("</section>");
    }
    for (title, list) in [("Know on sight: dangerous plants and deadly fungi", &danger), ("Herbs and fungi", &plants)] {
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!("<h2 style=\"break-before: page\">{title}</h2>"));
        for h in list.iter() {
            let p = super::herb_page(conn, &h.id, None)?;
            let class = if h.dangerous { " class=\"danger\"" } else { "" };
            out.push_str(&format!("<section{class}><h3><span class=\"n\">§{}</span>{}</h3>", num[&h.id], esc(&p.name)));
            let sci = if p.scientific.is_empty() { String::new() } else { format!(" <em>{}</em>", esc(&p.scientific.join(", "))) };
            out.push_str(&format!("<p>{}{sci}. {}</p>", esc(p.what.as_deref().unwrap_or("")), esc(p.group.as_deref().unwrap_or(""))));
            if let Some(w) = &p.gates.look_alike {
                let refs: Vec<String> = p.look_alikes.iter().map(|l| format!("{}{}", esc(&l.name), see(&l.id))).collect();
                let refs = if refs.is_empty() { String::new() } else { format!(" Look-alikes: {}.", refs.join("; ")) };
                out.push_str(&format!("<p><strong>Look-alike warning:</strong> {}.{refs}</p>", esc(w)));
            }
            if p.gates.carrot_family {
                out.push_str("<p><strong>Carrot family: never forage.</strong> Bought or garden-grown only.</p>");
            }
            if let Some(c) = &p.cautions {
                out.push_str(&format!("<p><strong>Cautions:</strong> {}</p>", esc(c)));
            }
            if let Some(a) = &p.avoid_for {
                out.push_str(&format!("<p><strong>Avoid for:</strong> {}</p>", esc(a)));
            }
            if !h.dangerous {
                if let Some(c) = p.tier1.first() {
                    out.push_str(&format!("<div class=\"tier\"><strong>Tier 1, clinical evidence:</strong> {}</div>", esc(&c.text)));
                }
                let t2: Vec<String> = p.tier2.iter().filter(|c| c.label != "Tier 2 sources").map(|c| format!("{}: {}", esc(&c.label), esc(&c.text))).collect();
                if !t2.is_empty() {
                    out.push_str(&format!("<div class=\"tier\"><strong>Tier 2, traditional and field use:</strong> {}</div>", t2.join(" · ")));
                }
            }
            for (k, v) in p.facts.iter().filter(|(k, _)| k.starts_with("Where") || k == "Spore print" || k == "Grows on" || k == "Season") {
                out.push_str(&format!("<p><strong>{}:</strong> {}</p>", esc(k), esc(v)));
            }
            out.push_str(&format!("<p class=\"src\">Source: {}</p></section>", esc(p.source.as_deref().unwrap_or(""))));
        }
    }
    if !notes.is_empty() {
        out.push_str("<h2 style=\"break-before: page\">Household notes, recipes and documents</h2>");
    }
    for nrow in &notes {
        let g = guide(conn, &nrow.id)?;
        out.push_str(&format!("<section><h3><span class=\"n\">§{}</span>{}</h3>", num[&nrow.id], esc(&g.row.title)));
        out.push_str(&paras(g.body.as_deref().unwrap_or("")));
        if !g.steps.is_empty() {
            out.push_str(&format!("<ol>{}</ol>", g.steps.iter().map(|s| format!("<li>{}</li>", esc(s))).collect::<String>()));
        }
        if let Some(f) = &g.file_name {
            out.push_str(&format!("<p class=\"src\">Document kept in the app: {}</p>", esc(f)));
        }
        out.push_str("</section>");
    }
    if !manuals.is_empty() && only.is_none() {
        out.push_str("<h2>Manuals kept in the app</h2><ul>");
        for m in &manuals {
            out.push_str(&format!("<li>{} — {}</li>", esc(&m.title), esc(m.source.as_deref().unwrap_or(""))));
        }
        out.push_str("</ul>");
    }
    out.push_str("</body></html>");
    Ok(out)
}
