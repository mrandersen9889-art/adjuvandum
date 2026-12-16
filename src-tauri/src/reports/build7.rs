//! Reports › Stewardship (author, 2026-11-30; docs/proposals/stewards-ledger.md §9): the statement of
//! position, the statement of flows, reconciliation, and the steward's report. Built on
//! crate::stewardship; the count and the close are done from the Reconciliation and Steward's report.

use super::build::{base, d1};
use super::{rec, Report, Section, Table};
use crate::inventory::InvError;
use crate::stewardship::{self as st};
use rusqlite::Connection;

fn n(x: f64) -> String {
    crate::community::table::trim_num(x)
}

fn delta(now: f64, then: Option<f64>) -> String {
    match then {
        Some(t) if (now - t).abs() > 1e-9 => format!("{}{}", if now > t { "+" } else { "" }, n(now - t)),
        Some(_) => "no change".into(),
        None => "—".into(),
    }
}

/// The period being reported: the one to close next.
fn period(conn: &Connection, today: &str) -> Result<(String, String, String), InvError> {
    st::next_period(conn, today)
}

pub fn position(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("s_position", today, "What the household holds today, beside the last close: stores, water, money, skills and ties.")?;
    let home = crate::money::household(conn)?;
    let money = |c: i64| crate::money::fmt(c, None, &home);
    let f = st::figures(conn, today)?;
    let last = st::closes(conn)?.into_iter().next();
    let was = last.as_ref().map(|c| &c.snapshot);
    let mut t = Table::new(&["Account", "Now", "At the last close", "Change"], &[false, true, true, false]);
    let mut row = |name: &str, now: f64, then: Option<f64>, fmt: &dyn Fn(f64) -> String| {
        t.row(vec![name.into(), fmt(now), then.map(fmt).unwrap_or_else(|| "—".into()), delta(now, then)]);
    };
    let plain = |x: f64| n(x);
    let cash = |x: f64| money(x as i64);
    row("Items held (different things on hand)", f.products_held as f64, was.map(|w| w.products_held as f64), &plain);
    row("Replacement value, where costs are known", f.replacement_cents as f64, was.map(|w| w.replacement_cents as f64), &cash);
    row("Items with no cost recorded", f.uncosted_items as f64, was.map(|w| w.uncosted_items as f64), &plain);
    row("Water stored (gallons)", (f.water_gal * 10.0).round() / 10.0, was.map(|w| (w.water_gal * 10.0).round() / 10.0), &plain);
    row("Skill points (Novice 1 … Can teach 4, summed)", f.skill_points as f64, was.map(|w| w.skill_points as f64), &plain);
    row("Vital skills held by two or more", f.vital_skills_redundant as f64, was.map(|w| w.vital_skills_redundant as f64), &plain);
    row("Vital skills held by anyone", f.vital_skills_held as f64, was.map(|w| w.vital_skills_held as f64), &plain);
    row("Role ladder steps reached", f.ladder_steps as f64, was.map(|w| w.ladder_steps as f64), &plain);
    row("Households paired", f.households_paired as f64, was.map(|w| w.households_paired as f64), &plain);
    row("In the Fellowship", f.fellowship as f64, was.map(|w| w.fellowship as f64), &plain);
    row("Ties with trust confirmed this year", f.trust_current as f64, was.map(|w| w.trust_current as f64), &plain);
    row("Owed to us (promised, not yet given)", f.owed_to_us as f64, was.map(|w| w.owed_to_us as f64), &plain);
    row("Owed by us", f.owed_by_us as f64, was.map(|w| w.owed_by_us as f64), &plain);
    r.sections.push(Section {
        title: "Position".into(),
        note: Some(match &last {
            Some(c) => format!("Compared with the close of {} to {} ({}).", c.period_from, c.period_to, c.closed_by),
            None => "No period has been closed yet: the first close sets the figures to compare with.".into(),
        }),
        table: Some(t),
        ..Default::default()
    });
    let mut t = Table::new(&["Lifeline", "Days now", "At the last close"], &[false, true, true]);
    for (k, v) in &f.lifelines {
        t.row(vec![k.clone(), d1(*v), was.and_then(|w| w.lifelines.get(k).copied().flatten()).map(|x| d1(Some(x))).unwrap_or_else(|| "—".into())]);
    }
    t.row(vec!["Water".into(), d1(f.water_days), was.and_then(|w| w.water_days).map(|x| d1(Some(x))).unwrap_or_else(|| "—".into())]);
    r.sections.push(Section { title: "Days of coverage".into(), table: Some(t), ..Default::default() });
    if f.uncosted_items > 0 {
        r.need(
            format!("{} items have no cost recorded: the replacement value leaves them out.", f.uncosted_items),
            rec("Add what each cost when you next add stock (or on its page), so the value is complete for insurance.", "inventory", None),
        );
    }
    Ok(r)
}

