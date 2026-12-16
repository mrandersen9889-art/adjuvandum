//! Each report, built from the household's data. Exceptions (what needs action)
//! come first; the detail follows.

use super::{info, rec, trend, Report, Section, Table};
use crate::inventory::InvError;
use rusqlite::Connection;

/// "12.3" for days; "—" when there is no figure.
pub fn d1(x: Option<f64>) -> String {
    x.map(|v| format!("{:.1}", (v * 10.0).round() / 10.0)).unwrap_or_else(|| "—".into())
}

pub fn base(key: &str, today: &str, purpose: &str) -> Result<Report, InvError> {
    let i = info(key)?;
    Ok(Report {
        key: i.key,
        title: i.title,
        group: i.group,
        made_on: today.into(),
        purpose: purpose.into(),
        exceptions: vec![],
        sections: vec![],
        trend: None,
        sources: vec![],
        how_to_read: super::build3::how_to_read(key),
        recommendations: vec![],
    })
}

#[cfg(test)]
pub fn how_to_read_of(_conn: &Connection, key: &str) -> Vec<String> {
    super::build3::how_to_read(key)
}

pub fn build(conn: &Connection, key: &str, today: &str) -> Result<Report, InvError> {
    match key {
        "readiness" => readiness(conn, today),
        "s_position" => super::build7::position(conn, today),
        "s_flows" => super::build7::flows(conn, today),
        "s_reconcile" => super::build7::reconcile(conn, today),
        "s_report" => super::build7::report(conn, today),
        "s_budget" => super::build7::budget(conn, today),
        "honesty" => honesty(conn, today),
        "testrun" => super::build2::testrun(conn, today),
        "nutrition" => super::build2::nutrition(conn, today),
        "expiry" => super::build2::expiry(conn, today),
        "shopping" => super::build2::shopping(conn, today),
        "goals" => super::build2::goals(conn, today),
        "skills" => super::build2::skills(conn, today),
        "giving" => super::build2::giving(conn, today),
        "locations" => super::build2::locations(conn, today),
        "longevity" => super::build2::longevity(conn, today),
        "medical" => super::build2::medical(conn, today),
        "plans" => super::build2::plans(conn, today),
        "calling" => super::build3::calling(conn, today),
        "redundancies" => super::build3::redundancies(conn, today),
        "chiefs" => super::build3::chiefs(conn, today),
        "memory" => super::build3::memory(conn, today),
        "judgments" => super::build3::judgments(conn, today),
        "cascades" => super::build4::cascades(conn, today),
        "diversity" => super::build4::diversity(conn, today),
        "resilience" => super::build4::resilience(conn, today),
        "practice" => super::build4::practice(conn, today),
        "tipping" => super::build4::tipping(conn, today),
        "domains" => super::build4::domains(conn, today),
        "orientation" => crate::careers::orientation::report(conn, today),
        "core" => super::build5::core(conn, today),
        "after" => super::build5::after(conn, today),
        "principles" => super::build5::principles(conn, today),
        k if k.starts_with("p_") => super::build5::principle(conn, k, today),
        "reciprocity" => super::build5::reciprocity(conn, today),
        "assurance" => super::build5::assurance(conn, today),
        "maximin" => super::build5::maximin(conn, today),
        "risk" => super::build8::risk(conn, today),
        "meals" => super::build8::meals(conn, today),
        "bugout_runs" => super::build8::bugout_runs(conn, today),
        "focal" => super::build5::focal(conn, today),
        "bargaining" => super::build5::bargaining(conn, today),
        "barter" => super::build5::barter(conn, today),
        "defense" => super::build5::defense(conn, today),
        "village_coverage" => super::build6::coverage(conn, today),
        "village_gaps" => super::build6::gaps(conn, today),
        "village_fill" => super::build6::fill(conn, today),
        "village_solidarity" => super::build6::solidarity(conn, today),
        "village_swot" => super::build6::swot(conn, today),
        "village_sim" => super::build6::sim(conn, today),
        "village_principles" => super::build6::principles(conn, today),
        _ => Err(InvError::Invalid("Unknown report.".into())),
    }
}

// ------------------------------------------------------------ readiness

