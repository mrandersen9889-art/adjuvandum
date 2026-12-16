//! Batch E reports (author, 2026-11-24).
//!
//! ```text
//! stock by subcategory + lifelines + skills + plans ──► 80/20: the core 20% (Rule of Threes), the supporting 80%
//! stress_event + daily snapshots + help_log + stock used ──► After the emergency
//! existing figures, eight ways ──► The Eight Principles (score AND description), and one report per principle
//! help_log, trust, plans, Hunker-Down runs, goods and skills ──► five game-theory reports
//! surplus, gaps, unit prices, skills ──► Negotiation and barter (with the conflict guide)
//! ```
//!
//! Game theory is read inside Catholic Social Teaching, not over it: it describes how
//! people choose when their choices meet; charity and justice say how they ought to.

use super::build::{base, d1};
use super::build4::{general_parts, latest_runs, mean, specified_parts, Part};
use super::{rec, Report, Section, Table};
use crate::household::relations::HOUSEHOLD;
use crate::inventory::{parse_date, InvError};
use rusqlite::{params, Connection, OptionalExtension};

pub const RULE_OF_THREES: &str =
    "The Rule of Threes, a survival teaching (U.S. Army and wilderness-survival tradition; not a measured statistic): about 3 hours without shelter in harsh weather, 3 days without water, 3 weeks without food.";
const AXELROD: &str = "Robert Axelrod, The Evolution of Cooperation (Basic Books, 1984): \"tit for tat\" in repeated dealings.";
const AQUINAS_GRATITUDE: &str = "St Thomas Aquinas, Summa Theologiae II-II, q. 106 (gratitude) and q. 108 (vindication, the just return of wrong).";
const ROUSSEAU: &str = "Jean-Jacques Rousseau, Discourse on the Origin of Inequality (1755): the stag hunt.";
const WALD: &str = "Abraham Wald, Statistical Decision Functions (1950); John von Neumann and Oskar Morgenstern, Theory of Games and Economic Behavior (1944).";
const SCHELLING: &str = "Thomas C. Schelling, The Strategy of Conflict (Harvard, 1960): focal points.";
const NORDSTROM: &str = "Jennifer Firkins Nordstrom, Introduction to Game Theory: A Discovery Approach (2020), §4.5-4.6: the volunteer's dilemma (in the Library).";
const NASH: &str = "John F. Nash, \"The Bargaining Problem,\" Econometrica 18 (1950); Roger Fisher and William Ury, Getting to Yes (1981): the best alternative to a negotiated agreement.";
const JUST_PRICE: &str = "St Thomas Aquinas, Summa Theologiae II-II, q. 77 (fraud in buying and selling: the just price, and not profiting from another's need).";
const CONFLICT: &str = "Matthew 18:15-17 (Douay-Rheims, in the Library); St Thomas Aquinas, Summa Theologiae II-II, q. 33 (fraternal correction); Mary Parker Follett, Creative Experience (1924, in the Library): integration.";
const CST: &str = "Pope Leo XIII, Rerum Novarum (1891) and Pope Pius XI, Quadragesimo Anno (1931): charity and justice, subsidiarity and the common good.";

fn pct(x: Option<f64>) -> String {
    x.map(|v| format!("{v:.0}")).unwrap_or_else(|| "—".into())
}

/// Names of products on hand in some subcategories of one category.
fn on_hand(conn: &Connection, code: i64, subs: &[&str]) -> Result<Vec<String>, InvError> {
    let mut out = vec![];
    let mut st = conn.prepare(
        "SELECT p.name FROM product p JOIN category c ON c.id = p.category_id JOIN subcategory s ON s.id = p.subcategory_id
         WHERE p.deleted = 0 AND c.code = ?1 AND s.name = ?2
           AND (SELECT COALESCE(SUM(l.on_hand), 0) FROM lot_on_hand l WHERE l.product_id = p.id) > 0
         ORDER BY p.name COLLATE NOCASE",
    )?;
    for s in subs {
        for n in st.query_map(params![code, s], |r| r.get::<_, String>(0))? {
            out.push(n?);
        }
    }
    Ok(out)
}