pub fn flows(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let (kind, from, to) = period(conn, today)?;
    let mut r = base("s_flows", today, "What came in and went out over the period, and whether every item adds up.")?;
    let home = crate::money::household(conn)?;
    let money = |c: i64| crate::money::fmt(c, None, &home);
    let items = st::flows(conn, &from, &to)?;
    let sum = |f: &dyn Fn(&st::ItemFlow) -> f64| items.iter().map(f).sum::<f64>();
    let ins = ["bought", "received", "found", "added"];
    let outs = ["used", "donated", "lent", "spoiled", "expired", "broken", "lost", "stolen", "count_correction"];
    fn word(k: &str) -> &str {
        match k {
        "bought" => "Bought",
        "received" => "Received from other households",
        "found" => "Found in a count",
        "added" => "Added (grown, made, given to us, or entered)",
        "used" => "Used",
        "donated" => "Given away",
        "lent" => "Lent",
        "spoiled" => "Spoiled",
        "expired" => "Past its date",
        "broken" => "Broken",
        "lost" => "Lost or missing",
        "stolen" => "Stolen",
        "count_correction" => "Count corrected (the records were wrong)",
            _ => k,
        }
    }
    let mut t = Table::new(&["", "Units", "Items"], &[false, true, true]);
    for k in ins {
        let u = sum(&|i| i.ins.get(k).copied().unwrap_or(0.0));
        if u > 0.0 {
            t.row(vec![format!("In: {}", word(k)), n(u), items.iter().filter(|i| i.ins.contains_key(k)).count().to_string()]);
        }
    }
    for k in outs {
        let u = sum(&|i| i.outs.get(k).copied().unwrap_or(0.0));
        if u > 0.0 {
            t.row(vec![format!("Out: {}", word(k)), n(u), items.iter().filter(|i| i.outs.contains_key(k)).count().to_string()]);
        }
    }
    r.sections.push(Section {
        title: format!("{} {} to {}", if kind == "quarterly" { "Quarter" } else { "Month" }, from, to),
        note: Some("Units are each item's own (cans, gallons, tablets): added across items only to show the size of each flow.".into()),
        table: Some(t),
        ..Default::default()
    });
    // Item by item: opening + in − out = closing.
    let mut t = Table::new(&["Item", "Category", "Opening", "In", "Out", "Closing", "Unexplained"], &[false, false, true, true, true, true, true]);
    for i in items.iter().filter(|i| !i.ins.is_empty() || !i.outs.is_empty() || i.unexplained != 0.0) {
        t.row(vec![
            i.name.clone(),
            i.category.clone(),
            n(i.opening),
            n(i.ins.values().sum()),
            n(i.outs.values().sum()),
            n(i.closing),
            if i.unexplained == 0.0 { String::new() } else { n(i.unexplained) },
        ]);
    }
    let odd = items.iter().filter(|i| i.unexplained != 0.0).count();
    r.sections.push(Section {
        title: "Item by item".into(),
        note: Some("Opening + in − out = closing. \"Unexplained\" is any change made outside the flows (a quantity edited or an entry deleted).".into()),
        table: (!t.rows.is_empty()).then_some(t),
        lines: if items.iter().all(|i| i.ins.is_empty() && i.outs.is_empty()) { vec!["Nothing came in or went out this period.".into()] } else { vec![] },
    });
    if odd > 0 {
        r.need(
            format!("{odd} item{} changed outside the flows this period.", if odd == 1 { "" } else { "s" }),
            rec("Open each in Inventory and check its history; a count of its place will settle the records.", "inventory", None),
        );
    }
    let s = st::spending(conn, &from, &to)?;
    let mut t = Table::new(&["Money spent on preparedness", "This period", ""], &[false, true, false]);
    for (c, v) in &s.by_category {
        t.row(vec![format!("Stock: {c}"), money(*v), String::new()]);
    }
    t.row(vec!["Tasks (costs recorded when done)".into(), money(s.tasks_cents), String::new()]);
    t.row(vec!["Repairs (parts bought, bills)".into(), money(s.repairs_cents), String::new()]);
    t.row(vec![
        if s.goals_spent_recorded > 0 { "Goals (money spent where recorded; else planned × progress)".into() } else { "Goals (money planned × progress, an estimate)".into() },
        money(s.goals_cents),
        "all goals, to date".into(),
    ]);
    t.row(vec!["Stock, tasks and repairs, all time".into(), money(s.all_time_cents), String::new()]);
    if let Some(o) = &s.other_currencies {
        t.row(vec!["In other currencies this period (not added in)".into(), o.clone(), String::new()]);
    }
    r.sections.push(Section {
        title: "Money".into(),
        note: Some("For insurance: what preparedness has cost, and (in the Statement of position) what the holdings would cost to replace. Only costs that were recorded are counted.".into()),
        table: Some(t),
        ..Default::default()
    });
    Ok(r)
}