fn readiness(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("readiness", today, "How long the household can last on what it has, need by need, against its target.")?;
    let x = crate::readiness::compute(conn, today)?;
    // Active goals count beside the figures, never inside them (user decision 2026-11-24).
    let goals_now = crate::planning::underway(conn, today)?;
    let by_line = crate::planning::underway_by_lifeline(&goals_now);
    let target = x.ladder.iter().find(|l| l.days == x.target_days).map(|l| l.name.clone()).unwrap_or_default();
    if x.members == 0 && x.incomplete_profiles.is_empty() {
        r.need("Add the household's members: every figure depends on who is in it.", rec("Add each person who lives here, with birth date, sex, height, weight and activity level.", "household", None));
    }
    for p in &x.incomplete_profiles {
        // "Kaia (needs activity level)" reads as "Finish Kaia's profile (needs activity level)".
        let (who, what) = p.split_once(" (needs ").map(|(w, n)| (w.to_string(), format!(" (needs {n}"))).unwrap_or((p.clone(), String::new()));
        r.need(format!("Finish {who}'s profile{what}: needs are estimated until then."), rec("Finish the incomplete profiles (birth date, sex, height, weight, activity level).", "household", None));
    }
    for l in &x.lifelines {
        if let Some(u) = by_line.get(&l.id).filter(|_| l.status == "out" || l.status == "low") {
            let e = format!("{}: {} days, {}. {}", l.name, d1(l.days), if l.status == "out" { "under 72 hours" } else { "under the target" }, u.label);
            let fix = if u.state == "on_pace" {
                rec(format!("Keep \"{}\" on pace; it is counted as {:.0}% covered.", u.title, u.credit * 100.0), "goals", None)
            } else {
                rec(format!("\"{}\" is {}: catch it up, or change its plan; it earns no credit until it is on pace.", u.title, if u.state == "overdue" { "overdue" } else { "behind pace" }), "goals", None)
            };
            r.need(e, fix.tier(1));
            continue;
        }
        match l.status.as_str() {
            "out" => r.need(
                format!("{}: under 72 hours ({} days).", l.name, d1(l.days)),
                rec(format!("Bring {} to at least 72 hours first: it is the most urgent gap. Check the shopping list for what to get.", l.name), "readiness", Some(format!("{}: reach 72 hours", l.name))).kind("stock").tier(1),
            ),
            "low" => r.need(
                format!("{}: {} days, under the {target} target.", l.name, d1(l.days)),
                rec(format!("Raise {} to the {target} target, a little each month.", l.name), "readiness", Some(format!("{}: reach {target}", l.name))).kind("stock").tier(1),
            ),
            _ => {}
        }
        if !l.critical_unrated.is_empty() {
            r.need(
                format!("{}: set a use rate for {} to count it in days.", l.name, l.critical_unrated.join(", ")),
                rec(format!("Set \"Expected use per week\" on {} (the item's Planning card).", l.critical_unrated.join(", ")), "inventory", None),
            );
        }
    }
    let mut t = Table::new(&["Lifeline", "Need tier", "Days", "Rung reached", "Status", "Set by", "Being addressed"], &[false, true, true, false, false, false, false]);
    for l in &x.lifelines {
        let status = match l.status.as_str() {
            "ok" => "Met",
            "low" => "Under target",
            "out" => "Under 72 hours",
            _ => "Not measured",
        };
        let goal = by_line.get(&l.id).filter(|_| l.status != "ok").map(|u| format!("{} ({:.0}%, {})", u.title, u.progress_pct, u.state.replace('_', " "))).unwrap_or_default();
        t.row(vec![l.name.clone(), l.maslow_tier.to_string(), d1(l.days), l.rung.clone().unwrap_or_else(|| "—".into()), status.into(), l.limiting.clone().unwrap_or_default(), goal]);
    }
    r.sections.push(Section {
        title: "Days of coverage by lifeline".into(),
        note: Some(format!("The seven FEMA Community Lifelines, lowest need tier first. Target: {target}.")),
        table: Some(t),
        ..Default::default()
    });
    let lines = crate::readiness::lifeline_specs();
    let mut g = Table::new(&["Goal", "Lifeline", "Done", "Entered", "Due", "Pace", "Counted as covered"], &[false, false, true, false, false, false, true]);
    for u in goals_now.iter().filter(|u| u.lifeline.is_some()) {
        let line = lines.iter().find(|s| Some(&s.id) == u.lifeline.as_ref()).map(|s| s.name.clone()).unwrap_or_default();
        g.row(vec![u.title.clone(), line, format!("{:.0}%", u.progress_pct), u.entered_on.clone(), u.target_date.clone(), u.state.replace('_', " "), format!("{:.0}%", u.credit * 100.0)]);
    }
    r.sections.push(Section {
        title: "Goals underway on the lifelines".into(),
        note: Some(if g.rows.is_empty() {
            "No active goals are tied to a lifeline yet.".into()
        } else {
            "The days above count only what is on hand. A goal on pace counts as partly covered, by how much of it is done; a goal behind pace or overdue counts nothing.".into()
        }),
        table: (!g.rows.is_empty()).then_some(g),
        ..Default::default()
    });
    let food = &x.shelf_stable.calories_and_macros;
    let mut t = Table::new(&["Measure", "Normal rations", "Reduced rations (2/3)"], &[false, true, true]);
    t.row(vec![format!("Food, shelf-stable{}", food.limiting.as_deref().map(|l| format!(" (limited by {l})")).unwrap_or_default()), d1(food.days), d1(food.reduced_days)]);
    let wp = &x.with_power.calories_and_macros;
    t.row(vec!["Food, with power (fridge and freezer)".into(), d1(wp.days), d1(wp.reduced_days)]);
    t.row(vec!["Water (never rationed)".into(), d1(x.water.days), d1(x.water.days)]);
    r.sections.push(Section { title: "Food and water".into(), note: Some("Reduced rations are 2/3 of each person's daily energy need. Water is never rationed.".into()), table: Some(t), ..Default::default() });
    // Water in detail (author, 2026-11-30): where it is, how much, and when to refresh it. The
    // same figures as Inventory › Water; the days above already allow for water the food needs.
    let w = crate::inventory::water::view(conn, today)?;
    let mut t = Table::new(&["Where", "Containers", "Gallons", "Filled or bought", "Refresh by"], &[false, false, true, false, false]);
    for g in &w.groups {
        t.row(vec![
            g.place.clone().unwrap_or_else(|| "Place not recorded".into()),
            format!("{} × {}", crate::community::table::trim_num(g.containers), g.container),
            if g.gallons_each.is_some() { format!("{:.1}", g.gallons) } else { "Size not recorded".into() },
            g.filled_on.clone(),
            match &g.refresh_by {
                Some(d) if g.due => format!("{d} (due)"),
                Some(d) => d.clone(),
                None => if g.sealed { "Sealed: no date".into() } else { "—".into() },
            },
        ]);
    }
    let mut note = format!(
        "{:.1} gallons stored{}: {} at {} gallon per person per day for {} (Ready.gov). Goal: {} days ({:.0} gallons).",
        w.stored_gal,
        if w.empty_gal > 0.05 { format!(", and room for {:.1} more in containers not full", w.empty_gal) } else { String::new() },
        w.days.map(|d| format!("{d:.1} days")).unwrap_or_else(|| "no household members recorded".into()),
        crate::community::table::trim_num(w.per_person_day_gal),
        if w.people == 1 { "1 person".to_string() } else { format!("{} people", w.people) },
        w.goal_days,
        w.goal_gal
    );
    if w.due > 0 {
        note.push_str(&format!(" {} to refresh now.", if w.due == 1 { "1 group is".to_string() } else { format!("{} groups are", w.due) }));
    }
    if w.unknown > 0 {
        note.push_str(&format!(" {} with no size recorded count as nothing until it is (Inventory › Water).", if w.unknown == 1 { "1 group".to_string() } else { format!("{} groups", w.unknown) }));
    }
    if !w.sources.is_empty() {
        note.push_str(&format!(
            " Sources, not counted as stored: {}.",
            w.sources.iter().map(|s| format!("{} ({}{})", s.name, s.kind_label.to_lowercase(), if s.treat { ", treat before drinking" } else { "" })).collect::<Vec<_>>().join("; ")
        ));
    }
    r.sections.push(Section { title: "Water".into(), note: Some(note), table: (!t.rows.is_empty()).then_some(t), ..Default::default() });
    let mut t = Table::new(&["Milestone", "Lifelines reaching it", "Reached"], &[false, true, false]);
    for l in &x.ladder {
        t.row(vec![format!("{}{}", l.name, if l.days == x.target_days { " (target)" } else { "" }), format!("{} of {}", l.reached, l.measured), if l.achieved { "Yes".into() } else { "Not yet".into() }]);
    }
    r.sections.push(Section { title: "Milestone ladder".into(), table: Some(t), ..Default::default() });
    let strong: Vec<String> = x.lifelines.iter().filter(|l| l.status == "ok").map(|l| format!("{}: {} days", l.name, d1(l.days))).collect();
    r.sections.push(Section { title: "Strong points".into(), lines: if strong.is_empty() { vec!["None at the target yet.".into()] } else { strong }, ..Default::default() });
    // What matters but can't be counted, beside the numbers (spec, Systems-thinking review).
    let ck = super::matters::checkins(conn, today)?;
    if ck.due {
        r.need("This month's check-in (morale, health, relationships, faith) isn't done yet.", rec("Do this month's check-in together: a line each on morale, health, relationships and faith.", "dashboard", None));
    }
    let mut t = Table::new(&["Month", "Morale", "Health", "Relationships", "Faith or meaning"], &[false, false, false, false, false]);
    let cell = |v: Option<i64>, n: &Option<String>| match (v, n) {
        (Some(v), Some(n)) => format!("{v}/5: {n}"),
        (Some(v), None) => format!("{v}/5"),
        (None, Some(n)) => n.clone(),
        _ => "—".into(),
    };
    for c in ck.recent.iter().take(6) {
        t.row(vec![c.month.clone(), cell(c.morale, &c.morale_note), cell(c.health, &c.health_note), cell(c.relationships, &c.relationships_note), cell(c.faith, &c.faith_note)]);
    }
    r.sections.push(Section {
        title: "Monthly check-ins".into(),
        note: Some(if t.rows.is_empty() { "None yet. Add one on the Dashboard.".into() } else { "1 is going poorly, 5 is going well.".into() }),
        table: (!t.rows.is_empty()).then_some(t),
        ..Default::default()
    });
    r.trend = trend(
        conn,
        "Days covered, month by month",
        "days",
        &[("Food (normal rations)", &|s| s.food_days), ("Food (reduced rations)", &|s| s.food_days_reduced), ("Water", &|s| s.water_days)],
    )?;
    Ok(r)
}