/// Household members practiced (level 2+) in a skill whose name contains one of the words.
fn practiced(conn: &Connection, words: &[&str]) -> Result<Vec<String>, InvError> {
    let mut out = vec![];
    let mut st = conn.prepare(
        "SELECT p.name || ' (' || s.name || ')' FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE p.deleted = 0 AND p.circle_id = ?1 AND ps.level >= 2 AND lower(s.name) LIKE ?2 ORDER BY p.name",
    )?;
    for w in words {
        for n in st.query_map(params![HOUSEHOLD, format!("%{}%", w.to_lowercase())], |r| r.get::<_, String>(0))? {
            let n = n?;
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    Ok(out)
}

fn list_or(xs: &[String], none: &str) -> String {
    if xs.is_empty() {
        none.into()
    } else if xs.len() > 4 {
        format!("{} and {} more", xs[..4].join(", "), xs.len() - 4)
    } else {
        xs.join(", ")
    }
}

// ------------------------------------------------------------------ 80/20

pub fn core(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base(
        "core",
        today,
        "Where most of survival comes from: the core 20% (shelter, clothing and fire; water; first aid; communication and a plan; power and light), beside the days each need is covered.",
    )?;
    let x = crate::readiness::compute(conn, today)?;
    let target = x.target_days as f64;
    let life = |id: &str| x.lifelines.iter().find(|l| l.id == id);
    let days_of = |id: &str| life(id).and_then(|l| l.days);
    let warm = on_hand(conn, 7, &["Clothing and outerwear", "Shoes", "Sleep and travel gear"])?;
    let warm_adult = on_hand(conn, 8, &["Adult clothing and footwear", "Bedding and sleeping bags"])?;
    let fire = on_hand(conn, 3, &["Firewood", "Heating and cooling", "Fuel"])?;
    let aid = on_hand(conn, 2, &["First aid and trauma"])?;
    let aid_skill = practiced(conn, &["first aid", "cpr", "trauma", "wilderness medicine"])?;
    let radios = on_hand(conn, 6, &["Two-way radios", "Receivers", "Satellite communicators", "Phones and chargers", "Printed contact lists and maps"])?;
    let comms = crate::emergency::comms(conn)?;
    let plans = crate::emergency::plans(conn, today)?;
    let planned = plans.iter().filter(|p| !p.input.steps.is_empty()).count();
    let light = on_hand(conn, 3, &["Power", "Lighting"])?;

    // Each core need: (name, what Rule of Threes says, days, kinds on hand, status words, ok?)
    let mut t = Table::new(&["Core need", "Why it is core", "Days covered", "On hand", "Status"], &[false, false, true, false, false]);
    let mut add = |r: &mut Report, name: &str, why: &str, days: Option<f64>, have: String, ok: bool, missing: &str, screen: &str, goal: &str| {
        let status = match (ok, days) {
            (false, _) => "Missing".to_string(),
            (true, Some(d)) if d + 1e-9 < target => format!("Under target ({} days)", x.target_days),
            (true, None) => "On hand; days not measured".into(),
            _ => "Covered".into(),
        };
        t.row(vec![name.into(), why.into(), d1(days), have, status.clone()]);
        t.link_last(3, screen);
        if !ok {
            r.need(format!("Core need: {name}. {missing}"), rec(missing, screen, Some(goal.to_string())).tier(1).kind("stock"));
        } else if status.starts_with("Under") {
            r.need(format!("Core need: {name} lasts {} days, under the target of {}.", d1(days), x.target_days), rec(format!("Bring {} up to the target.", name.to_lowercase()), screen, Some(format!("{name}: reach {} days", x.target_days))).tier(1).kind("stock"));
        }
    };
    let warm_all: Vec<String> = warm.iter().chain(warm_adult.iter()).cloned().collect();
    add(
        &mut r,
        "Shelter, clothing and fire",
        "Hours count: cold and wet kill first.",
        days_of("energy"),
        format!("Warm clothing and bedding: {}. Heat and fire: {}.", list_or(&warm_all, "none"), list_or(&fire, "none")),
        !warm_all.is_empty() && !fire.is_empty(),
        if warm_all.is_empty() { "Stock warm clothing, footwear and bedding for each person." } else { "Stock a way to make heat: firewood, a safe heater and its fuel." },
        "inventory",
        "Shelter, clothing and fire for every person",
    );
    add(&mut r, "Water", "Days count: about three without it.", x.water.days, if x.water.days.is_some() { "Water stored (see Readiness).".into() } else { "None stored.".into() }, x.water.days.is_some_and(|d| d > 0.0), "Store water: a gallon a person a day, more in heat.", "readiness", "Water for every person");
    add(
        &mut r,
        "Basic first aid",
        "Bleeding, burns and breathing can't wait for help.",
        days_of("health"),
        format!("Kit: {}. Practiced: {}.", list_or(&aid, "none"), list_or(&aid_skill, "no one")),
        !aid.is_empty() && !aid_skill.is_empty(),
        if aid.is_empty() { "Stock a first-aid and trauma kit." } else { "Have someone practice first aid (a class, then a drill)." },
        if aid.is_empty() { "inventory" } else { "skills" },
        "First aid: a kit and a practiced hand",
    );
    let comms_set = !comms.calling_order.is_empty() || comms.plan.radio_channels.is_some() || comms.out_of_town.is_some();
    add(
        &mut r,
        "Communication and a plan",
        "Scattered people who can't reach each other lose hours, and a plan saves them.",
        days_of("communications"),
        format!("Gear: {}. Plans with steps: {planned}. Calling plan: {}.", list_or(&radios, "none"), if comms_set { "set" } else { "not set" }),
        planned > 0 && comms_set,
        if planned == 0 { "Write a plan's steps for the likeliest emergency." } else { "Set the communications plan: calling order, out-of-town contact, radio channel." },
        "plans",
        "A plan and a way to reach each other",
    );
    add(
        &mut r,
        "Power and light",
        "Dark and powerless, every other task slows down.",
        days_of("energy"),
        list_or(&light, "none"),
        !light.is_empty(),
        "Stock lights and a way to power them (batteries, solar, a power bank).",
        "inventory",
        "Power and light without the grid",
    );
    r.sections.push(Section {
        title: "The core 20%".into(),
        note: Some("Guidance from the Rule of Threes. The days are still counted: a core need that lasts two days is not covered for two weeks.".into()),
        lines: vec![],
        table: Some(t),
    });
    // The supporting 80%: every lifeline, in days.
    let mut s = Table::new(&["Supporting need", "Days covered", "Status"], &[false, true, false]);
    s.row(vec!["Food (shelf-stable)".into(), d1(x.shelf_stable.calories_and_macros.days), crate::readiness::status_for(x.shelf_stable.calories_and_macros.days, x.target_days).replace('_', " ")]);
    s.link_last(0, "readiness");
    for l in x.lifelines.iter().filter(|l| l.id != "communications") {
        s.row(vec![l.name.clone(), d1(l.days), l.status.clone()]);
        s.link_last(0, "readiness");
    }
    r.sections.push(Section {
        title: "The supporting 80%".into(),
        note: Some("These fortify survival too: food, safety, health beyond first aid, transport and sanitation. Fix them after the core is covered, not instead of it.".into()),
        lines: vec![],
        table: Some(s),
    });
    r.sources.push(RULE_OF_THREES.into());
    Ok(r)
}

// --------------------------------------------------------- after the emergency

pub fn after(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("after", today, "What happened in the latest emergency, day by day: how the supplies ran down, who helped, and what to change.")?;
    #[allow(clippy::type_complexity)]
    let all: Vec<(String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, String, String, String, Option<String>)> = conn
        .prepare(
            "SELECT id, title, started_on, ended_on, what_happened, why, what_changes, stages, ties_held, ties_broke, cynefin
             FROM stress_event WHERE deleted = 0 AND title LIKE 'Emergency:%' ORDER BY started_on DESC, created_at DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
        .collect::<Result<_, _>>()?;
    let Some(e) = all.first().cloned() else {
        r.sections.push(Section {
            title: "No emergency yet".into(),
            note: Some("This report fills in after the first emergency is declared on Emergency home.".into()),
            ..Default::default()
        });
        return Ok(r);
    };
    let (_, title, from, to, happened, why, changes, stages, held, broke, cynefin) = e;
    let to_d = to.clone().unwrap_or_else(|| today.to_string());
    let days = (parse_date(&to_d)? - parse_date(&from)?).whole_days() + 1;
    let mut head = vec![
        format!("{title}: {from} to {}, {days} days.", to.clone().unwrap_or_else(|| "still under way".into())),
    ];
    let stages: Vec<(String, String)> = serde_json::from_str(&stages).unwrap_or_default();
    if !stages.is_empty() {
        head.push(format!("Stages: {}.", stages.iter().map(|(s, at)| format!("{} from {}", crate::emergency::stage_label(s), &at[..10.min(at.len())])).collect::<Vec<_>>().join("; ")));
    }
    if let Some(c) = &cynefin {
        head.push(format!("Kind of situation, as reviewed: {c}."));
    }
    r.sections.push(Section { title: "The emergency".into(), note: None, lines: head, table: None });
    // Day by day, from the daily snapshots.
    let snaps: Vec<_> = crate::reports::snapshots(conn, "daily", 400)?.into_iter().filter(|(d, _)| d.as_str() >= from.as_str() && d.as_str() <= to_d.as_str()).collect();
    let mut t = Table::new(&["Day", "Date", "Food days left", "Water days left", "Lowest lifeline"], &[true, false, true, true, false]);
    for (i, (d, s)) in snaps.iter().enumerate() {
        let low = s.lifelines.iter().filter_map(|(k, v)| v.map(|v| (k.clone(), v))).min_by(|a, b| a.1.total_cmp(&b.1));
        t.row(vec![(i + 1).to_string(), d.clone(), d1(s.food_days), d1(s.water_days), low.map(|(k, v)| format!("{k}: {v:.1}")).unwrap_or_else(|| "—".into())]);
    }
    if let (Some(a), Some(b)) = (snaps.first(), snaps.last()) {
        if let (Some(f0), Some(f1)) = (a.1.food_days, b.1.food_days) {
            r.sections.push(Section {
                title: "How far the supplies ran down".into(),
                note: Some(format!("Food: {f0:.1} days on the first day, {f1:.1} on the last ({:.1} used).", (f0 - f1).max(0.0))),
                lines: vec![],
                table: Some(t),
            });
        } else {
            r.sections.push(Section { title: "How far the supplies ran down".into(), note: None, lines: vec![], table: Some(t) });
        }
    } else {
        r.sections.push(Section { title: "How far the supplies ran down".into(), note: Some("No daily figures were kept (they are taken when the app opens during an emergency).".into()), ..Default::default() });
    }
    // Stock used, by category.
    let mut used = Table::new(&["Category", "Containers used"], &[false, true]);
    for (c, q) in conn
        .prepare(
            "SELECT c.name, SUM(r.quantity) FROM stock_reduction r JOIN lot l ON l.id = r.lot_id JOIN product p ON p.id = l.product_id JOIN category c ON c.id = p.category_id
             WHERE r.deleted = 0 AND r.reason = 'used' AND r.occurred_on BETWEEN ?1 AND ?2 GROUP BY c.id ORDER BY c.code",
        )?
        .query_map(params![from, to_d], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?
    {
        // Part of a container shows as such: 2 tablets of a 60-tablet bottle are 0.03, not 0.0 (walk-through F37).
        used.row(vec![c, if q > 0.0 && q < 1.0 { format!("{q:.2}") } else { format!("{q:.1}") }]);
    }
    if !used.rows.is_empty() {
        r.sections.push(Section { title: "What was used".into(), note: None, lines: vec![], table: Some(used) });
    }
    // Who helped, and whom we helped.
    let mut help = Table::new(&["Date", "Who", "Given or received", "What"], &[false, false, false, false]);
    for (d, who, dir, what) in conn
        .prepare("SELECT h.on_date, p.name, h.direction, h.what FROM help_log h JOIN person p ON p.id = h.person_id WHERE h.deleted = 0 AND h.on_date BETWEEN ?1 AND ?2 ORDER BY h.on_date")?
        .query_map(params![from, to_d], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
        .collect::<Result<Vec<_>, _>>()?
    {
        help.row(vec![d, who, if dir == "given" { "We gave".into() } else { "They gave".into() }, what]);
    }
    let held: Vec<String> = serde_json::from_str(&held).unwrap_or_default();
    let broke: Vec<String> = serde_json::from_str(&broke).unwrap_or_default();
    r.sections.push(Section {
        title: "Who helped".into(),
        note: Some(format!("Ties that held: {}. Ties that broke: {}.", held.len(), broke.len())),
        lines: vec![],
        table: (!help.rows.is_empty()).then_some(help),
    });
    let mut review = vec![];
    if let Some(h) = happened.filter(|s| !s.trim().is_empty()) {
        review.push(format!("What happened: {h}"));
    }
    if let Some(w) = why.filter(|s| !s.trim().is_empty()) {
        review.push(format!("Why: {w}"));
    }
    match changes.filter(|s| !s.trim().is_empty()) {
        Some(c) => {
            review.push(format!("What changes: {c}"));
            for lesson in c.split(['\n', ';']).map(str::trim).filter(|l| l.len() > 3) {
                r.recommend(rec(lesson, "goals", Some(lesson.trim_end_matches('.').to_string())).tier(2));
            }
        }
        None if to.is_some() => r.need("The review has no \"what changes\": the lessons are not yet written down.", rec("Write what changes after this emergency, so the next one goes better.", "emergency", None)),
        None => {}
    }
    if to.is_none() {
        review.push("The emergency is still under way: the review is written when it ends.".into());
    }
    r.sections.push(Section { title: "The review".into(), note: None, lines: review, table: None });
    if all.len() > 1 {
        let mut t = Table::new(&["Earlier emergency", "From", "To"], &[false, false, false]);
        for e in &all[1..] {
            t.row(vec![e.1.clone(), e.2.clone(), e.3.clone().unwrap_or_default()]);
        }
        r.sections.push(Section { title: "Earlier emergencies".into(), note: None, lines: vec![], table: Some(t) });
    }
    Ok(r)
}

// ------------------------------------------------------- the eight principles

/// The eight principles, in About's order, each with its virtue.
pub const PRINCIPLES: &[(&str, &str, &str, &str)] = &[
    ("p_systems", "Systems Thinking", "Prudence", "Seeing the household as one whole of parts that depend on each other, so a weak link is found before it breaks."),
    ("p_resilience", "Resilience", "Fortitude", "Holding through the shock and recovering: enough on hand, for long enough, and plans to come back."),
    ("p_antifragility", "Antifragility", "Temperance", "Growing stronger from small, chosen stresses: practice, drills and lessons kept."),
    ("p_community", "Communitarianism", "Charity and Justice", "Neither each for himself nor all for the state: the household gives, receives and builds the common good, by subsidiarity."),
    ("p_ecology", "Ecological Systems", "Piety", "The household nested in family, parish, town and nation: each layer known and honored."),
    ("p_network", "Network Science", "Affability", "Ties that are real, tested and varied, with bridges outward and no single point of failure."),
    ("p_complexity", "Complexity Science", "Humility", "Readiness for what was foreseen and for what nobody foresaw, with varied ways and the knowledge of what kind of situation it is."),
    ("p_gametheory", "Game Theory", "Gratitude", "Choosing well when others choose too: returning good for good, keeping faith in shared efforts, and dealing justly, under charity."),
];

fn part(name: &str, score: Option<f64>, detail: impl Into<String>) -> Part {
    Part { name: name.into(), score: score.map(|s| s.clamp(0.0, 100.0)), detail: detail.into() }
}

fn share(n: usize, of: usize) -> Option<f64> {
    (of > 0).then(|| n as f64 / of as f64 * 100.0)
}

/// Each principle's parts, from figures the app already has.
pub fn principle_parts(conn: &Connection, key: &str, today: &str) -> Result<Vec<Part>, InvError> {
    let year_ago = (parse_date(today)? - time::Duration::days(365)).to_string();
    Ok(match key {
        "p_systems" => {
            let x = crate::readiness::compute(conn, today)?;
            let measured = x.lifelines.iter().filter(|l| l.status != "unmeasured").count();
            let systems = crate::complexity::systems(conn)?;
            let mapped = systems.iter().filter(|s| !s.input.needs.is_empty()).count();
            let cas = crate::complexity::cascades(conn)?;
            let vital: usize = cas.iter().map(|c| c.fails.iter().filter(|f| f.vital).count()).sum();
            let plans = crate::emergency::plans(conn, today)?;
            let both = plans.iter().filter(|p| !p.input.steps.is_empty() && !p.input.after_steps.is_empty()).count();
            vec![
                part("Lifelines measured", share(measured, x.lifelines.len()), format!("{measured} of {} lifelines have a figure in days.", x.lifelines.len())),
                part("Household systems mapped", share(mapped, systems.len()), format!("{mapped} of {} systems list what they depend on.", systems.len())),
                part("Vital failures with a backup", Some(if vital == 0 { 100.0 } else { (100.0 - vital as f64 * 20.0).max(0.0) }), format!("{vital} vital systems would go down with no backup (20 points off each).")),
                part("Plans with both step lists", share(both, plans.len()), format!("{both} of {} plans say what to do when it hits and afterward.", plans.len())),
            ]
        }
        "p_resilience" => {
            let x = crate::readiness::compute(conn, today)?;
            let weakest = x.lifelines.iter().filter_map(|l| l.days).fold(None, |a: Option<f64>, d| Some(a.map_or(d, |a| a.min(d))));
            let spec = specified_parts(conn, today)?;
            let drills = crate::emergency::drills(conn, today)?;
            let practiced = drills.iter().filter(|d| d.logs.iter().any(|l| l.done_at.as_str() >= year_ago.as_str())).count();
            vec![
                part("Weakest lifeline against the target", weakest.map(|w| w / x.target_days as f64 * 100.0), format!("The shortest lifeline lasts {} days; the target is {}.", d1(weakest), x.target_days)),
                part("Specified resilience", mean(&spec), "Scenarios tested, triggers set, plans written, gaps being closed (Specified and general resilience report)."),
                part("Drills practiced this year", share(practiced, drills.len()), format!("{practiced} of {} drills practiced in the last year.", drills.len())),
            ]
        }
        "p_antifragility" => {
            let runs = latest_runs(conn)?.into_iter().filter(|r| r.1 >= year_ago).count();
            let (reviews, lessons): (i64, i64) = conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(what_changes IS NOT NULL AND trim(what_changes) <> ''), 0) FROM after_action WHERE deleted = 0 AND on_date >= ?1",
                [&year_ago],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let drills = crate::emergency::drills(conn, today)?;
            let (mut faster, mut timed) = (0, 0);
            for d in &drills {
                let mut t: Vec<f64> = d.logs.iter().filter_map(|l| l.minutes).collect();
                t.reverse();
                if t.len() >= 2 {
                    timed += 1;
                    if t[t.len() - 1] < t[0] {
                        faster += 1;
                    }
                }
            }
            vec![
                part("Chosen stresses this year", Some((runs as f64 / 4.0 * 100.0).min(100.0)), format!("{runs} Hunker-Down scenarios run in the last year (full marks at 4).")),
                part("Lessons kept", share(lessons as usize, reviews as usize), format!("{lessons} of {reviews} reviews this year say what changes.")),
                part("Drills getting faster", share(faster, timed), format!("{faster} of {timed} timed drills are faster now than the first time.")),
            ]
        }
        "p_community" => {
            let g = crate::rhythm::giving::giving(conn, today)?;
            let gifts = g.history.iter().filter(|x| x.given_on.as_str() >= year_ago.as_str()).count();
            let (given, received): (i64, i64) = conn.query_row(
                "SELECT COALESCE(SUM(direction = 'given'), 0), COALESCE(SUM(direction = 'received'), 0) FROM help_log WHERE deleted = 0 AND on_date >= ?1",
                [&year_ago],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let gen = general_parts(conn, today)?;
            let goods = gen.iter().find(|p| p.name.starts_with("Goods")).and_then(|p| p.score);
            vec![
                part("Giving this year", Some((gifts as f64 / 6.0 * 100.0).min(100.0)), format!("{gifts} gifts recorded in the last year (full marks at 6, one every two months).")),
                part("A giving reserve held", Some(if g.reserve.is_empty() { 0.0 } else { 100.0 }), format!("{} items held in the giving reserve.", g.reserve.len())),
                part("Help given and received", Some(((given.min(3) + received.min(3)) as f64 / 6.0 * 100.0).min(100.0)), format!("{given} times helping others and {received} times helped this year (full marks at 3 each way).")),
                part("Goods to share or trade", goods, "Items held for giving or lending, cash and barter goods."),
            ]
        }
        "p_ecology" => {
            let map = crate::people::socialmap::map(conn, today)?;
            let zones = crate::people::socialmap::zones();
            let filled = zones.iter().filter(|z| map.nodes.iter().any(|n| n.kind != "member" && n.died_on.is_none() && n.rank >= z.from_rank && n.rank <= z.to_rank)).count();
            let orgs = map.nodes.iter().filter(|n| n.kind == "organization").count();
            let comms = crate::emergency::comms(conn)?;
            vec![
                part("Layers known", share(filled, zones.len()), format!("{filled} of {} layers of the Social Map have someone in them.", zones.len())),
                part("Institutions known", Some((orgs as f64 / 3.0 * 100.0).min(100.0)), format!("{orgs} organizations known: parish, town, agencies (full marks at 3).")),
                part("The household's calling order", Some(if comms.calling_order.is_empty() { 0.0 } else { 100.0 }), format!("{} people in the calling order.", comms.calling_order.len())),
            ]
        }
        "p_network" => {
            let n = crate::network::assess(conn, today)?;
            let tested = n.ties.iter().filter(|t| t.given + t.received > 0).count();
            let ei = n.balance.ei_index.map(|e| (1.0 - e.abs()) * 100.0);
            let wt = n.without_top.as_ref().map(|w| if w.reliable_before == 0 { 0.0 } else { w.reliable_left as f64 / w.reliable_before as f64 * 100.0 });
            vec![
                part("Ties tested by help", share(tested, n.ties.len()), format!("{tested} of {} ties have given or received help.", n.ties.len())),
                part("Bridges outward", Some((n.bridges.len() as f64 / 3.0 * 100.0).min(100.0)), format!("{} bridging contacts (full marks at 3).", n.bridges.len())),
                part("Close and outside ties in balance", ei, "100 when close and outside ties are even; lower when all one kind (E-I index)."),
                part("No single point of failure", Some((100.0 - n.single_points.len() as f64 * 20.0).max(0.0)), format!("{} single points of failure (20 points off each).", n.single_points.len())),
                part("Holding without the top contacts", wt, "Reliable contacts left if the three most-relied-on were gone."),
            ]
        }
        "p_complexity" => {
            let spec = specified_parts(conn, today)?;
            let gen = general_parts(conn, today)?;
            let (rev, kinds): (i64, i64) = conn.query_row(
                "SELECT COUNT(*), COUNT(cynefin) FROM (SELECT cynefin FROM after_action WHERE deleted = 0 UNION ALL SELECT cynefin FROM stress_event WHERE deleted = 0 AND ended_on IS NOT NULL)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            vec![
                part("Specified resilience", mean(&spec), "Ready for the named disasters."),
                part("General resilience", mean(&gen), "Ready for the ones nobody foresaw."),
                part("Situations named in reviews", share(kinds as usize, rev as usize), format!("{kinds} of {rev} reviews name the kind of situation (clear, complicated, complex, chaotic).")),
            ]
        }
        "p_gametheory" => {
            let g = game_figures(conn, today)?;
            vec![
                part("Reciprocity", share(g.mutual, g.tested), format!("{} of {} tested ties have help going both ways.", g.mutual, g.tested)),
                part("Assurance", share(g.sure, g.relied), format!("{} of {} people the plans rely on are confirmed.", g.sure, g.relied)),
                part("Focal points", share(g.focal_set, 3), format!("{} of 3 meeting points set (near home, outside the neighborhood, out of region).", g.focal_set)),
                part("Something to offer", Some(((g.offer_goods.min(3) + g.offer_skills.min(3)) as f64 / 6.0 * 100.0).min(100.0)), format!("{} goods to spare and {} skills to teach or trade (full marks at 3 each).", g.offer_goods, g.offer_skills)),
            ]
        }
        _ => return Err(InvError::Invalid("Unknown principle.".into())),
    })
}

/// What a principle's score means, in words.
fn reading(score: Option<f64>) -> &'static str {
    match score {
        None => "Not enough is entered yet to score it.",
        Some(s) if s >= 75.0 => "Strong: the household lives this principle well. Keep it up.",
        Some(s) if s >= 50.0 => "Sound, with clear room to grow.",
        Some(s) if s >= 25.0 => "Partly in place: the weakest parts below are the place to start.",
        Some(_) => "Barely begun: start with one part below this month.",
    }
}

fn principle_section(conn: &Connection, key: &str, today: &str, r: &mut Report) -> Result<Option<f64>, InvError> {
    let (_, name, virtue, what) = PRINCIPLES.iter().find(|p| p.0 == key).copied().ok_or_else(|| InvError::Invalid("Unknown principle.".into()))?;
    let parts = principle_parts(conn, key, today)?;
    let score = mean(&parts);
    let strong: Vec<&str> = parts.iter().filter(|p| p.score.is_some_and(|s| s >= 67.0)).map(|p| p.name.as_str()).collect();
    let weak: Vec<&str> = parts.iter().filter(|p| p.score.is_some_and(|s| s < 34.0)).map(|p| p.name.as_str()).collect();
    let mut lines = vec![what.to_string(), format!("Score: {} of 100. {}", pct(score), reading(score))];
    if !strong.is_empty() {
        lines.push(format!("Strongest: {}.", strong.join(", ")));
    }
    if !weak.is_empty() {
        lines.push(format!("Weakest: {}.", weak.join(", ")));
    }
    for p in parts.iter().filter(|p| p.score.is_some_and(|s| s < 34.0)) {
        let screen = match (key, p.name.as_str()) {
            ("p_systems", "Plans with both step lists") => "plans",
            ("p_systems", _) => "readiness",
            ("p_resilience", "Drills practiced this year") => "plans",
            ("p_resilience", _) => "testrun",
            ("p_antifragility", "Chosen stresses this year") => "testrun",
            ("p_antifragility", _) => "plans",
            ("p_community", "Help given and received") => "network",
            ("p_community", _) => "giving",
            ("p_ecology", "The household's calling order") => "plans",
            ("p_ecology", _) => "relationships",
            ("p_network", _) => "network",
            ("p_complexity", "Situations named in reviews") => "emergency",
            ("p_complexity", _) => "readiness",
            ("p_gametheory", "Focal points") => "plans",
            ("p_gametheory", "Something to offer") => "giving",
            _ => "network",
        };
        r.need(format!("{name}: {} is low. {}", p.name.to_lowercase(), p.detail), rec(format!("Raise {} ({name}).", p.name.to_lowercase()), screen, Some(format!("{name}: raise {}", p.name.to_lowercase()))).tier(3));
    }
    let mut t = Table::new(&["Part", "Score (0-100)", "From"], &[false, true, false]);
    for p in &parts {
        t.row(vec![p.name.clone(), pct(p.score.map(f64::round)), p.detail.clone()]);
    }
    r.sections.push(Section { title: format!("{name} ({virtue}): {}", pct(score)), note: None, lines, table: Some(t) });
    Ok(score)
}

pub fn principle(conn: &Connection, key: &str, today: &str) -> Result<Report, InvError> {
    let (_, name, virtue, _) = PRINCIPLES.iter().find(|p| p.0 == key).copied().ok_or_else(|| InvError::Invalid("Unknown report.".into()))?;
    let mut r = base(key, today, &format!("How the household lives {name} ({virtue}): a score from 0 to 100 with its parts, and what it means in words."))?;
    principle_section(conn, key, today, &mut r)?;
    r.sources.push("The principle's full text: About › Principles.".into());
    if key == "p_gametheory" {
        r.sources.extend([AXELROD.to_string(), SCHELLING.to_string(), CST.to_string()]);
    }
    Ok(r)
}

pub fn principles(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("principles", today, "The eight principles that guide the household, each scored and described: where it is strong and where to grow.")?;
    let mut sum = Table::new(&["Principle", "Virtue", "Score (0-100)", "In a word"], &[false, false, true, false]);
    let mut scores = vec![];
    let mut detail = Report { sections: vec![], ..r.clone() };
    for (key, name, virtue, _) in PRINCIPLES {
        let s = principle_section(conn, key, today, &mut detail)?;
        scores.push((name, s));
        sum.row(vec![name.to_string(), virtue.to_string(), pct(s.map(f64::round)), reading(s).split(':').next().unwrap_or("").trim_end_matches('.').to_string()]);
    }
    let low = scores.iter().filter_map(|(n, s)| s.map(|s| (n, s))).min_by(|a, b| a.1.total_cmp(&b.1));
    r.sections.push(Section {
        title: "The eight at a glance".into(),
        note: Some(low.map(|(n, s)| format!("Weakest now: {n} ({s:.0}). Grow it next, without letting the others slip.")).unwrap_or_else(|| "Enter more of the household to score the principles.".into())),
        lines: vec![],
        table: Some(sum),
    });
    r.sections.extend(detail.sections);
    r.exceptions = detail.exceptions;
    r.recommendations = detail.recommendations;
    r.sources.push("The principles in full: About › Principles.".into());
    Ok(r)
}

// ------------------------------------------------------------- game theory

struct GameFigures {
    tested: usize,
    mutual: usize,
    relied: usize,
    sure: usize,
    focal_set: usize,
    offer_goods: usize,
    offer_skills: usize,
}

fn game_figures(conn: &Connection, today: &str) -> Result<GameFigures, InvError> {
    let n = crate::network::assess(conn, today)?;
    let tested = n.ties.iter().filter(|t| t.given + t.received > 0).count();
    let mutual = n.ties.iter().filter(|t| t.given > 0 && t.received > 0).count();
    let (relied, sure) = assurance_people(conn, today)?.iter().fold((0, 0), |(a, b), p| (a + 1, b + usize::from(p.2 == "confirmed")));
    let focal_set = focal_points(conn, today)?.iter().filter(|f| f.1.is_some()).count();
    let g = crate::rhythm::giving::giving(conn, today)?;
    Ok(GameFigures { tested, mutual, relied, sure, focal_set, offer_goods: g.surplus.len() + g.reserve.len(), offer_skills: g.teachers.len() })
}

pub fn reciprocity(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("reciprocity", today, "Good returned for good: what the household gives and receives with each tie, as in repeated dealings where trust is built.")?;
    let n = crate::network::assess(conn, today)?;
    let mut t = Table::new(&["Tie", "Circle", "We gave", "They gave", "Balance"], &[false, false, true, true, false]);
    for tie in &n.ties {
        let balance = match (tie.given, tie.received) {
            (0, 0) => "Untested".to_string(),
            (g, rcv) if rcv >= g + 3 => "They carry more: return the kindness".into(),
            (g, rcv) if g >= rcv + 3 => "We carry more: give freely, and let them give too".into(),
            _ => "Both ways".into(),
        };
        if tie.given == 0 && tie.received >= 2 {
            r.need(format!("{} has helped {} times and has not been helped back.", tie.name, tie.received), rec(format!("Return {}'s kindness: an offer of help, a meal, a skill.", tie.name), "network", None).tier(3));
        }
        t.row(vec![tie.name.clone(), tie.circle.clone(), tie.given.to_string(), tie.received.to_string(), balance]);
    }
    let untested = n.ties.iter().filter(|t| t.given + t.received == 0).count();
    if untested > 0 && untested * 2 > n.ties.len() {
        r.need(format!("{untested} of {} ties have never been tested by help either way.", n.ties.len()), rec("Test a few ties in small ways before a crisis: lend, borrow, help with a task.", "network", Some("Test three untested ties by small help".into())));
    }
    r.sections.push(Section {
        title: "Each tie".into(),
        note: Some("In repeated dealings, starting kind, returning kindness, answering wrong justly but forgiving readily keeps cooperation going (\"tit for tat\"). Gratitude is the virtue that returns good for good; charity gives even when nothing comes back.".into()),
        lines: vec![],
        table: Some(t),
    });
    r.sources.extend([AXELROD.into(), AQUINAS_GRATITUDE.into()]);
    Ok(r)
}

/// People outside the household the plans rely on: (name, what for, "confirmed" / "unsure" / "no").
fn assurance_people(conn: &Connection, today: &str) -> Result<Vec<(String, String, String)>, InvError> {
    let trust = crate::people::trust::states(conn, today)?;
    let mut out: Vec<(String, String, String)> = vec![];
    let outside = |id: &str| -> Result<bool, InvError> {
        Ok(conn.query_row("SELECT circle_id <> ?2 FROM person WHERE id = ?1 AND deleted = 0", params![id, HOUSEHOLD], |r| r.get::<_, bool>(0)).optional()?.unwrap_or(false))
    };
    let state = |id: &str| match trust.get(id).and_then(|t| t.effective.clone()).as_deref() {
        Some("yes" | "likely") => "confirmed".to_string(),
        Some("no") => "no".into(),
        _ => "unsure".into(),
    };
    for role in crate::emergency::roles(conn)? {
        if outside(&role.person_id)? {
            out.push((role.person.clone(), format!("Plan duty: {}", role.duty_label), state(&role.person_id)));
        }
    }
    let comms = crate::emergency::comms(conn)?;
    if let Some(o) = &comms.out_of_town {
        out.push((o.name.clone(), "Out-of-town contact".into(), state(&o.id)));
    }
    for p in crate::emergency::pickups(conn)? {
        for (id, name) in p.input.authorized.iter().zip(p.authorized_names.iter()) {
            if outside(id)? {
                out.push((name.clone(), format!("May pick up {}", p.child), state(id)));
            }
        }
    }
    Ok(out)
}

pub fn assurance(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("assurance", today, "Shared efforts that work only if everyone keeps faith: who the plans rely on outside the household, and whether each is confirmed.")?;
    let people = assurance_people(conn, today)?;
    let mut t = Table::new(&["Who", "Relied on for", "Assurance"], &[false, false, false]);
    for (who, what, s) in &people {
        if s != "confirmed" {
            r.need(
                format!("{who} is relied on ({}) but is {}.", what.to_lowercase(), if s == "no" { "not expected to come" } else { "not confirmed" }),
                rec(format!("Ask {who} plainly, and agree it together, or name someone confirmed."), "relationships", Some(format!("Confirm {who}: {}", what.to_lowercase()))).tier(2),
            );
        }
        t.row(vec![who.clone(), what.clone(), match s.as_str() { "confirmed" => "Confirmed".into(), "no" => "Not coming".into(), _ => "Unsure".into() }]);
    }
    r.sections.push(Section {
        title: "Who the plans rely on".into(),
        note: Some("The stag hunt: hunters who all hold their posts take the stag; one who leaves for a hare spoils it for all. Shared efforts need assurance, said aloud and kept, so everyone can hold their post.".into()),
        lines: if people.is_empty() { vec!["No one outside the household is named in the plans yet.".into()] } else { vec![] },
        table: (!people.is_empty()).then_some(t),
    });
    r.sources.push(ROUSSEAU.into());
    Ok(r)
}

pub fn maximin(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("maximin", today, "Choosing by the worst case: for each tested scenario, how soon the first thing fails at worst, so the plan with the best worst case is known.")?;
    let scen = crate::people::scenarios();
    let mut t = Table::new(&["Scenario", "Run on", "Length (days)", "First failure, worst case (day)", "What fails"], &[false, false, true, true, false]);
    let mut worst_overall: Option<(String, i64)> = None;
    for (s, on, days, _ff, first) in latest_runs(conn)? {
        let name = scen.iter().find(|x| x.id == s).map(|x| x.name.clone()).unwrap_or(s.clone());
        let json: Option<String> = conn
            .query_row("SELECT result FROM test_run WHERE scenario = ?1 AND run_on = ?2 AND deleted = 0 ORDER BY created_at DESC LIMIT 1", params![s, on], |r| r.get(0))
            .optional()?;
        let worst = json
            .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
            .and_then(|v| v["failures"].as_array().and_then(|f| f.iter().filter_map(|x| x["worst"].as_i64().or(x["day"].as_i64())).min()));
        if let Some(w) = worst {
            if worst_overall.as_ref().is_none_or(|(_, d)| w < *d) {
                worst_overall = Some((name.clone(), w));
            }
        }
        t.row(vec![name, on, days.to_string(), worst.map(|w| w.to_string()).unwrap_or_else(|| "Outlasts the run".into()), first.map(|f| f.0).unwrap_or_default()]);
    }
    if t.rows.is_empty() {
        r.need("No scenario has been run yet: the worst cases are unknown.", rec("Run the likeliest scenarios on the Hunker-Down Test.", "testrun", None));
    }
    if let Some((n, d)) = &worst_overall {
        if *d < 3 {
            r.need(format!("At worst, {n} fails something on day {d}: under 72 hours."), rec(format!("Raise the floor for {n}: fix what fails first in its worst case."), "testrun", Some(format!("{n}: no failure before day 3, even at worst"))).tier(1));
        }
    }
    r.sections.push(Section {
        title: "Worst cases".into(),
        note: Some("Maximin: when the odds can't be known, choose the course whose worst outcome is best. It is prudence for a household that cannot afford to lose, though it is not the only rule: charity sometimes asks a risk for others.".into()),
        lines: worst_overall.map(|(n, d)| vec![format!("The weakest worst case: {n}, failing on day {d}. Strengthen that first.")]).unwrap_or_default(),
        table: Some(t),
    });
    r.sources.push(WALD.into());
    Ok(r)
}

/// The three meeting points: (which, set?).
fn focal_points(conn: &Connection, today: &str) -> Result<Vec<(&'static str, Option<String>)>, InvError> {
    let plans = crate::emergency::plans(conn, today)?;
    let first = |f: &dyn Fn(&crate::emergency::PlanInput) -> Option<String>| plans.iter().find_map(|p| f(&p.input).filter(|s| !s.trim().is_empty()));
    Ok(vec![
        ("Near home", first(&|p| p.meet_near.clone())),
        ("Outside the neighborhood", first(&|p| p.meet_far.clone())),
        ("Out of region", first(&|p| p.destination.clone())),
    ])
}

pub fn focal(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("focal", today, "Where everyone would go without being able to talk: the meeting points and defaults, set ahead and practiced.")?;
    let pts = focal_points(conn, today)?;
    let mut t = Table::new(&["Meeting point", "Where"], &[false, false]);
    for (which, at) in &pts {
        if at.is_none() {
            r.need(format!("No meeting point {}.", which.to_lowercase()), rec(format!("Set a meeting point {} on Emergency Plans.", which.to_lowercase()), "plans", None).tier(2));
        }
        t.row(vec![which.to_string(), at.clone().unwrap_or_else(|| "Not set".into())]);
        t.link_last(1, "plans");
    }
    let year_ago = (parse_date(today)? - time::Duration::days(365)).to_string();
    let drills = crate::emergency::drills(conn, today)?;
    let met = drills.iter().filter(|d| { let n = d.input.name.to_lowercase(); n.contains("meet") || n.contains("reunif") || n.contains("evacu") }).collect::<Vec<_>>();
    let practiced = met.iter().any(|d| d.logs.iter().any(|l| l.done_at.as_str() >= year_ago.as_str()));
    if !practiced {
        r.need("The meeting points have not been practiced this year: a point no one remembers is no focal point.", rec("Walk the family to each meeting point once this year, as a drill.", "plans", Some("Practice the meeting points".into())).tier(2));
    }
    let comms = crate::emergency::comms(conn)?;
    let defaults = vec![
        format!("Check-in times: {}.", comms.plan.checkin_times.clone().unwrap_or_else(|| "not set".into())),
        format!("Radio channel: {}.", comms.plan.radio_channels.clone().unwrap_or_else(|| "not set".into())),
        format!("Out-of-town contact: {}.", comms.out_of_town.as_ref().map(|o| o.name.clone()).unwrap_or_else(|| "not set".into())),
        format!("Practiced this year: {}.", if practiced { "yes" } else { "no" }),
    ];
    r.sections.push(Section {
        title: "Meeting points and defaults".into(),
        note: Some("A focal point is the answer everyone picks without a word, because it was agreed and practiced: the same corner, the same hour, the same channel.".into()),
        lines: defaults,
        table: Some(t),
    });
    // Who goes? (author, 2026-12-01): errands for the whole street, named before they are needed.
    let errands = crate::planning::errands(conn)?;
    let mut w = Table::new(&["Errand", "Who goes", "Backup"], &[false, false, false]);
    let unnamed: Vec<&str> = errands.iter().filter(|e| e.goer.is_none()).map(|e| e.name.as_str()).collect();
    for e in &errands {
        w.row(vec![e.name.clone(), e.goer.clone().unwrap_or_else(|| "No one named".into()), e.backup.clone().unwrap_or_else(|| "None".into())]);
        w.link_last(1, "readiness");
    }
    if !unnamed.is_empty() {
        r.need(
            format!("No one is named to go for {} of {} errands that serve the street: {}.", unnamed.len(), errands.len(), unnamed.join("; ")),
            rec("Name who goes, and a backup, on Readiness › Who goes?", "readiness", Some("Name who goes for each errand".into())).tier(2),
        );
    }
    r.sections.push(Section {
        title: "Who goes?".into(),
        note: Some("When one errand serves everyone, each household is tempted to wait for another to go, and if all wait, no one goes: the volunteer's dilemma. A name agreed beforehand ends the waiting.".into()),
        lines: vec![],
        table: Some(w),
    });
    r.sources.push(SCHELLING.into());
    r.sources.push(NORDSTROM.into());
    Ok(r)
}

pub fn bargaining(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("bargaining", today, "What the household brings to an exchange and what it lacks, and how long it can hold if no trade is made: its fallback.")?;
    let g = crate::rhythm::giving::giving(conn, today)?;
    let x = crate::readiness::compute(conn, today)?;
    let weakest = x.lifelines.iter().filter_map(|l| l.days.map(|d| (l.name.clone(), d))).min_by(|a, b| a.1.total_cmp(&b.1));
    let lacks: Vec<String> = x.lifelines.iter().filter(|l| l.status == "out" || l.status == "low").map(|l| format!("{} ({} days)", l.name, d1(l.days))).collect();
    let goods: Vec<String> = g.surplus.iter().map(|s| format!("{} ({:.1} {})", s.name, s.givable, s.unit)).collect();
    let skills: Vec<String> = g.teachers.iter().map(|t| format!("{} ({})", t.skill, t.person)).collect();
    if goods.is_empty() && skills.is_empty() {
        r.need("The household has nothing set aside to offer: no surplus above the floor and no skill to teach.", rec("Build a small surplus of tradeable goods, and practice a skill to the level of teaching.", "giving", Some("Something to offer in an exchange".into())).tier(3));
    }
    r.sections.push(Section {
        title: "The fallback (if no trade is made)".into(),
        note: Some("The stronger the fallback, the less a hard bargain can press: a household that can wait need not accept an unjust offer.".into()),
        lines: vec![
            weakest.map(|(n, d)| format!("Without trading, the household holds {d:.1} days, limited by {n}.")).unwrap_or_else(|| "No lifeline is measured yet.".into()),
            format!("What it lacks: {}.", list_or(&lacks, "nothing under target")),
        ],
        table: None,
    });
    r.sections.push(Section {
        title: "What it brings".into(),
        note: None,
        lines: vec![format!("Goods above the floor: {}.", list_or(&goods, "none")), format!("Skills to teach: {}.", list_or(&skills, "none"))],
        table: None,
    });
    r.sources.push(NASH.into());
    Ok(r)
}

pub fn barter(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("barter", today, "Fair exchange in hard times: what to offer, what to seek, a reference value for each, the just price, and how to settle a quarrel.")?;
    let g = crate::rhythm::giving::giving(conn, today)?;
    let home = crate::money::household(conn)?;
    let mut offer = Table::new(&["Could offer", "Amount to spare", "Reference value (last price paid)"], &[false, true, true]);
    for s in &g.surplus {
        let cents: Option<i64> = conn
            .query_row("SELECT cost_cents * 1.0 / NULLIF(quantity, 0) FROM lot WHERE product_id = ?1 AND deleted = 0 AND cost_cents IS NOT NULL AND (currency IS NULL OR currency = ?2) ORDER BY acquired_on DESC LIMIT 1", rusqlite::params![&s.product_id, &home], |r| r.get::<_, Option<f64>>(0))
            .optional()?
            .flatten()
            .map(|c| c.round() as i64);
        offer.row(vec![s.name.clone(), format!("{:.1} {}", s.givable, s.unit), cents.map(|c| format!("{} each", crate::money::fmt(c, None, &home))).unwrap_or_else(|| "—".into())]);
    }
    let x = crate::readiness::compute(conn, today)?;
    let seek: Vec<String> = x.lifelines.iter().filter(|l| l.status == "out" || l.status == "low").map(|l| format!("{}: {}", l.name, l.limiting.clone().unwrap_or_else(|| "more of it".into()))).collect();
    r.sections.push(Section { title: "What to offer".into(), note: Some("Only what is above the floor, so trading never puts the household below what it needs.".into()), lines: vec![], table: Some(offer) });
    r.sections.push(Section { title: "What to seek".into(), note: None, lines: if seek.is_empty() { vec!["Nothing is under target now.".into()] } else { seek }, table: None });
    r.sections.push(Section {
        title: "Dealing justly".into(),
        note: Some("The just price: ask what a thing is worth, not what another's need will pay. Profiting from a neighbor's distress is a wrong, even when he would agree to it.".into()),
        lines: vec![
            "Say what you have and what you need plainly; hidden faults in a good must be told.".into(),
            "Meet on interests, not positions: what each side truly needs often fits together better than either first asks.".into(),
            "Keep each bargain made, and write down larger ones.".into(),
            "When the other cannot pay, consider giving: some exchanges belong to charity, not trade.".into(),
        ],
        table: None,
    });
    r.sections.push(Section {
        title: "Settling a quarrel".into(),
        note: Some("From the Library's sources: the Gospel's order of correction, and Follett's integration. The full guide: Library › Resolving a quarrel (Practical › Economics › Relationships and communication).".into()),
        lines: vec![
            "First, go to the person alone, calmly, and tell the fault between you and him (Matthew 18:15).".into(),
            "If he will not hear, bring one or two others as witnesses (Matthew 18:16).".into(),
            "If still not, bring it to the community: the heads of the households, the parish (Matthew 18:17).".into(),
            "Look for integration, an answer that meets both sides' real interests, before compromise, and never domination (Follett).".into(),
            "Listen until you can say the other's side back to his satisfaction, then speak.".into(),
        ],
        table: None,
    });
    r.sources.extend([JUST_PRICE.into(), CONFLICT.into(), NASH.into()]);
    Ok(r)
}

// ------------------------------------------------------------ defense (batch G)

/// The eight areas of the Defense and security readiness report, the library
/// skills that cover each (Security and Protection; Strategy, Logistics and
/// Intelligence; and a few from Navigation and Hunting), and where to read.
pub const DEFENSE_AREAS: &[(&str, &[&str], &str)] = &[
    ("Safe arms handling", &["Firearm safety", "Marksmanship", "Firearm cleaning and maintenance", "Archery", "Bowhunting", "Hunter safety"], "FM 23-9 Rifle Marksmanship"),
    ("Awareness and early warning", &["Situational awareness", "Scouting and observation", "Neighborhood watch", "Counter-surveillance and blending in (the grey man)", "Tracking"], "FM 21-45 Scouting and Patrolling; Baden-Powell, My Adventures as a Spy"),
    ("Hardening and cover", &["Home security and hardening", "Field fortification and cover"], "FM 5-103 Survivability"),
    ("Defense of persons", &["Self-defense", "Martial arts", "De-escalation", "Crowd and civil-disturbance control"], "FM 3-19.15 Civil Disturbance Operations"),
    ("Tactics and rescue", &["Small-unit tactics (movement, patrols, defense)", "Building search and clearing", "Rescue and personnel recovery", "Search and rescue"], "FM 7-8 Infantry Rifle Platoon and Squad; FM 3-06.11; Felix 3-50 Personnel Recovery"),
    ("Logistics and supply lines", &["Logistics and supply lines", "Emergency planning"], "Thorpe, Pure Logistics"),
    ("Intelligence and judgment", &["Intelligence gathering and analysis", "Reading people (behavior and deception cues)", "Planning and strategy (estimating the situation)", "Terrain and map-based planning", "Navigation and map reading"], "Heuer, Psychology of Intelligence Analysis; FM 2-22.3"),
    ("Emergency response", &["CERT disaster response", "Fire safety and extinguishers"], "CERT basic training"),
];

/// The Library books for each defense area: (area, [(manifest key, title)]).
pub const DEFENSE_BOOKS: &[(&str, &[(&str, &str)])] = &[
    ("Safe arms handling", &[("manual-fm-23-9", "FM 23-9 Rifle Marksmanship")]),
    ("Awareness and early warning", &[("manual-scouting-patrolling-1943", "FM 21-45 Scouting and Patrolling"), ("manual-baden-powell-spy", "Baden-Powell, My Adventures as a Spy")]),
    ("Hardening and cover", &[("manual-fm-5-103", "FM 5-103 Survivability")]),
    ("Defense of persons", &[("manual-fm-3-19-15", "FM 3-19.15 Civil Disturbance Operations")]),
    ("Tactics and rescue", &[("manual-fm-7-8", "FM 7-8 Infantry Rifle Platoon and Squad"), ("manual-fm-3-06-11", "FM 3-06.11 Combined Arms Operations in Urban Terrain"), ("manual-jp-3-50", "Felix 3-50 Personnel Recovery")]),
    ("Logistics and supply lines", &[("manual-thorpe-pure-logistics", "Thorpe, Pure Logistics")]),
    ("Intelligence and judgment", &[("manual-heuer-psychology-analysis", "Heuer, Psychology of Intelligence Analysis"), ("manual-fm-2-22-3", "FM 2-22.3 Human Intelligence Collector Operations")]),
    ("Emergency response", &[("manual-fema-cert", "CERT Basic Training Participant Manual")]),
];

/// "Where to learn": one row per book, each opening the book in the Library.
pub(crate) fn where_to_learn() -> Table {
    let mut t = Table::new(&["Area", "Book"], &[false, false]);
    for (area, books) in DEFENSE_BOOKS {
        for (i, (key, title)) in books.iter().enumerate() {
            t.row(vec![if i == 0 { area.to_string() } else { String::new() }, title.to_string()]);
            t.link_book(1, key);
        }
    }
    t
}

const FM_7_8: &str = "FM 7-8 Infantry Rifle Platoon and Squad (Army, 1992) and FM 21-75 Combat Skills of the Soldier (Army, 1984), in the Library.";
const CERT: &str = "FEMA, Community Emergency Response Team (CERT) Basic Training.";
const SELF_DEFENSE: &str = "St Thomas Aquinas, Summa Theologiae II-II, q. 64, a. 7: defending oneself and one's own is lawful, with no more force than is needed.";

/// One held skill: who, which skill, the level, in the household or not, and trust.
struct Held {
    person: String,
    skill: String,
    level: i64,
    home: bool,
    trust: Option<String>,
}

fn holders(conn: &Connection) -> Result<Vec<Held>, InvError> {
    let mut st = conn.prepare(
        "SELECT p.name, s.name, ps.level, p.circle_id = ?1, p.trust FROM person_skill ps JOIN person p ON p.id = ps.person_id JOIN skill s ON s.id = ps.skill_id
         WHERE ps.deleted = 0 AND p.deleted = 0 AND s.deleted = 0 ORDER BY ps.level DESC, p.name",
    )?;
    let rows = st.query_map([HOUSEHOLD], |r| Ok(Held { person: r.get(0)?, skill: r.get(1)?, level: r.get(2)?, home: r.get(3)?, trust: r.get(4)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn defense(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base(
        "defense",
        today,
        "Can the household protect itself and advance its interests? Who knows what in defense, tactics, rescue, logistics and intelligence; where nobody does; who outside the household could help; and the means on hand, kept safely.",
    )?;
    let held = holders(conn)?;
    let mut t = Table::new(&["Area", "In the household", "Outside the household (trusted)", "State"], &[false, false, false, false]);
    let mut covered = 0;
    for (area, skills, read) in DEFENSE_AREAS {
        let fits = |h: &&Held| skills.iter().any(|s| s.eq_ignore_ascii_case(&h.skill));
        let home: Vec<&Held> = held.iter().filter(fits).filter(|h| h.home && h.level >= 2).collect();
        let mut able: Vec<&str> = home.iter().filter(|h| h.level >= 3).map(|h| h.person.as_str()).collect();
        able.sort_unstable();
        able.dedup();
        let outside: Vec<String> = held
            .iter()
            .filter(fits)
            .filter(|h| !h.home && h.level >= 3 && matches!(h.trust.as_deref(), Some("yes" | "likely")))
            .map(|h| format!("{} ({})", h.person, h.skill))
            .collect();
        let state = match (able.len(), home.is_empty()) {
            (n, _) if n >= 2 => "Covered",
            (1, _) => "One person",
            (_, false) => "Practiced only",
            _ => "Nobody",
        };
        let low = area.to_lowercase();
        match state {
            "Covered" => covered += 1,
            "One person" => {
                covered += 1;
                r.need(
                    format!("{area}: only {} is proficient.", able[0]),
                    rec(format!("Have {} train a second person in {low}.", able[0]), "skills", Some(format!("A second person proficient in {low}"))).kind("skill").tier(2),
                );
            }
            _ => r.need(
                format!("{area}: nobody in the household is proficient{}.", if outside.is_empty() { "" } else { "; there is trusted help outside it" }),
                rec(format!("Train someone in {low}: start with {}, and read {read}.", skills[0].to_lowercase()), "skills", Some(format!("Someone proficient in {low}"))).kind("skill").tier(2),
            ),
        }
        let in_home: Vec<String> = home.iter().map(|h| format!("{} ({}, {})", h.person, h.skill, crate::planning::level_name(h.level))).collect();
        t.row(vec![area.to_string(), list_or(&in_home, "—"), list_or(&outside, "—"), state.into()]);
    }
    r.sections.push(Section {
        title: "Who knows what".into(),
        note: Some(format!(
            "{covered} of {} areas have someone at Proficient or Can teach. Covered means two people, so the household keeps it if one is away or hurt.",
            DEFENSE_AREAS.len()
        )),
        lines: vec![],
        table: Some(t),
    });

    // The means on hand, kept safely (the child-safety rule stands: see rhythm's unsecured reminder).
    let mut lines = vec![];
    for s in ["Firearms", "Ammunition", "Archery", "Knives and edged tools", "Non-lethal defense", "Home security", "Protective gear"] {
        lines.push(format!("{s}: {}.", list_or(&on_hand(conn, 5, &[s])?, "none recorded")));
    }
    let mut st = conn.prepare(
        "SELECT p.name FROM product p JOIN category c ON c.id = p.category_id
         WHERE p.deleted = 0 AND c.code = 5 AND json_extract(p.attributes, '$.secured_how') = 'Not secured'
           AND (SELECT COALESCE(SUM(l.on_hand), 0) FROM lot_on_hand l WHERE l.product_id = p.id) > 0 ORDER BY p.name",
    )?;
    let unsecured: Vec<String> = st.query_map([], |x| x.get::<_, String>(0))?.collect::<Result<_, _>>()?;
    for n in &unsecured {
        r.need(
            format!("Not secured: {n}. Children live in this home."),
            rec("Lock it in a safe, lockbox or locked cabinet, then update How it is secured.", "inventory", None).tier(1),
        );
    }
    r.sections.push(Section {
        title: "Means on hand".into(),
        note: Some("Every weapon is kept locked where children live. Lawful carry and transport are the household's own responsibility.".into()),
        lines,
        table: None,
    });
    r.sections.push(Section {
        title: "Where to learn".into(),
        note: Some("Each book opens in the Library (Practical Knowledge › Politics: the common life › War, scouting and intelligence, and Defense, rescue and logistics).".into()),
        lines: vec![],
        table: Some(where_to_learn()),
    });
    r.sections.push(Section {
        title: "The limits".into(),
        note: None,
        lines: vec![
            "Defense is lawful: protecting the household and neighbors with no more force than is needed; a rescue only when it can succeed without greater harm.".into(),
            "First choose de-escalation, distance, and help from lawful authority wherever it can come.".into(),
            "Self-defense law differs by state, county and city: when force may be used, whether there is a duty to retreat, the defense of one's home, and how weapons may be carried, transported and stored. Learn the rules where the household lives and wherever it travels; the books here teach skills, not the law.".into(),
        ],
        table: None,
    });
    r.sources.extend([FM_7_8.into(), CERT.into(), SELF_DEFENSE.into()]);
    Ok(r)
}