pub fn reconcile(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("s_reconcile", today, "The records against the shelves: counts, the differences found, and those still open.")?;
    let open = st::open_differences(conn)?;
    let mut t = Table::new(&["Item", "Place", "Difference", "Counted on", "State"], &[false, false, true, false, false]);
    for o in &open {
        t.row(vec![
            o.name.clone(),
            o.place.clone().unwrap_or_else(|| "—".into()),
            format!("{}{}", if o.difference > 0.0 { "+" } else { "" }, n(o.difference)),
            o.counted_on.clone(),
            if o.reason == "moved" { "Moved: count the other place".into() } else { "Open".into() },
        ]);
    }
    r.sections.push(Section {
        title: "Differences still open".into(),
        note: Some("Left open at a count: nothing was changed. Settle each with a reason (both heads), or count its place again.".into()),
        lines: if open.is_empty() { vec!["None.".into()] } else { vec![] },
        table: (!open.is_empty()).then_some(t),
    });
    if !open.is_empty() {
        r.need(format!("{} difference{} still open.", open.len(), if open.len() == 1 { "" } else { "s" }), rec("Settle them below, or count their places again.", "reports", None));
    }
    let v = st::variance_by_place(conn)?;
    let mut t = Table::new(&["Place", "Lines counted", "Differed", "Share"], &[false, true, true, true]);
    for (p, c, d) in &v {
        t.row(vec![p.clone(), c.to_string(), d.to_string(), format!("{:.0}%", if *c > 0 { *d as f64 * 100.0 / *c as f64 } else { 0.0 })]);
    }
    r.sections.push(Section {
        title: "Where records and shelves drift".into(),
        note: Some("From every posted count: the places that differ most are the habits to fix.".into()),
        lines: if v.is_empty() { vec!["No count posted yet.".into()] } else { vec![] },
        table: (!v.is_empty()).then_some(t),
    });
    Ok(r)
}