// ------------------------------------------------------------ honesty

fn honesty(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("honesty", today, "Putting things off can never quietly keep a score green: every repeated snooze and lowered target is shown here.")?;
    let h = crate::rhythm::honesty_report(conn, today)?;
    for s in h.snoozes.iter().filter(|s| s.repeated) {
        r.need(
            format!("\"{}\" has been snoozed {} times.", s.title, s.times),
            rec(format!("Do \"{}\" now, or decide it no longer matters and say so; a third snooze hides a real gap.", s.title), "dashboard", Some(s.title.clone())),
        );
    }
    for l in &h.lowered_targets {
        r.need(format!("Target lowered on {}: {}", l.on, l.summary), rec("Review each lowered target: restore it, or write down why the lower one is right.", "goals", None));
    }
    let mut t = Table::new(&["Reminder", "Level", "Times", "Now", "Reasons"], &[false, false, true, false, false]);
    for s in &h.snoozes {
        let level = match s.tier.as_str() {
            "critical" => "Critical",
            "warning" => "Warning",
            _ => "To do",
        };
        t.row(vec![
            s.title.clone(),
            level.into(),
            s.times.to_string(),
            s.active_until.as_deref().map(|u| format!("Snoozed until {u}")).unwrap_or_else(|| "Back in the digest".into()),
            s.history.iter().map(|(on, _, why)| format!("{on}: {why}")).collect::<Vec<_>>().join("; "),
        ]);
    }
    r.sections.push(Section {
        title: "Snoozes".into(),
        note: (t.rows.is_empty()).then(|| "Nothing has been snoozed.".to_string()),
        table: (!t.rows.is_empty()).then_some(t),
        ..Default::default()
    });
    let traps = super::matters::traps(conn, today)?;
    for t in &traps {
        r.need(format!("Trap: {}. {}", t.name, t.text), rec(t.remedy.clone(), "goals", Some(format!("Escape the trap: {}", t.name.to_lowercase()))).tier(2));
    }
    r.sections.push(Section {
        title: "Trap alerts".into(),
        note: Some("Systems traps the household's own records can show (Meadows, Thinking in Systems). Escalation and the tragedy of the commons wait for the community layer.".into()),
        lines: if traps.is_empty() { vec!["None at present.".into()] } else { traps.iter().map(|t| format!("{}: {} {}", t.name, t.text, t.remedy)).collect() },
        ..Default::default()
    });
    r.sections.push(Section {
        title: "Lowered targets".into(),
        lines: if h.lowered_targets.is_empty() { vec!["No target has been lowered.".into()] } else { h.lowered_targets.iter().map(|l| format!("{}: {}", l.on, l.summary)).collect() },
        ..Default::default()
    });
    Ok(r)
}
