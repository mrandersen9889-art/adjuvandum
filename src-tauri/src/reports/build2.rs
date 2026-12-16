//! The other eleven reports (Phase 8, step 4). Each reads what the screens
//! already compute, so a report never disagrees with its screen.

use super::build::{base, d1};
use super::{rec, trend, Report, Section, Table};
use crate::inventory::{parse_date, InvError};
use rusqlite::Connection;
use std::collections::BTreeMap;

fn n2(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

fn add_days(today: &str, n: i64) -> Result<String, InvError> {
    Ok((parse_date(today)? + time::Duration::days(n)).to_string())
}

fn section(title: &str, note: Option<&str>, table: Table, empty: &str) -> Section {
    if table.rows.is_empty() {
        Section { title: title.into(), note: Some(note.map(|n| format!("{n} {empty}")).unwrap_or_else(|| empty.into())), ..Default::default() }
    } else {
        Section { title: title.into(), note: note.map(String::from), table: Some(table), ..Default::default() }
    }
}

// ------------------------------------------------- Hunker-Down Test and Emergency

pub fn testrun(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("testrun", today, "How long every system lasts in each scenario tested, the weak points, what can be given, and what to fix first.")?;
    let st = crate::emergency::state(conn)?;
    if st.active {
        let rations = crate::emergency::rations(conn, today)?;
        r.recommend(rec("Work from Emergency home: the plan's steps, rations and who to call.", "emergency", None));
        r.exceptions.push(format!(
            "Emergency in progress: {}, day {} of {}. Food lasts {} days at {} rations; water {} days.",
            st.scenario_name,
            rations.day,
            st.expected_days,
            d1(if rations.level == "reduced" { rations.food_days_reduced } else { rations.food_days }),
            rations.level,
            d1(rations.water_days)
        ));
    }
    // The latest run of each scenario.
    let mut latest: Vec<crate::testrun::SavedRun> = vec![];
    for s in crate::testrun::saved(conn)? {
        if !latest.iter().any(|x| x.scenario == s.scenario) {
            latest.push(s);
        }
    }
    let mut t = Table::new(&["Scenario", "Length", "Run", "First failure", "Set by"], &[false, false, false, true, false]);
    for s in &latest {
        t.row(vec![
            s.scenario_name.clone(),
            s.duration_label.clone(),
            s.run_on.clone(),
            s.first_failure.map(|d| format!("day {d:.0}")).unwrap_or_else(|| "none in the run".into()),
            s.limiting.clone().unwrap_or_default(),
        ]);
        if let Some(d) = s.first_failure {
            let what = s.limiting.as_deref().unwrap_or("something");
            r.need(
                format!("{} ({}): {what} first fails on day {d:.0}.", s.scenario_name, s.duration_label),
                rec(format!("Push back the first failure in {}: strengthen {what}, then run the test again.", s.scenario_name), "testrun", Some(format!("{}: {what} lasts the whole {}", s.scenario_name, s.duration_label))).kind("pathway").tier(1),
            );
        }
    }
    r.sections.push(section("How long every system lasts", Some("The latest run of each scenario, likely case."), t, "No Hunker-Down Test has been run yet."));
    if let Some(s) = latest.first() {
        let res = crate::testrun::get(conn, &s.id)?;
        r.sections.push(Section { title: format!("Limits in order: {}", s.scenario_name), lines: res.limits.clone(), ..Default::default() });
        let mut t = Table::new(&["What runs out", "Lifeline", "Likely day", "Best", "Worst"], &[false, false, true, true, true]);
        for f in &res.failures {
            t.row(vec![f.name.clone(), f.lifeline.clone(), f.day.to_string(), f.best.map(|x| x.to_string()).unwrap_or_else(|| "lasts".into()), f.worst.map(|x| x.to_string()).unwrap_or_else(|| "lasts".into())]);
        }
        r.sections.push(section("Weak points", None, t, "Nothing runs out within the run."));
        let open: Vec<String> = res.actions.iter().filter(|a| !s.approved.contains(&a.key)).map(|a| format!("{} (need tier {})", a.title, a.maslow_tier)).collect();
        r.sections.push(Section {
            title: "What to fix first".into(),
            note: Some("Suggested actions from the latest run not yet made goals.".into()),
            lines: if open.is_empty() { vec!["All suggested actions are already goals.".into()] } else { open },
            ..Default::default()
        });
    }
    let g = crate::rhythm::giving::giving(conn, today)?;
    let mut lines = vec![format!("Floor: {} days kept before anything is given.", n2(g.floor_days))];
    lines.extend(g.surplus.iter().filter(|x| x.givable > 0.0).map(|x| format!("{}: {} {} givable", x.name, n2(x.givable), x.unit)));
    r.sections.push(Section { title: "Givable now".into(), lines, ..Default::default() });
    Ok(r)
}

// ------------------------------------------------------------ nutrition

pub fn nutrition(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("nutrition", today, "What the stored food covers: calories and macros (headline A), vitamins and minerals (headline B), and fat quality.")?;
    let x = crate::readiness::compute(conn, today)?;
    let target = x.target_days as f64;
    for (label, h) in [("Calories and macros", &x.shelf_stable.calories_and_macros), ("Vitamins and minerals", &x.shelf_stable.micros)] {
        if let (Some(d), Some(l)) = (h.days, &h.limiting) {
            if d < target {
                r.need(
                    format!("{label}: {} days, limited by {l}, under the {} day target.", d1(Some(d)), x.target_days),
                    rec(format!("Add foods rich in {l}: it is what limits the food days."), "readiness", Some(format!("Food: {l} for {} days", x.target_days))).kind("stock").tier(1),
                );
            }
        }
    }
    if !x.unknown_servings.is_empty() {
        r.need(
            format!("Servings per container missing, so not counted: {}.", x.unknown_servings.join(", ")),
            rec("Enter servings per container from each label (the item's Edit details).", "inventory", None),
        );
    }
    for l in x.limits.iter().filter(|l| l.over) {
        r.need(
            format!("{}: {} {} a day from storage, over the limit of {} ({}).", l.name, n2(l.per_day), l.unit, l.limit.map(n2).unwrap_or_default(), l.basis),
            rec(format!("Balance the stores so {} stays under its upper limit: store other foods beside the ones heavy in it.", l.name), "readiness", None),
        );
    }
    let mut t = Table::new(&["Headline", "Shelf-stable days", "Reduced", "With power days", "Limited by"], &[false, true, true, true, false]);
    for (label, a, b) in [
        ("A: calories and macros", &x.shelf_stable.calories_and_macros, &x.with_power.calories_and_macros),
        ("B: vitamins and minerals", &x.shelf_stable.micros, &x.with_power.micros),
    ] {
        t.row(vec![label.into(), d1(a.days), d1(a.reduced_days), d1(b.days), a.limiting.clone().unwrap_or_default()]);
    }
    r.sections.push(Section { title: "Headlines".into(), note: Some("Shelf-stable food lasts without power; \"with power\" adds the fridge and freezer.".into()), table: Some(t), ..Default::default() });
    let mut t = Table::new(&["Nutrient", "Days", "Reduced rations", "Foods with data"], &[false, true, true, false]);
    let mut rows: Vec<&crate::readiness::NutrientDays> = x.shelf_stable.nutrients.iter().collect();
    rows.sort_by(|a, b| a.days.unwrap_or(f64::MAX).partial_cmp(&b.days.unwrap_or(f64::MAX)).unwrap());
    for n in rows {
        t.row(vec![n.name.clone(), d1(n.days), d1(n.reduced_days), format!("{} of {}{}", n.of - n.no_data, n.of, if n.scored { "" } else { " (too few to score)" })]);
    }
    r.sections.push(section("Each nutrient, shortest first", None, t, "No food recorded yet."));
    let f = &x.fat_quality;
    r.sections.push(Section {
        title: "Fat quality".into(),
        lines: vec![
            format!("Saturated fat: {}% of calories (Dietary Guidelines: under 10%).", f.saturated_pct.map(|v| format!("{:.0}", v)).unwrap_or_else(|| "—".into())),
            format!("Omega-6 to omega-3: {}.", f.omega6_to_3.map(|v| format!("{:.1} to 1", v)).unwrap_or_else(|| "—".into())),
            format!("Foods with fat data: {} of {}.", f.with_data, f.of),
        ],
        ..Default::default()
    });
    balance_sections(&mut r, &crate::readiness::balance::compute(conn, today)?);
    r.trend = trend(conn, "Food days, month by month", "days", &[("Normal rations", &|s| s.food_days), ("Reduced rations", &|s| s.food_days_reduced)])?;
    r.sources.push("USDA FoodData Central (reference foods); Health Canada / NASEM Dietary Reference Intakes, including the Tolerable Upper Intake Levels (2025-11-19); Dietary Guidelines for Americans 2020-2025.".into());
    r.sources.push("What too little or too much can cause: MedlinePlus health encyclopedia, U.S. National Library of Medicine (general information, not medical advice).".into());
    Ok(r)
}

/// Nutrition balance (author, 2026-12-07, parts a to d): each person's needs and limits, short and over
/// nutrients, the foods behind each, and what each can cause. See readiness::balance.
fn balance_sections(r: &mut Report, b: &crate::readiness::balance::Balance) {
    use crate::readiness::balance::{Effect, NutrientBalance};
    let amt = |x: f64| if x >= 100.0 { format!("{:.0}", x) } else if x >= 10.0 { format!("{:.1}", x) } else { format!("{:.2}", x) };
    let cause = |e: &Option<Effect>, little: bool| -> String {
        let Some(e) = e else { return "No MedlinePlus article for this nutrient, so no line is given.".into() };
        match if little { &e.too_little } else { &e.too_much } {
            Some(t) => format!("{} ({}, {}, reviewed {}.)", t, e.source.publisher, e.source.title, e.source.reviewed),
            None => format!("{} gives no line for this.", e.source.title),
        }
    };
    if b.nutrients.is_empty() {
        r.sections.push(Section {
            title: "Each person, eating from storage".into(),
            lines: vec!["Shown once there is food with calories on hand and a household with energy needs (Household: birth date, sex, height, weight).".into()],
            ..Default::default()
        });
        return;
    }
    // (d) Each person: what the store gives them a day at their energy need, against their need and limit.
    let mut head: Vec<String> = vec!["Nutrient".into()];
    head.extend(b.people.iter().cloned());
    head.push("Household".into());
    let hs: Vec<&str> = head.iter().map(String::as_str).collect();
    let mut t = Table::new(&hs, &vec![false; hs.len()]);
    for n in &b.nutrients {
        let mut row = vec![format!("{} ({})", n.name, n.unit)];
        for p in &n.people {
            row.push(format!(
                "{} of {}{}{}{}",
                amt(p.intake),
                p.need.map(amt).unwrap_or_else(|| "—".into()),
                p.pct.map(|x| format!(" ({:.0}%)", x)).unwrap_or_default(),
                p.ul.map(|u| format!("; limit {}", amt(u))).unwrap_or_default(),
                if p.over { " OVER" } else if p.pct.is_some_and(|x| x < 100.0) { " short" } else { "" }
            ));
        }
        row.push(format!("{}{}", n.pct.map(|x| format!("{:.0}% of need", x)).unwrap_or_else(|| "—".into()), if n.foods_with_data < n.foods { format!("; {} of {} foods have data", n.foods_with_data, n.foods) } else { String::new() }));
        t.row(row);
    }
    let mut note = "Eating from storage at each person's energy need: what they would take in a day, against their own need (RDA or AI) and upper limit (UL). Short is under 100% of need; OVER is above the limit.".to_string();
    if !b.left_out.is_empty() {
        note.push_str(&format!(" Not shown, no energy need yet: {}.", b.left_out.join(", ")));
    }
    r.sections.push(section("Each person, eating from storage", Some(note.as_str()), t, "No food recorded yet."));

    // (a) and (c): short nutrients, the foods that fix them, and what too little can cause.
    let short: Vec<&NutrientBalance> = b.nutrients.iter().filter(|n| n.short && n.key != "sodium_mg").collect();
    let mut lines = vec![];
    for n in &short {
        let on_hand = if n.richest_on_hand.is_empty() {
            "Nothing on hand has it.".to_string()
        } else {
            format!(
                "Richest on hand: {}.",
                n.richest_on_hand.iter().map(|f| format!("{}, {} {} a serving ({:.0}% of the household's day)", f.name, amt(f.amount), n.unit, f.pct_of_need.unwrap_or(0.0))).collect::<Vec<_>>().join("; ")
            )
        };
        let buy = if n.to_buy.is_empty() { String::new() } else { format!(" To buy (USDA, per 100 g): {}.", n.to_buy.iter().map(|f| format!("{} {}", f.name, amt(f.amount))).collect::<Vec<_>>().join("; ")) };
        lines.push(format!("{}: {:.0}% of the household's need. {}{} Too little can cause: {}", n.name, n.pct.unwrap_or(0.0), on_hand, buy, cause(&n.effect, true)));
        r.need(
            format!("{}: the stored food gives {:.0}% of the household's daily need.", n.name, n.pct.unwrap_or(0.0)),
            rec(format!("Store more food rich in {}: eat more of what is on hand that has it, or buy some (see the report).", n.name.to_lowercase()), "inventory", None).kind("stock"),
        );
    }
    r.sections.push(Section {
        title: "Short: the foods that fix it".into(),
        note: Some("Each nutrient the stored food gives less than the household needs, the foods on hand richest in it, foods to buy, and what too little can cause. General information, not medical advice.".into()),
        lines: if lines.is_empty() { vec!["No nutrient is short, among the foods with data.".into()] } else { lines },
        ..Default::default()
    });

    // (b) and (c): over an upper limit, the foods that supply it, and what too much can cause.
    let mut lines = vec![];
    for n in b.nutrients.iter().filter(|n| !n.over.is_empty()) {
        let worst: Vec<String> = n.people.iter().filter(|p| p.over).map(|p| format!("{} ({} {} a day; limit {})", p.name, amt(p.intake), n.unit, p.ul.map(amt).unwrap_or_default())).collect();
        let from = n.biggest_sources.iter().map(|f| format!("{} ({:.0}%)", f.name, f.share.unwrap_or(0.0))).collect::<Vec<_>>().join("; ");
        lines.push(format!(
            "{}: over the upper limit for {}. Most of it comes from: {}. Eat less of these, or spread them out: not every day, and beside foods with little {}. Too much can cause: {}",
            n.name,
            worst.join(", "),
            from,
            n.name.to_lowercase(),
            cause(&n.effect, false)
        ));
        r.need(
            format!("{}: eating from storage would put {} over the upper limit.", n.name, n.over.join(", ")),
            rec(format!("Balance the stores so {} stays under its upper limit: eat less of {}, or spread it out.", n.name, n.biggest_sources.first().map(|f| f.name.as_str()).unwrap_or("the foods richest in it")), "readiness", None),
        );
    }
    let forms: Vec<String> = b.nutrients.iter().filter_map(|n| n.ul_form.as_ref().map(|f| format!("{}: {}", n.name, f))).collect();
    if lines.is_empty() {
        lines.push("No one is over an upper limit, among the foods with data.".into());
    }
    lines.push(format!("Not compared: {}", forms.join(" ")));
    r.sections.push(Section {
        title: "Over an upper limit: what supplies it".into(),
        note: Some("An upper limit (UL) is the most a day likely to pose no risk of harm; it is not a target. Supplements are left out here (see Limits for folic acid).".into()),
        lines,
        ..Default::default()
    });
}

// ------------------------------------------------------------ expiry

pub fn expiry(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("expiry", today, "What expires in the next 30, 90 and 365 days, what to use or give first, and what has been wasted.")?;
    let to = add_days(today, 365)?;
    let rows: Vec<(String, String, f64, String, Option<String>, String)> = conn
        .prepare(
            "SELECT l.id, COALESCE(p.brand || ' ', '') || p.name, l.on_hand, l.expires_on, l.location_id, p.unit FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             WHERE p.deleted = 0 AND l.on_hand > 1e-9 AND l.expires_on IS NOT NULL AND l.expires_on <= ?1 ORDER BY l.expires_on, p.name",
        )?
        .query_map([&to], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let giving = crate::rhythm::giving::giving(conn, today)?;
    let places: BTreeMap<String, String> = crate::inventory::views::locations(conn)?.into_iter().map(|l| (l.id, l.path)).collect();
    let (d30, d90) = (add_days(today, 30)?, add_days(today, 90)?);
    let mut buckets: [(String, Table); 4] = [
        ("Already expired".into(), Table::new(&["Item", "On hand", "Expires", "Where", "Do"], &[false, true, false, false, false])),
        ("Within 30 days".into(), Table::new(&["Item", "On hand", "Expires", "Where", "Do"], &[false, true, false, false, false])),
        ("Within 90 days".into(), Table::new(&["Item", "On hand", "Expires", "Where", "Do"], &[false, true, false, false, false])),
        ("Within a year".into(), Table::new(&["Item", "On hand", "Expires", "Where", "Do"], &[false, true, false, false, false])),
    ];
    for (lot, name, qty, exp, loc, unit) in rows {
        let give = giving.near_expiry.iter().find(|n| n.lot_id == lot).map(|n| n.givable).unwrap_or(0.0);
        let todo = if exp.as_str() < today {
            "Check it; discard if unsafe".to_string()
        } else if give > 0.0 {
            format!("Use first; give {} {unit} before it expires", n2(give))
        } else {
            "Use first".into()
        };
        let i = if exp.as_str() < today { 0 } else if exp <= d30 { 1 } else if exp <= d90 { 2 } else { 3 };
        if i <= 1 {
            r.need(
                format!("{name}: {} {unit}, {} {exp}.", n2(qty), if i == 0 { "expired" } else { "expires" }),
                rec("Eat or use the soonest-expiring first; give what you can't use in time; take out what has expired (reason: Expired).", "inventory", None),
            );
        }
        buckets[i].1.row(vec![name, format!("{} {unit}", n2(qty)), exp, loc.and_then(|l| places.get(&l).cloned()).unwrap_or_default(), todo]);
    }
    for (title, t) in buckets {
        if !t.rows.is_empty() {
            r.sections.push(Section { title, table: Some(t), ..Default::default() });
        }
    }
    if r.sections.is_empty() {
        r.sections.push(Section { title: "Expiring".into(), note: Some("Nothing on hand expires within a year.".into()), ..Default::default() });
    }
    let from = add_days(today, -365)?;
    let waste: Vec<(String, String, f64, String, String)> = conn
        .prepare(
            "SELECT r.occurred_on, COALESCE(p.brand || ' ', '') || p.name, r.quantity, p.unit, r.reason FROM stock_reduction r
             JOIN lot l ON l.id = r.lot_id JOIN product p ON p.id = l.product_id
             WHERE r.deleted = 0 AND r.reason IN ('spoiled', 'expired', 'broken', 'lost', 'stolen') AND r.occurred_on >= ?1 ORDER BY r.occurred_on DESC",
        )?
        .query_map([&from], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Date", "Item", "Amount", "Why"], &[false, false, true, false]);
    for (on, name, q, unit, why) in waste {
        t.row(vec![on, name, format!("{} {unit}", n2(q)), why]);
    }
    r.sections.push(section("Waste log, the last year", None, t, "Nothing spoiled, expired, broken, lost or stolen."));
    r.trend = trend(conn, "Waste in the 30 days before each month's snapshot", "items", &[("Thrown out or lost", &|s| Some(s.waste_30d))])?;
    // A vicious loop: waste rising two months running (spec: Systems-thinking review).
    if let Some(t) = &r.trend {
        let p = &t.series[0].points;
        if p.len() >= 3 && p[p.len() - 1].1 > p[p.len() - 2].1 && p[p.len() - 2].1 > p[p.len() - 3].1 {
            r.need(
                "Waste has risen two months running: a vicious loop. Rotate oldest first, buy less of what spoils, and give before it expires.",
                rec("Break the waste loop: rotate oldest first, buy less of what spoils, and give before it expires.", "giving", Some("Cut waste for three months running".into())).tier(2),
            );
        }
    }
    Ok(r)
}

// ------------------------------------------------------------ shopping

pub fn shopping(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let home = crate::money::household(conn)?;
    let mut r = base("shopping", today, "What to get, most basic needs first: gaps to the target rung, items to restock, and goals that are behind.")?;
    let x = crate::readiness::compute(conn, today)?;
    let target = x.ladder.iter().find(|l| l.days == x.target_days).map(|l| l.name.clone()).unwrap_or_default();
    let mut t = Table::new(&["Get", "Amount", "Why"], &[false, true, false]);
    for s in x.targets.iter().filter(|s| s.gap > 1e-9) {
        t.row(vec![s.name.clone(), format!("{} {}", n2(s.gap), s.unit), format!("Gap to the {target} target")]);
        r.need(
            format!("{}: get {} {} to reach {target}.", s.name, n2(s.gap), s.unit),
            rec(format!("Get {} {} of {}.", n2(s.gap), s.unit, s.name), "readiness", Some(format!("{}: reach {target}", s.name))).kind("stock").tier(1),
        );
    }
    let d = crate::rhythm::digest(conn, today, None)?;
    let rank = |tier: &str| match tier {
        "critical" => 0,
        "warning" => 1,
        _ => 2,
    };
    let mut items: Vec<&crate::rhythm::Reminder> =
        d.top.iter().chain(d.more.iter()).filter(|m| ["out", "reorder", "spare", "water", "expired"].contains(&m.kind.as_str())).collect();
    items.sort_by_key(|m| rank(&m.tier));
    for m in items {
        t.row(vec![m.title.clone(), String::new(), m.detail.clone()]);
        if m.tier == "critical" {
            r.need(format!("{}: {}", m.title, m.detail), rec("Restock the critical items first, on the next trip.", "inventory", None));
        }
    }
    r.sections.push(section("The list", Some("Gaps to the target come first (they are the most basic needs), then restocks, most urgent first."), t, "Nothing to get."));
    let goals: Vec<String> = crate::planning::goals(conn, today)?
        .into_iter()
        .filter(|g| g.status == "active" && (g.behind || g.overdue))
        .map(|g| {
            let money = g.monthly.iter().find(|m| m.resource == "money").map(|m| format!("; {} a month", crate::money::fmt_units(m.per_month, None, &home))).unwrap_or_default();
            format!("{}: {:.0}% done, {:.0}% expected by now{money}", g.title, g.progress_pct, g.expected_pct)
        })
        .collect();
    r.sections.push(Section { title: "Goals behind pace".into(), lines: if goals.is_empty() { vec!["Every goal is on pace.".into()] } else { goals }, ..Default::default() });
    // Batch C: trips, and spending by month and by need tier.
    let trips = crate::shopping::trips(conn)?;
    let money = |c: i64| crate::money::fmt(c, None, &home);
    let mut t = Table::new(&["Date", "Store", "Planned", "Spent", "Items"], &[false, false, true, true, true]);
    for tr in &trips {
        let m = |c: i64| crate::money::fmt(c, tr.currency.as_deref(), &home);
        t.row(vec![tr.trip_date.clone(), tr.store.clone().unwrap_or_else(|| "—".into()), tr.budget_cents.map(m).unwrap_or_else(|| "—".into()), m(tr.spent_cents), tr.items.to_string()]);
    }
    r.sections.push(section("Shopping trips", None, t, "No trips recorded yet. Shopping trip mode records each one."));
    let mut months: BTreeMap<String, [i64; 5]> = BTreeMap::new();
    // Months add up only the household's currency; a trip across a border shows in the list above.
    for tr in trips.iter().filter(|t| crate::money::is_home(t.currency.as_deref(), &home)) {
        let m = months.entry(tr.trip_date.get(..7).unwrap_or("").to_string()).or_default();
        for (tier, c) in &tr.by_tier {
            m[(tier.clamp(&1, &5) - 1) as usize] += c;
        }
    }
    let names = crate::shopping::TIER_NAMES;
    let mut t = Table::new(&["Month", names[0], names[1], names[2], names[3], names[4], "Total"], &[false, true, true, true, true, true, true]);
    for (m, v) in months.iter().rev() {
        let mut row = vec![m.clone()];
        row.extend(v.iter().map(|c| money(*c)));
        row.push(money(v.iter().sum()));
        t.row(row);
    }
    r.sections.push(section("Spending by month and need tier", Some("Need tiers after Maslow: physiological (water, food, medicine, warmth) first."), t, "No spending recorded yet."));
    Ok(r)
}

// ------------------------------------------------------------ goals and budget

pub fn goals(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let home = crate::money::household(conn)?;
    let mut r = base("goals", today, "Progress on each goal against an even pace, and what each still needs per month: money, time, materials and the rest.")?;
    let gs = crate::planning::goals(conn, today)?;
    let mut t = Table::new(&["Goal", "Need tier", "Done", "Expected", "Pace", "Target", "Per month"], &[false, true, true, true, false, false, false]);
    for g in &gs {
        let pace = if g.status != "active" {
            if g.status == "done" { "Done" } else { "Dropped" }
        } else if g.overdue {
            "Overdue"
        } else if g.behind {
            "Behind"
        } else {
            "On pace"
        };
        if g.status == "active" && (g.overdue || g.behind) {
            r.need(
                format!("{}: {pace}, {:.0}% done, {:.0}% expected by now.", g.title, g.progress_pct, g.expected_pct),
                rec(format!("Catch up on \"{}\": take one step this week, or move its date honestly.", g.title), "goals", None),
            );
        }
        if g.checkin_due {
            r.need(format!("{}: a check-in is due.", g.title), rec("Do the goal check-ins that are due.", "goals", None));
        }
        let monthly = g
            .monthly
            .iter()
            .map(|m| if m.resource == "money" { crate::money::fmt_units(m.per_month, None, &home) } else { format!("{} {} {}", n2(m.per_month), m.unit, m.resource) })
            .collect::<Vec<_>>()
            .join(", ");
        t.row(vec![g.title.clone(), g.maslow_tier.to_string(), format!("{:.0}%", g.progress_pct), format!("{:.0}%", g.expected_pct), pace.into(), g.target_date.clone(), monthly]);
    }
    r.sections.push(section("Goals", Some("Lower need tiers first. Resources are every kind, not only money."), t, "No goals yet."));
    let mut totals: BTreeMap<String, (f64, String)> = BTreeMap::new();
    for g in gs.iter().filter(|g| g.status == "active") {
        for m in &g.monthly {
            let e = totals.entry(m.resource.clone()).or_insert((0.0, m.unit.clone()));
            e.0 += m.per_month;
        }
    }
    let mut t = Table::new(&["Resource", "Per month, all goals"], &[false, true]);
    for (k, (v, unit)) in totals {
        t.row(vec![k.clone(), if k == "money" { crate::money::fmt_units(v, None, &home) } else { format!("{} {unit}", n2(v)) }]);
    }
    r.sections.push(section("What the plan asks each month", None, t, "No resources entered on active goals."));
    let cap = crate::planning::capacity(conn, today)?;
    let mut lines = vec![];
    match cap.money {
        Some(m) => lines.push(format!("Money: ${:.2} a month asked of ${m:.2} the household can give{}.", cap.ask_money, if cap.ask_money > m + 0.005 { " (stretch)" } else { "" })),
        None => lines.push("Money: no monthly capacity set.".into()),
    }
    match cap.hours {
        Some(h) => lines.push(format!("Time: {} hours a month asked of {} the household can give{}.", n2(cap.ask_hours), n2(h), if cap.ask_hours > h + 0.005 { " (stretch)" } else { "" })),
        None => lines.push("Time: no monthly capacity set.".into()),
    }
    r.sections.push(Section { title: "Monthly capacity".into(), lines, ..Default::default() });
    for g in gs.iter().filter(|g| g.stretch) {
        r.need(
            format!("{}: stretch; all active goals together ask more each month than the household's capacity.", g.title),
            rec("Bring the active goals within the monthly capacity: stagger their dates, drop one, or raise the capacity honestly.", "goals", None),
        );
    }
    // What failure looks like, for the goals slipping or due a check-in.
    let slipping: Vec<String> = gs
        .iter()
        .filter(|g| g.status == "active" && (g.behind || g.overdue || g.checkin_due))
        .map(|g| match &g.anti_vision {
            Some(a) => format!("{}: {a}", g.title),
            None => format!("{}: no anti-vision written yet.", g.title),
        })
        .collect();
    r.sections.push(Section {
        title: "If these slip: what failure looks like".into(),
        lines: if slipping.is_empty() { vec!["No goal is slipping or due a check-in.".into()] } else { slipping },
        ..Default::default()
    });
    let mut t = Table::new(&["Goal", "Why", "S", "M", "A", "R", "T"], &[false, false, false, false, false, false, false]);
    for g in gs.iter().filter(|g| g.status == "active") {
        let mut row = vec![g.title.clone(), g.why.clone().unwrap_or_else(|| "(add a why)".into())];
        row.extend(g.smart.iter().map(|c| if c.ok { "Yes".to_string() } else { "Not yet".to_string() }));
        t.row(row);
    }
    r.sections.push(section("Purpose and S.M.A.R.T.", Some("Advisory: Specific, Measurable, Achievable, Relevant, Time-bound. A goal is kept whatever these say."), t, "No active goals."));
    r.trend = trend(conn, "Goals, month by month", "goals", &[("Active", &|s| Some(s.goals_active as f64)), ("Behind or overdue", &|s| Some(s.goals_behind as f64))])?;
    Ok(r)
}

// ------------------------------------------------------------ skills

pub fn skills(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("skills", today, "Each person's skills and levels, when each was last practiced, and certificates coming due.")?;
    let year_ago = add_days(today, -365)?;
    let ps = crate::planning::person_skills(conn)?;
    let mut t = Table::new(&["Person", "Skill", "Level", "Last practiced"], &[false, false, false, false]);
    let mut by_skill: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in &ps {
        if s.level >= 3 {
            by_skill.entry(s.skill.clone()).or_default().push(s.person.clone());
        }
        if s.level >= 2 && s.last_practiced.as_deref().is_some_and(|d| d < year_ago.as_str()) {
            r.need(
                format!("{}: {} not practiced since {}.", s.person, s.skill, s.last_practiced.as_deref().unwrap_or("")),
                rec(format!("{}: practice {} this season, and log it.", s.person, s.skill.to_lowercase()), "skills", Some(format!("{}: practice {}", s.person, s.skill.to_lowercase()))).kind("skill").tier(3),
            );
        }
        t.row(vec![s.person.clone(), s.skill.clone(), s.level_name.clone(), s.last_practiced.clone().unwrap_or_else(|| "—".into())]);
    }
    for (skill, who) in by_skill.iter().filter(|(_, w)| w.len() == 1) {
        r.need(
            format!("Only {} has {} at Proficient or higher: cross-train a second person.", who[0], skill.to_lowercase()),
            rec(format!("Have {} teach {} to a second person.", who[0], skill.to_lowercase()), "skills", Some(format!("A second person proficient in {}", skill.to_lowercase()))).kind("skill").tier(2),
        );
    }
    r.sections.push(section("Skills", Some("Levels: Novice, Practiced, Proficient, Can teach."), t, "No skills recorded yet."));
    let certs = crate::planning::certifications(conn, today)?;
    let mut t = Table::new(&["Person", "Certificate", "Expires", "State"], &[false, false, false, false]);
    for c in &certs {
        let state = match c.state.as_str() {
            "expired" => "Expired",
            "expiring" => "Expiring soon",
            "no_expiry" => "Does not expire",
            _ => "Current",
        };
        if c.state == "expired" || c.state == "expiring" {
            r.need(
                format!("{}: {} {}{}.", c.person, c.name, state.to_lowercase(), c.expires_on.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()),
                rec(format!("{}: renew {}.", c.person, c.name), "skills", Some(format!("{}: renew {}", c.person, c.name))).kind("skill").tier(2),
            );
        }
        t.row(vec![c.person.clone(), c.name.clone(), c.expires_on.clone().unwrap_or_else(|| "—".into()), state.into()]);
    }
    r.sections.push(section("Certificates", None, t, "No certificates recorded."));
    Ok(r)
}

// ------------------------------------------------------------ compassion budget

pub fn giving(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("giving", today, "What can be given without going below the household's floor, the giving reserve, and the record of gifts.")?;
    let g = crate::rhythm::giving::giving(conn, today)?;
    for p in &g.pending {
        r.need(format!("Waiting for a head of household's approval: {} to {}.", p.what, p.recipient), rec("A head of household approves or declines each waiting gift.", "giving", None));
    }
    for n in g.near_expiry.iter().filter(|n| n.givable > 0.0) {
        r.need(
            format!("Give before {}: {} {} of {}.", n.good_through, n2(n.givable), n.unit, n.name),
            rec("Give the near-expiry goods while they are good: a neighbor, the parish, a pantry.", "giving", None),
        );
    }
    r.sections.push(Section {
        title: "The floor".into(),
        lines: vec![
            format!("Kept before anything is given: {} days.", n2(g.floor_days)),
            format!("Food lasts {} days; water {} days.", d1(g.food_days), d1(g.water_days)),
            format!("Items with no use rate, so no surplus can be known: {}.", g.unrated),
        ],
        ..Default::default()
    });
    let table = |rows: &[crate::rhythm::giving::Givable]| {
        let mut t = Table::new(&["Item", "On hand", "Kept", "Givable"], &[false, true, true, true]);
        for x in rows {
            t.row(vec![x.name.clone(), format!("{} {}", n2(x.on_hand), x.unit), n2(x.keep), n2(x.givable)]);
        }
        t
    };
    r.sections.push(section("Giving reserve (10% held for others)", None, table(&g.reserve), "Nothing held in reserve yet."));
    r.sections.push(section("Surplus above the floor", None, table(&g.surplus), "No surplus above the floor."));
    let mut t = Table::new(&["Given", "To", "What", "Status", "Approved by"], &[false, false, false, false, false]);
    for h in &g.history {
        t.row(vec![h.given_on.clone(), h.recipient.clone(), h.what.clone(), h.status.clone(), h.approved_by.clone().unwrap_or_default()]);
    }
    r.sections.push(section("Giving history", Some("Help is recorded as gift, not debt."), t, "Nothing given yet."));
    Ok(r)
}

// ------------------------------------------------------------ inventory by location

pub fn locations(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("locations", today, "What is where, for audits and for finding things in the dark; and the grab list for leaving.")?;
    let locs = crate::inventory::views::locations(conn)?;
    let rows: Vec<(Option<String>, String, f64, String, Option<String>)> = conn
        .prepare(
            "SELECT l.location_id, COALESCE(p.brand || ' ', '') || p.name, SUM(l.on_hand), p.unit, MIN(l.expires_on) FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             WHERE p.deleted = 0 AND l.on_hand > 1e-9 GROUP BY l.location_id, p.id ORDER BY p.name",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Where", "Item", "On hand", "Earliest expiry"], &[false, false, true, false]);
    for l in &locs {
        for (_, name, q, unit, exp) in rows.iter().filter(|x| x.0.as_deref() == Some(l.id.as_str())) {
            t.row(vec![l.path.clone(), name.clone(), format!("{} {unit}", n2(*q)), exp.clone().unwrap_or_else(|| "—".into())]);
        }
    }
    let unplaced: Vec<&(Option<String>, String, f64, String, Option<String>)> = rows.iter().filter(|x| x.0.is_none()).collect();
    for (_, name, q, unit, exp) in &unplaced {
        t.row(vec!["Not placed".into(), name.clone(), format!("{} {unit}", n2(*q)), exp.clone().unwrap_or_else(|| "—".into())]);
    }
    if !unplaced.is_empty() {
        r.need(
            format!("{} item{} with no place recorded.", unplaced.len(), if unplaced.len() == 1 { "" } else { "s" }),
            rec("Give every item a place (Move, on its row), so it can be found in the dark.", "inventory", None),
        );
    }
    r.sections.push(section("By location", Some("Each place, then what is inside it."), t, "Nothing on hand yet."));
    // All of a critical item in one place (spec: dispersal).
    let crit: Vec<(String, i64)> = conn
        .prepare(
            "SELECT p.name, COUNT(DISTINCT COALESCE(l.location_id, '')) FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             WHERE p.deleted = 0 AND p.critical = 1 AND l.on_hand > 1e-9 GROUP BY p.id",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (name, _) in crit.into_iter().filter(|(_, n)| *n == 1) {
        r.need(
            format!("{name} (critical) is all in one place: one fire or flood could take it all."),
            rec(format!("Move part of {name} to a second place (another room, the car, or off-site)."), "inventory", Some(format!("{name}: kept in two places"))).kind("pathway").tier(1),
        );
    }
    let g = crate::bugout::grab::grab_list(conn)?;
    let mut t = Table::new(&["Tier", "Grab", "From", "Who"], &[false, false, false, false]);
    for row in &g.rows {
        let tier = g.tiers.iter().find(|x| Some(&x.0) == row.tier.as_ref()).map(|x| x.1.clone()).unwrap_or_else(|| "Not tiered".into());
        t.row(vec![tier, row.name.clone(), row.place.clone().unwrap_or_default(), row.who.clone().unwrap_or_default()]);
    }
    r.sections.push(section("Grab list for leaving", None, t, "Nothing is marked to grab."));
    // Stock over time, per category, from the monthly snapshots (spec, Systems-thinking review:
    // "look at behavior over time before acting": steady, sliding, or boom and bust).
    let snaps = super::snapshots(conn, "monthly", 24)?;
    let mut names: Vec<String> = vec![];
    for (_, sn) in &snaps {
        for (k, v) in &sn.categories {
            if *v > 0.0 && !names.contains(k) {
                names.push(k.clone());
            }
        }
    }
    if !snaps.is_empty() && !names.is_empty() {
        let series = names
            .iter()
            .map(|n| super::Series { label: n.clone(), points: snaps.iter().map(|(d, sn)| (d.clone(), *sn.categories.get(n).unwrap_or(&0.0))).collect() })
            .collect::<Vec<_>>();
        let since_last = series
            .iter()
            .filter(|s| s.points.len() >= 2)
            .map(|s| (s.label.clone(), ((s.points[s.points.len() - 1].1 - s.points[s.points.len() - 2].1) * 10.0).round() / 10.0))
            .collect();
        r.trend = Some(super::Trend { title: "Stock on hand by category, month by month".into(), unit: "containers".into(), series, since_last });
    }
    Ok(r)
}

// ------------------------------------------------------------ longevity and maintenance

pub fn longevity(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("longevity", today, "What needs repair, upcoming maintenance, and what wears hardest.")?;
    let open: Vec<(String, f64, Option<String>, String)> = conn
        .prepare(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, r.quantity, r.what_wrong, r.since_on FROM repair r JOIN product p ON p.id = r.product_id
             WHERE r.deleted = 0 AND r.fixed_on IS NULL ORDER BY r.since_on",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Item", "How many", "What's wrong", "Since"], &[false, true, false, false]);
    for (name, q, wrong, since) in open {
        r.need(
            format!("{name}: needs repair since {since}{}.", wrong.as_deref().map(|w| format!(" ({w})")).unwrap_or_default()),
            rec(format!("Repair {name}, or replace it; then Mark fixed on its page."), "inventory", Some(format!("Repair {name}"))).tier(2),
        );
        t.row(vec![name, n2(q), wrong.unwrap_or_default(), since]);
    }
    r.sections.push(section("Needs repair", None, t, "Nothing is waiting for repair."));
    let tasks = crate::rhythm::tasks::tasks(conn, today)?;
    let mut t = Table::new(&["Task", "Every", "Next due", "Last run"], &[false, false, false, false]);
    for k in tasks.iter().filter(|k| k.kind == "maintenance") {
        if k.overdue {
            r.need(format!("Maintenance overdue: {} (due {}).", k.name, k.next_due.as_deref().unwrap_or("")), rec(format!("Run \"{}\" and post it.", k.name), "tasks", None));
        }
        t.row(vec![
            k.name.clone(),
            k.every_days.map(|d| format!("{d} days")).unwrap_or_else(|| "as needed".into()),
            k.next_due.clone().unwrap_or_else(|| "—".into()),
            k.last_run.clone().unwrap_or_else(|| "never".into()),
        ]);
    }
    r.sections.push(section("Maintenance", None, t, "No maintenance tasks yet. Add them on Tasks."));
    let wear: Vec<(String, f64, String)> = conn
        .prepare(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, SUM(w.amount), w.unit FROM wear_log w JOIN product p ON p.id = w.product_id
             WHERE w.deleted = 0 GROUP BY p.id, w.unit ORDER BY SUM(w.amount) DESC",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Item", "Use logged"], &[false, true]);
    for (name, amt, unit) in wear {
        t.row(vec![name, format!("{} {unit}", n2(amt))]);
    }
    r.sections.push(section("Hardest used", Some("Hours and uses logged by tasks."), t, "No use logged yet."));
    // Batch F: the five-part longevity score (spec: Longevity scoring).
    let all = crate::longevity::all(conn)?;
    let durable: Vec<&crate::longevity::Longevity> = all.iter().filter(|l| !l.consumable && l.score.is_some()).collect();
    let weakest_of = |l: &crate::longevity::Longevity| {
        l.ratings.iter().filter(|x| x.value.is_some()).min_by_key(|x| x.value).map(|x| format!("{} ({})", x.name, x.value.unwrap_or(0))).unwrap_or_default()
    };
    let mut t = Table::new(&["Subcategory", "Item", "Score (0-100)", "Weakest part"], &[false, false, true, false]);
    let mut ranked: Vec<&crate::longevity::Longevity> = all.iter().filter(|l| l.score.is_some()).collect();
    ranked.sort_by(|a, b| a.subcategory.cmp(&b.subcategory).then(b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)));
    for l in &ranked {
        t.row(vec![l.subcategory.clone().unwrap_or_else(|| "—".into()), l.product.clone(), format!("{:.0}", l.score.unwrap_or(0.0)), weakest_of(l)]);
    }
    r.sections.push(section("Longevity by subcategory", Some("Longest-lasting first within each subcategory, on the Adjuvandum Longevity Standard."), t, "No products yet."));
    let mut weak: Vec<&&crate::longevity::Longevity> = durable.iter().filter(|l| l.score.is_some_and(|s| s < 40.0)).collect();
    weak.sort_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut t = Table::new(&["Item", "Score", "Weakest part", "From high tech to low"], &[false, true, false, false]);
    for l in &weak {
        let spectrum = l.swap.as_ref().map(|w| w.spectrum.join(" → ")).unwrap_or_else(|| "—".into());
        if let Some(low) = l.swap.as_ref().and_then(|w| w.spectrum.last()) {
            r.need(
                format!("{} scores {:.0} of 100: its weakest part is {}.", l.product, l.score.unwrap_or(0.0), weakest_of(l).to_lowercase()),
                rec(format!("Keep a lower-tech way beside {}: {low}.", l.product), "inventory", Some(format!("{}: a lower-tech backup", l.swap.as_ref().map(|w| w.purpose.clone()).unwrap_or_default()))).tier(3),
            );
        }
        t.row(vec![l.product.clone(), format!("{:.0}", l.score.unwrap_or(0.0)), weakest_of(l), spectrum]);
    }
    r.sections.push(section("Weakest items to upgrade", Some("Durable items scoring under 40. Keep a lower-tech way beside each: when the first fails, the second still works."), t, "No durable item scores under 40."));
    let std = crate::longevity::standard();
    r.sections.push(Section {
        title: "The Adjuvandum Longevity Standard".into(),
        note: Some("Each item is rated 1 to 5 on five parts; each rating becomes 0, 25, 50, 75 or 100, weighted, and summed. A part that doesn't apply is left out.".into()),
        lines: std
            .dimensions
            .iter()
            .map(|d| format!("{} ({:.0}%): {} 1 = {}; 5 = {}.", d.name, std.weights.get(&d.key).copied().unwrap_or(0.0), d.what, d.levels[0], d.levels[4]))
            .chain(std::iter::once(std.consumable_note.clone()))
            .collect(),
        table: None,
    });
    r.sources.extend(std.sources);
    Ok(r)
}

// ------------------------------------------------------------ medical and herbal safety

/// Batch C: each person's medicines and supplements (for the go-bag papers and
/// an emergency room visit), the shared cabinet, the household's dosing
/// schedule, and the cited dosing lines for the children.
fn medicines_sections(conn: &Connection, today: &str, r: &mut Report) -> Result<(), InvError> {
    let meds = crate::medicine::meds(conn, today)?;
    let o = |v: &Option<String>| v.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "—".into());
    let dose = |m: &crate::medicine::MedPlan| {
        let d = m.dose.map(|d| format!("{} {}", n2(d), m.dose_unit.clone().unwrap_or_default()).trim().to_string()).unwrap_or_else(|| "—".into());
        let when = if m.as_needed { "as needed".to_string() } else { m.times.join(", ") };
        if when.is_empty() { d } else { format!("{d}, {when}") }
    };
    let mut people: Vec<(Option<String>, String)> = vec![];
    for m in &meds {
        if !people.iter().any(|(id, _)| *id == m.person_id) {
            people.push((m.person_id.clone(), m.person.clone()));
        }
    }
    for (pid, name) in &people {
        let mut t = Table::new(&["Medicine", "Strength", "Dose and times", "For", "Prescriber and pharmacy", "Rx number, refills", "Days left"], &[false; 7]);
        for m in meds.iter().filter(|m| m.person_id == *pid && m.active) {
            let rx = [m.rx_number.clone(), m.refills_left.map(|n| format!("{n} refills")), m.next_refill.clone().map(|d| format!("next {d}"))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
            let who = [m.prescriber.clone(), m.pharmacy.clone()].into_iter().flatten().collect::<Vec<_>>().join("; ");
            t.row(vec![
                m.product.clone(),
                o(&m.strength),
                dose(m),
                o(&m.purpose),
                if who.is_empty() { "—".into() } else { who },
                if rx.is_empty() { "—".into() } else { rx },
                if m.days_left.is_some() { d1(m.days_left) } else { "—".into() },
            ]);
            let whom = if m.person_id.is_some() { format!(" for {}", m.person) } else { String::new() };
            match m.status.as_str() {
                "critical" => r.need(
                    format!("{}{whom}: {}", m.product, m.status_note),
                    rec(format!("Refill {}{whom} now: prescriptions take days.", m.product), "medicines", None).tier(1),
                ),
                "caution" => r.need(format!("{}{whom}: {}", m.product, m.status_note), rec(format!("Plan the refill of {}{whom}.", m.product), "medicines", None)),
                _ => {}
            }
            if let Some(n) = m.notes.as_ref().filter(|n| !n.trim().is_empty()) {
                t.row(vec![String::new(), String::new(), format!("Note: {n}"), String::new(), String::new(), String::new(), String::new()]);
            }
        }
        let title = if pid.is_some() { format!("{name}: medicines and supplements") } else { "The shared cabinet".to_string() };
        r.sections.push(section(&title, None, t, "Nothing taken now."));
    }
    // The household's schedule.
    let mut t = Table::new(&["Person", "Morning", "Noon", "Evening", "Bedtime", "As needed"], &[false; 6]);
    for (pid, name) in &people {
        let mine: Vec<&crate::medicine::MedPlan> = meds.iter().filter(|m| m.person_id == *pid && m.active).collect();
        let at = |slot: &str| {
            let v: Vec<String> = mine
                .iter()
                .filter(|m| !m.as_needed && m.times.iter().any(|t| t == slot))
                .map(|m| format!("{} {}", m.product, m.dose.map(|d| format!("{} {}", n2(d), m.dose_unit.clone().unwrap_or_default())).unwrap_or_default()).trim().to_string())
                .collect();
            if v.is_empty() { "—".to_string() } else { v.join("; ") }
        };
        let prn: Vec<String> = mine.iter().filter(|m| m.as_needed).map(|m| m.product.clone()).collect();
        t.row(vec![name.clone(), at("morning"), at("noon"), at("evening"), at("bedtime"), if prn.is_empty() { "—".into() } else { prn.join("; ") }]);
    }
    r.sections.push(section("The dosing schedule", Some("Print it for the refrigerator or the go-bag."), t, "No medicines recorded for anyone yet."));
    // Children: the cited dosing line for their weight or age.
    let mut lines = vec![];
    let mut cited = std::collections::BTreeSet::new();
    for m in meds.iter().filter(|m| m.person_id.is_some() && m.active) {
        for g in crate::medicine::dosing_for(conn, &m.id, today)? {
            if let (Some(line), Some(by)) = (&g.for_person, &g.chosen_by) {
                lines.push(format!("{} ({}), {}: {line} [{by}]", m.person, g.name, m.product));
                for s in &g.sources {
                    cited.insert(format!("{}, {} ({})", s.title, s.org, s.country));
                }
            }
        }
    }
    if !lines.is_empty() {
        lines.push("Check the strength on the package against the table; use the cup or syringe that came with it.".into());
        r.sections.push(Section {
            title: "Children's doses, from published tables".into(),
            note: Some("Only published figures (AAP, WHO, the label); where none exists for an age, none is given. In an emergency with no doctor or pharmacist, this is what the sources say: not a substitute for one.".into()),
            lines,
            ..Default::default()
        });
        for c in cited {
            r.sources.push(c);
        }
    }
    Ok(())
}

pub fn medical(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("medical", today, "Each person's allergies, diet and medical needs; each person's medicines and supplements and the dosing schedule; the medicines on hand; and herbs on hand that may not suit someone.")?;
    let people: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = conn
        .prepare(
            "SELECT name, allergies, diet_restrictions, medical_history, blood_type,
               CASE WHEN due_date >= ?1 THEN 'Pregnant, due ' || due_date WHEN breastfeeding IS NOT NULL THEN 'Nursing' END, birth_date
             FROM person WHERE deleted = 0 AND circle_id = 'c0000000-0000-4000-8000-000000000001' ORDER BY birth_date IS NULL, birth_date, name",
        )?
        .query_map([today], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?, x.get(6)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Person", "Allergies", "Diet", "Medical", "Blood type", "Note"], &[false; 6]);
    for (name, all, diet, med, blood, note, _) in people {
        let o = |v: Option<String>| v.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "—".into());
        t.row(vec![name, o(all), o(diet), o(med), o(blood), o(note)]);
    }
    r.sections.push(section("The household", None, t, "No household members yet."));
    medicines_sections(conn, today, &mut r)?;
    let to30 = add_days(today, 30)?;
    let meds: Vec<(String, Option<String>, f64, String, Option<String>)> = conn
        .prepare(
            "SELECT COALESCE(p.brand || ' ', '') || p.name, s.name, SUM(l.on_hand), p.unit, MIN(l.expires_on) FROM lot_on_hand l JOIN product p ON p.id = l.product_id
             LEFT JOIN subcategory s ON s.id = p.subcategory_id
             WHERE p.deleted = 0 AND p.category_id = 'ca000000-0000-4000-8000-000000000002' AND l.on_hand > 1e-9 GROUP BY p.id ORDER BY s.name, p.name",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut t = Table::new(&["Medicine or supply", "Kind", "On hand", "Earliest expiry"], &[false, false, true, false]);
    for (name, sub, q, unit, exp) in meds {
        if exp.as_deref().is_some_and(|e| e <= to30.as_str()) {
            r.need(format!("{name}: expires {}.", exp.as_deref().unwrap_or("")), rec(format!("Replace {name} before it expires; keep the old one until the new one is in hand."), "inventory", None));
        }
        t.row(vec![name, sub.unwrap_or_default(), format!("{} {unit}", n2(q)), exp.unwrap_or_else(|| "—".into())]);
    }
    r.sections.push(section("Medicines and supplements on hand", None, t, "None recorded."));
    let herbs: Vec<(String, String)> = conn
        .prepare(
            "SELECT DISTINCT c.id, c.name FROM product p JOIN catalog_item c ON c.id = p.catalog_item_id JOIN lot_on_hand l ON l.product_id = p.id
             WHERE p.deleted = 0 AND c.sheet = '2b Herbal Remedies' AND l.on_hand > 1e-9 ORDER BY c.name",
        )?
        .query_map([], |x| Ok((x.get(0)?, x.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut lines = vec![];
    for (id, name) in herbs {
        let page = crate::knowledge::herb_page(conn, &id, None).map_err(|e| InvError::Invalid(e.to_string()))?;
        if page.household_warnings.is_empty() {
            lines.push(format!("{name}: no conflict found with the household."));
        } else {
            let w = page.household_warnings.join("; ");
            r.need(
                format!("{name} may not suit: {w}."),
                rec(format!("Read the warnings for {name} and ask a doctor or pharmacist before anyone named uses it."), "library", None),
            );
            lines.push(format!("{name}: {w}"));
        }
    }
    r.sections.push(Section {
        title: "Herbs on hand and the household".into(),
        note: Some("A word match of each herb's cautions against allergies, medical history, pregnancy, nursing, children and prescriptions on hand. It can miss things: check with a doctor or pharmacist.".into()),
        lines: if lines.is_empty() { vec!["No herbs on hand.".into()] } else { lines },
        ..Default::default()
    });
    r.sources.push("Herb cautions: the Knowledge Base's Herbal Apothecary (NCCIH, EMA, WHO monographs, as cited on each herb's page).".into());
    Ok(r)
}

// ------------------------------------------------------------ emergency plans and drills

pub fn plans(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("plans", today, "Where to meet, who to call, who does what, and how the drills are going: the plan on one page.")?;
    let plans = crate::emergency::plans(conn, today)?;
    let mut t = Table::new(&["Plan", "Shelter spot", "Meet near home", "Meet outside the neighborhood", "Destination"], &[false; 5]);
    let o = |v: &Option<String>| v.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "—".into());
    for p in &plans {
        t.row(vec![p.input.title.clone(), o(&p.input.shelter_spot), o(&p.input.meet_near), o(&p.input.meet_far), o(&p.input.destination)]);
    }
    r.sections.push(section("Meeting places", None, t, "No plans yet."));
    let comms = crate::emergency::comms(conn)?;
    let mut lines = vec![];
    match &comms.out_of_town {
        Some(c) => lines.push(format!("Out-of-town contact: {}{}", c.name, c.phone.as_deref().map(|p| format!(", {p}")).unwrap_or_default())),
        None => r.need(
            "No out-of-town contact is named.",
            rec("Name an out-of-town contact in the communications plan: someone far enough away to escape the same disaster.", "plans", Some("Name an out-of-town contact".into())).tier(3),
        ),
    }
    if let Some(ch) = &comms.plan.radio_channels {
        lines.push(format!("Radio: {ch}"));
    }
    if let Some(ch) = &comms.plan.checkin_times {
        lines.push(format!("Check in: {ch}"));
    }
    for (i, c) in comms.calling_order.iter().enumerate() {
        lines.push(format!("Call {}: {}{}{}", i + 1, c.name, c.phone.as_deref().map(|p| format!(", {p}")).unwrap_or_default(), c.radio.as_deref().map(|x| format!(", radio {x}")).unwrap_or_default()));
    }
    if lines.is_empty() {
        lines.push("Nothing set yet: radio channels, check-in times and the calling order go on Emergency Plans.".into());
    }
    r.sections.push(Section { title: "Communications plan".into(), lines, ..Default::default() });
    let succ = crate::emergency::network::succession(conn)?;
    if succ.len() < 2 {
        r.need("Name who takes charge, and who after them, if the head of household can't.", rec("Set the succession order under Emergency Plans.", "plans", None));
    }
    let mut lines: Vec<String> = succ.iter().enumerate().map(|(i, s)| format!("{}. {}", i + 1, s.name)).collect();
    if lines.is_empty() {
        lines.push("Nobody named.".into());
    }
    r.sections.push(Section { title: "Who takes charge".into(), lines, ..Default::default() });
    let mut t = Table::new(&["Person", "Duty", "Detail"], &[false; 3]);
    for ro in crate::emergency::roles(conn)? {
        t.row(vec![ro.person, ro.duty_label, ro.detail.unwrap_or_default()]);
    }
    r.sections.push(section("Who does what", None, t, "No roles assigned."));
    let mut t = Table::new(&["Route", "To", "How", "Way"], &[false; 4]);
    for rt in crate::emergency::network::routes(conn)? {
        t.row(vec![rt.name, format!("{}{}", rt.goes_to_label, rt.to_text.map(|x| format!(": {x}")).unwrap_or_default()), rt.mode, rt.via.unwrap_or_default()]);
    }
    r.sections.push(section("Routes", None, t, "No routes recorded."));
    let mut lines = vec![];
    for k in crate::emergency::pickups(conn)? {
        lines.push(format!("{} at {}: may pick up {}.", k.child, k.input.place, if k.authorized_names.is_empty() { "no one listed".into() } else { k.authorized_names.join(", ") }));
    }
    for s in crate::emergency::shutoffs(conn)? {
        if s.tool_missing {
            r.need(
                format!("{}: the tool is not on hand.", s.input.name),
                rec(format!("Get the shutoff tool for {} and keep it beside the shutoff.", s.input.name), "plans", Some(format!("Shutoff tool for {}", s.input.name))).kind("stock").tier(1),
            );
        }
        lines.push(format!("{}: {}{}", s.input.name, [s.location.clone(), s.input.where_text.clone()].into_iter().flatten().collect::<Vec<_>>().join(", "), s.tool.as_deref().map(|t| format!("; tool: {t}")).unwrap_or_default()));
    }
    r.sections.push(Section { title: "Child pickup and utility shutoffs".into(), lines: if lines.is_empty() { vec!["None recorded.".into()] } else { lines }, ..Default::default() });
    let mut t = Table::new(&["Drill", "Every", "Next due", "Last done", "Minutes"], &[false, false, false, false, true]);
    for d in crate::emergency::drills(conn, today)? {
        if d.overdue {
            r.need(format!("Drill overdue: {} (due {}).", d.input.name, d.input.next_due), rec(format!("Run the {} drill this week, timed, and log it.", d.input.name), "plans", None));
        }
        let last = d.logs.first();
        t.row(vec![
            d.input.name.clone(),
            format!("{} days", d.input.every_days),
            d.input.next_due.clone(),
            last.map(|l| l.done_at.get(..10).unwrap_or("").to_string()).unwrap_or_else(|| "never".into()),
            last.and_then(|l| l.minutes).map(n2).unwrap_or_else(|| "—".into()),
        ]);
    }
    r.sections.push(section("Drills", None, t, "No drills scheduled."));
    r.sources.push("Ready.gov: Make a Plan; tornado, fire, evacuation and shelter-in-place guidance.".into());
    Ok(r)
}