pub fn report(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let (kind, from, to) = period(conn, today)?;
    let mut r = base("s_report", today, "One page for the binder: how the household was kept this period, for both heads to close together.")?;
    let home = crate::money::household(conn)?;
    let money = |c: i64| crate::money::fmt(c, None, &home);
    let f = st::figures(conn, today)?;
    let last = st::closes(conn)?.into_iter().next();
    let items = st::flows(conn, &from, &to)?;
    let out = |k: &str| items.iter().map(|i| i.outs.get(k).copied().unwrap_or(0.0)).sum::<f64>();
    let used = out("used");
    let waste = out("spoiled") + out("expired") + out("lost") + out("stolen") + out("broken");
    let s = st::spending(conn, &from, &to)?;
    let open = st::open_differences(conn)?;
    let mut lines = vec![
        format!("{} {} to {}.", if kind == "quarterly" { "Quarter" } else { "Month" }, from, to),
        format!(
            "Holds {} different items; replacement value {} where costs are known{}.",
            f.products_held,
            money(f.replacement_cents),
            if f.uncosted_items > 0 { format!(" ({} with no cost recorded)", f.uncosted_items) } else { String::new() }
        ),
        format!("Water: {} gallons, {} days.", n((f.water_gal * 10.0).round() / 10.0), d1(f.water_days)),
        format!(
            "Waste: {} units spoiled, past date, broken, lost or stolen, against {} used{}.",
            n(waste),
            n(used),
            if used + waste > 0.0 { format!(" ({:.0}% of what left the stores)", waste * 100.0 / (used + waste)) } else { String::new() }
        ),
        format!("Given away: {} units; lent: {} units.", n(out("donated")), n(out("lent"))),
        format!(
            "Money spent this period: {} on stock, {} on tasks, {} on repairs{}.",
            money(s.stock_cents),
            money(s.tasks_cents),
            money(s.repairs_cents),
            s.other_currencies.as_ref().map(|o| format!("; and in other currencies, {o}")).unwrap_or_default()
        ),
        format!("Skills: {} points; {} of {} vital skills held by two or more; {} role ladder steps reached.", f.skill_points, f.vital_skills_redundant, f.vital_skills_held, f.ladder_steps),
        format!("Ties: {} households paired, {} in the Fellowship, trust confirmed this year with {}.", f.households_paired, f.fellowship, f.trust_current),
        format!("Still owed: {} to us, {} by us. Count differences still open: {}.", f.owed_to_us, f.owed_by_us, open.len()),
    ];
    if let Some(c) = &last {
        lines.push(format!("Last closed {} by {}{}", c.closed_on, c.closed_by, c.note.as_ref().map(|nn| format!(": \"{nn}\"")).unwrap_or_else(|| ".".into())));
    }
    r.sections.push(Section { title: "This period".into(), lines, ..Default::default() });
    let mut t = Table::new(&["Period", "Closed", "By", "Items", "Value", "Water (gal)", "Skill points", "Note"], &[false, false, false, true, true, true, true, false]);
    for c in st::closes(conn)? {
        t.row(vec![
            format!("{} to {}", c.period_from, c.period_to),
            c.closed_on,
            c.closed_by,
            c.snapshot.products_held.to_string(),
            money(c.snapshot.replacement_cents),
            n((c.snapshot.water_gal * 10.0).round() / 10.0),
            c.snapshot.skill_points.to_string(),
            c.note.unwrap_or_default(),
        ]);
    }
    r.sections.push(Section {
        title: "Periods closed".into(),
        note: Some("The household's own history of its stewardship.".into()),
        lines: if t.rows.is_empty() { vec!["None closed yet.".into()] } else { vec![] },
        table: (!t.rows.is_empty()).then_some(t),
    });
    if crate::emergency::is_active(conn) {
        r.need("An emergency is declared: the close waits until it is over.".to_string(), rec("Use the quick check of the vital things instead (Reconciliation).", "reports", None));
    }
    Ok(r)
}

/// Budget, in every resource (author, 2026-11-17 and 2026-11-30; stewards-ledger.md §4): hours, money,
/// stores and goodwill for the Stewardship period. The budget is Goals › Monthly capacity × the months.
pub fn budget(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("s_budget", today, "A budget means every resource, not only money: hours of work, money where it still works, the stores, and goodwill with neighbors.")?;
    let home = crate::money::household(conn)?;
    let money = |c: f64| crate::money::fmt(c.round() as i64, None, &home);
    let b = st::budget::budget(conn, today)?;
    let period = format!("{} {} to {}", if b.kind == "quarterly" { "Quarter" } else { "Month" }, b.from, b.to);
    let mut t = Table::new(&["Resource", "Budget", "The goals ask", "Recorded", ""], &[false, true, true, true, false]);
    let hrs = |x: f64| format!("{} hours", n((x * 10.0).round() / 10.0));
    t.row(vec![
        "Time and labor".into(),
        b.hours.budget.map(hrs).unwrap_or_else(|| "—".into()),
        hrs(b.hours.asked),
        hrs(b.hours.used),
        st::budget::verdict(&b.hours).into(),
    ]);
    t.row(vec!["Money".into(), b.money.budget.map(money).unwrap_or_else(|| "—".into()), money(b.money.asked), money(b.money.used), st::budget::verdict(&b.money).into()]);
    let mut lines = vec![
        format!("Hours recorded: {} on tasks (where the hours were noted), {} helping others.", hrs(b.hours_tasks), hrs(b.hours_help)),
        "Money recorded: stock bought, task costs and repairs, in this household's currency.".into(),
    ];
    if let Some(o) = &b.money_other {
        lines.push(format!("Also spent in other currencies (not added in): {o}."));
    }
    if b.hours.budget.is_none() || b.money.budget.is_none() {
        r.need("No budget is set for hours or money.", rec("Set the monthly capacity (money and hours) on Goals: it is the budget for each period.", "goals", None).tier(3));
    }
    for (name, l) in [("Hours", &b.hours), ("Money", &b.money)] {
        if let Some(bud) = l.budget {
            if l.used > bud + 1e-9 {
                r.need(format!("{name}: more was used this period than budgeted."), rec("Look at what took more than planned, and either raise the budget or trim the goals.", "goals", None).tier(3));
            } else if l.asked > bud + 1e-9 {
                r.need(format!("{name}: the active goals ask more than the budget."), rec("Pause or stretch a goal, or raise the monthly capacity.", "goals", None).tier(3));
            }
        }
    }
    r.sections.push(Section { title: format!("Hours and money: {period}"), note: Some("The budget is Goals › Monthly capacity for each month of the period; what the goals ask is their monthly share.".into()), lines, table: Some(t) });

    // Stores
    let mut s = Table::new(&["Item", "Planned use", "Used", ""], &[false, true, true, false]);
    let mut over = 0;
    for x in &b.stores {
        let flag = if x.used > x.planned * (1.0 + st::budget::OVER_SHARE) + 1e-9 {
            over += 1;
            "More than planned"
        } else if x.used + 1e-9 < x.planned * (1.0 - st::budget::OVER_SHARE) {
            "Less than planned"
        } else {
            "About as planned"
        };
        s.row(vec![x.name.clone(), format!("{} {}", n((x.planned * 10.0).round() / 10.0), x.unit), format!("{} {}", n((x.used * 10.0).round() / 10.0), x.unit), flag.into()]);
    }
    let mut sl = vec![];
    if !b.stores_unplanned.is_empty() {
        sl.push(format!("Used with no expected use set (not budgeted): {}.", b.stores_unplanned.join(", ")));
    }
    sl.push(if b.below_target.is_empty() { "Every lifeline is at or above the household's target.".into() } else { format!("Below the target now: {}.", b.below_target.join(", ")) });
    if over > 0 {
        r.need(format!("{over} item{} used more than planned this period.", if over == 1 { " was" } else { "s were" }), rec("Check each one's expected use on its page: the plan or the habit may need changing.", "inventory", None).tier(3));
    }
    r.sections.push(Section {
        title: "Stores".into(),
        note: Some("Planned use is each item's expected use per week (its Planning card) over the period's weeks. Used is what was taken out as used.".into()),
        lines: sl,
        table: if b.stores.is_empty() { None } else { Some(s) },
    });

    // Goodwill
    r.sections.push(Section {
        title: "Goodwill".into(),
        note: Some("Counted to see that it is given and kept up, never as a debt between neighbors.".into()),
        lines: vec![
            format!("Help given {} time{}, received {} time{}; {} gift{} given.", b.help_given, if b.help_given == 1 { "" } else { "s" }, b.help_received, if b.help_received == 1 { "" } else { "s" }, b.gifts, if b.gifts == 1 { "" } else { "s" }),
            format!("Can be given now without going under the floor (the compassion budget): {} item{}.", b.givable_now, if b.givable_now == 1 { "" } else { "s" }),
        ],
        table: None,
    });
    Ok(r)
}
