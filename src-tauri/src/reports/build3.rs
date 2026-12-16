//! Batch A reports: Redundancies, Too Many Chiefs, In Memory, and Judgments and
//! thresholds; plus the "How to read this" explainer every report carries.
//!
//! ```text
//! plan_role (lead / backup) ─┬─► Redundancies: people per duty against the backups wanted
//! pathways per need ─────────┘                 (vital: 2 backups; others: 1; Settings)
//! plan_role (lead)  ─────────────► Too Many Chiefs: two leads for one duty; more people in
//!                                   charge than one for every three people
//! person_death ──────────────────► In Memory: last assignments, ties, what is still open
//! thresholds::SPECS ─────────────► Judgments and thresholds
//! ```

use super::build::base;
use super::thresholds;
use super::{rec, Report, Section, Table};
use crate::emergency;
use crate::household::relations::HOUSEHOLD;
use crate::inventory::InvError;
use rusqlite::Connection;
use std::collections::BTreeSet;

/// Vital duties and needs get more backups.
pub const VITAL_DUTIES: &[&str] = &["children", "medicine", "communications"];
pub const VITAL_NEEDS: &[&str] = &["water", "heat", "medicine"];

/// Each scope a duty is planned in: every plan, then each plan by name.
fn scopes(conn: &Connection, today: &str) -> Result<Vec<(Option<String>, String)>, InvError> {
    let mut out = vec![(None, "Every plan".to_string())];
    for p in emergency::plans(conn, today)? {
        out.push((Some(p.id.clone()), p.input.title.clone()));
    }
    Ok(out)
}

/// (people, leads) for a duty in a scope: roles for every plan count in each plan too.
fn cover(roles: &[emergency::Role], duty: &str, scope: &Option<String>) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut people = BTreeSet::new();
    let mut leads = BTreeSet::new();
    for r in roles.iter().filter(|r| r.duty == duty && (r.plan_id.is_none() || &r.plan_id == scope)) {
        people.insert(r.person.clone());
        if r.lead {
            leads.insert(r.person.clone());
        }
    }
    (people, leads)
}

pub fn redundancies(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("redundancies", today, "Whether every duty and every need has a backup, with more backups for what is most vital.")?;
    let vital = thresholds::get(conn, "vital_backups")? as usize;
    let other = thresholds::get(conn, "other_backups")? as usize;
    let roles = emergency::roles(conn)?;
    let used: BTreeSet<&str> = roles.iter().map(|x| x.duty.as_str()).collect();
    let mut t = Table::new(&["Duty", "Plan", "Lead", "Backups", "Wanted", "Status"], &[false, false, false, true, true, false]);
    for (duty, label) in emergency::DUTIES {
        let is_vital = VITAL_DUTIES.contains(duty);
        if !is_vital && !used.contains(duty) {
            continue;
        }
        let want = if is_vital { vital } else { other };
        // A duty set for every plan is one row; a duty set plan by plan is one row per plan.
        let per_plan = roles.iter().any(|x| x.duty == *duty && x.plan_id.is_some());
        for (sid, sname) in scopes(conn, today)?.iter().filter(|(s, _)| per_plan || s.is_none()) {
            let (people, leads) = cover(&roles, duty, sid);
            if per_plan && sid.is_none() && people.is_empty() {
                continue;
            }
            let backups = people.len().saturating_sub(1);
            let status = if people.is_empty() {
                "NOBODY"
            } else if leads.is_empty() {
                "NO LEAD"
            } else if backups < want {
                "SHORT"
            } else {
                "OK"
            };
            if status != "OK" {
                let e = match status {
                    "NOBODY" => format!("{label} ({sname}): nobody is named{}.", if is_vital { "; it is a vital duty" } else { "" }),
                    "NO LEAD" => format!("{label} ({sname}): only backups are named; choose who leads it."),
                    _ => format!("{label} ({sname}): {backups} backup{} of {want} wanted.", if backups == 1 { "" } else { "s" }),
                };
                let x = match status {
                    "NOBODY" => rec(format!("Name a lead and {want} backup{} for {} ({sname}).", if want == 1 { "" } else { "s" }, label.to_lowercase()), "plans", Some(format!("{label}: a lead and {want} backup{}", if want == 1 { "" } else { "s" }))).tier(2),
                    "NO LEAD" => rec(format!("Choose who leads {} ({sname}).", label.to_lowercase()), "plans", None),
                    _ => rec(format!("Add a backup for {} ({sname}), and teach them the duty.", label.to_lowercase()), "plans", Some(format!("{label}: {want} backup{}", if want == 1 { "" } else { "s" }))).tier(2),
                };
                r.need(e, x);
            }
            t.row(vec![
                format!("{label}{}", if is_vital { " (vital)" } else { "" }),
                sname.clone(),
                if leads.is_empty() { "—".into() } else { leads.iter().cloned().collect::<Vec<_>>().join(", ") },
                backups.to_string(),
                want.to_string(),
                status.into(),
            ]);
        }
    }
    r.sections.push(Section {
        title: "Duties".into(),
        note: Some(format!("Backups are everyone named for the duty after the first. Vital duties want {vital}; the others {other} (Settings › Thresholds).")),
        lines: vec![],
        table: Some(t),
    });
    let rd = crate::readiness::compute(conn, today)?;
    let paths = crate::planning::pathways(conn, &rd)?;
    let mut t = Table::new(&["Need", "Independent ways", "Wanted", "Status", "Ways"], &[false, true, true, false, false]);
    for n in &paths {
        let is_vital = VITAL_NEEDS.contains(&n.need.as_str());
        let want = 1 + if is_vital { vital } else { other };
        let ok = n.independent >= want;
        if !ok {
            r.need(
                format!("{}: {} independent way{} of {want} wanted{}.", n.name, n.independent, if n.independent == 1 { "" } else { "s" }, if n.grid && n.independent == 0 { " (the grid alone)" } else { "" }),
                rec(format!("Add another independent way to meet {}: one that doesn't fail for the same reason as the others.", n.name.to_lowercase()), "readiness", Some(format!("{}: {want} independent ways", n.name))).kind("pathway").tier(1),
            );
        }
        t.row(vec![
            format!("{}{}", n.name, if is_vital { " (vital)" } else { "" }),
            n.independent.to_string(),
            want.to_string(),
            if ok { "OK".into() } else { "SHORT".into() },
            n.pathways.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join("; "),
        ]);
    }
    r.sections.push(Section {
        title: "Needs: ways to meet each one".into(),
        note: Some("An independent way is one that doesn't hang on the grid (from Inventory, skills, or entered on Readiness). One way plus its backups.".into()),
        lines: vec![],
        table: Some(t),
    });
    r.sections.push(Section {
        title: "Why backups matter".into(),
        note: None,
        lines: vec![
            "A household survives as a group: when the one person who does a thing is hurt, away or overwhelmed, the thing stops unless someone else can step in.".into(),
            "The same holds for supplies and ways: one water source is one failure away from none.".into(),
            "Optimal redundancy is not \"as many as possible\": every backup costs time to train and money to keep. At least one for everything, more for what life depends on.".into(),
        ],
        table: None,
    });
    Ok(r)
}

pub fn chiefs(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("chiefs", today, "Whether the household has too many people in charge: two leads for the same duty, or more leaders than it needs.")?;
    let per = thresholds::get(conn, "people_per_lead")?.max(1.0);
    let roles = emergency::roles(conn)?;
    let members: i64 = conn.query_row("SELECT count(*) FROM person WHERE deleted = 0 AND circle_id = ?1", [HOUSEHOLD], |x| x.get(0))?;
    let mut t = Table::new(&["Duty", "Plan", "Leads"], &[false, false, false]);
    for (duty, label) in emergency::DUTIES {
        for (sid, sname) in scopes(conn, today)? {
            let (_, leads) = cover(&roles, duty, &sid);
            // A duty set for every plan is only reported once, under "Every plan".
            if sid.is_some() && !roles.iter().any(|x| x.duty == *duty && x.plan_id == sid) {
                continue;
            }
            if leads.len() > 1 {
                r.need(
                    format!("{label} ({sname}) has {} leads: {}. Choose one; make the others backups.", leads.len(), leads.iter().cloned().collect::<Vec<_>>().join(", ")),
                    rec(format!("Keep one lead for {} ({sname}); make the others backups.", label.to_lowercase()), "plans", None),
                );
            }
            if !leads.is_empty() {
                t.row(vec![label.to_string(), sname.clone(), leads.iter().cloned().collect::<Vec<_>>().join(", ")]);
            }
        }
    }
    let in_charge: BTreeSet<&str> = roles.iter().filter(|x| x.lead).map(|x| x.person.as_str()).collect();
    let allowed = ((members as f64) / per).ceil().max(1.0) as usize;
    if members > 0 && in_charge.len() > allowed {
        r.need(
            format!(
                "{} people lead duties in a household of {members}: about {allowed} would do (one for every {} people). Gather the leads under fewer people; the rest back them up.",
                in_charge.len(),
                per
            ),
            rec(format!("Gather the leads under about {allowed} people; the rest become their backups."), "plans", None),
        );
    }
    let head = crate::household::stages::supreme_head(conn, today)?;
    let succession = crate::emergency::network::succession(conn)?;
    let mut lines = vec![format!(
        "In charge of at least one duty: {} of {members} ({}). About {allowed} would do.",
        in_charge.len(),
        if in_charge.is_empty() { "nobody yet".to_string() } else { in_charge.iter().cloned().collect::<Vec<_>>().join(", ") }
    )];
    match &head {
        Some(h) => lines.push(format!("The final word: {}, the supreme head of household ({}). It is more responsibility and burdens, not power over the others.", h.name, h.reason)),
        None => r.need("No head of household is marked: choose one on the Household screen.", rec("Mark the head of household.", "household", None)),
    }
    if !succession.is_empty() {
        lines.push(format!("If they can't, in order: {}.", succession.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")));
    }
    r.sections.push(Section { title: "Who is in charge".into(), note: None, lines, table: None });
    r.sections.push(Section {
        title: "Leads by duty".into(),
        note: Some("One lead for each duty, with backups behind them. Two leads for the same duty is how orders cross in a crisis.".into()),
        lines: vec![],
        table: Some(t),
    });
    r.sections.push(Section {
        title: "Why it matters".into(),
        note: None,
        lines: vec![
            "Bottlenecks (everything through one person) and too many chiefs (everyone directing) both fail under stress. The aim is the middle: one clear lead per duty, with backups who know they are backups.".into(),
        ],
        table: None,
    });
    Ok(r)
}

pub fn memory(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("memory", today, "Those who have died: their last assignments, who they were tied to, and what is still waiting for someone to take up.")?;
    let ms = crate::household::stages::memorials(conn)?;
    if ms.is_empty() {
        r.sections.push(Section { title: "No one recorded".into(), note: Some("A death is entered under the date of birth, on the Household screen or a contact's page.".into()), lines: vec![], table: None });
    }
    for m in &ms {
        let open = crate::household::stages::left_open(conn, &m.person_id, today).unwrap_or_default();
        for o in &open {
            r.need(
                format!("{} left: {}. Hand it over on the Household screen (In memory, What they left).", m.name, o.what),
                rec(format!("Hand over what {} left (Household › In memory › What they left).", m.name), "household", None),
            );
        }
        let mut lines = vec![format!("Died {}{}.", m.died_on, m.note.as_ref().map(|n| format!(" · {n}")).unwrap_or_default())];
        lines.push(if m.household { "A member of the household.".into() } else { "A relation outside the household.".into() });
        if !m.associated.is_empty() {
            lines.push(format!("Ties: {}.", m.associated.join("; ")));
        }
        lines.push(if m.last_roles.is_empty() { "Last assignments: none recorded.".into() } else { format!("Last assignments: {}.", m.last_roles.join("; ")) });
        if !open.is_empty() {
            lines.push(format!("Still to hand over: {}.", open.len()));
        }
        r.sections.push(Section { title: format!("In memory of {}", m.name), note: None, lines, table: None });
    }
    Ok(r)
}

pub fn judgments(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("judgments", today, "Every line the app draws, where it comes from, and which ones you can change in Settings › Thresholds.")?;
    let list = thresholds::list(conn)?;
    let mut t = Table::new(&["Threshold", "In use", "Default", "Change it", "Used in", "Why"], &[false, true, true, false, false, false]);
    for x in &list {
        let v = |n: f64| format!("{} {}", trim(n), x.unit);
        if x.editable && (x.value - x.default).abs() > 1e-9 {
            r.need(
                format!("{} is set to {} (the default is {}).", x.name, v(x.value), v(x.default)),
                rec("Confirm each changed threshold still fits the household, or reset it.", "settings", None),
            );
        }
        t.row(vec![
            x.name.clone(),
            v(x.value),
            v(x.default),
            if x.editable { "Settings › Thresholds".into() } else { "Fixed (ask to change it)".into() },
            x.used_in.clone(),
            x.why.clone(),
        ]);
    }
    r.sections.push(Section {
        title: "Thresholds".into(),
        note: Some("Changed values are listed under Needs action, so a changed line is never forgotten.".into()),
        lines: vec![],
        table: Some(t),
    });
    r.sources.push("Krackhardt, D. and Stern, R. N. (1988), the E-I index; Ballou, Rahardja and Sakai (2002) on road circuity; U.S. Census Bureau 2024 population estimates.".into());
    Ok(r)
}

fn trim(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "How to read this": what the report is for, how to read its figures, and what to do.
pub fn how_to_read(key: &str) -> Vec<String> {
    let lines: &[&str] = match key {
        "readiness" => &[
            "Days are how long each need lasts on what is on hand, for this household, at normal and reduced rations.",
            "A milestone badge means every need reaches that length (72 hours, 2 weeks, 1 month and so on).",
            "The weakest need sets the household's real length: fix the shortest line first.",
            "Goals underway are shown beside the figures, never inside them: a radio planned is not a radio on hand. A goal on pace counts as partly covered, by how much of it is done; behind or overdue counts nothing.",
        ],
        "testrun" => &[
            "Each run plays one disaster day by day; a failure is the day something runs out.",
            "Best, likely and worst show the range: plan for the worst day, hope for the likely one.",
            "The earliest failure is the one to fix first, since it moves the household's limit outward.",
        ],
        "nutrition" => &[
            "Calories, protein, carbohydrate and fat are compared with each person's daily need.",
            "Shelf-stable days count only food that keeps without power; power-dependent days fall away in an outage.",
            "A short micronutrient is a slow risk, not an emergency: plan to cover it over months.",
            "Each person, eating from storage: what one person would take in a day eating the store at their own energy need, against their need and upper limit.",
            "Short names the foods on hand richest in the nutrient and foods to buy; Over names the foods that supply most of it, to eat less of or spread out.",
            "What too little or too much can cause is general information from MedlinePlus (U.S. National Library of Medicine), not medical advice.",
        ],
        "expiry" => &[
            "Items are grouped by when they expire: within 30, 90 and 365 days.",
            "Eat or give what expires first; the waste log shows what was lost, so buying can change.",
            "Waste rising two months running is a warning sign (buying more than is used).",
        ],
        "shopping" => &[
            "This is the STOCKPILE's list. Everyday supplies are not tracked here; they are used first in an emergency, and the stockpile after.",
            "Sorted by Maslow tier (survival first): water, food, medicine and warmth, then safety, then the rest, the order FEMA and Ready.gov give.",
            "Buy from the top down; lower lines can wait if money is short. Shopping trip mode splits what you spend across the tiers.",
            "Spending by month and tier shows where the money went.",
        ],
        "goals" => &[
            "Each goal shows how far along it is against where it should be by now.",
            "The monthly amounts are what each goal still needs, spread over the months left; STRETCH means the goals together ask more than the household can give.",
            "If this fails shows the anti-vision of a goal that is slipping: what happens if nothing changes.",
        ],
        "skills" => &[
            "Levels run Novice, Practiced, Proficient, Can teach; Proficient or better counts as able to do it.",
            "A skill not practiced for a long while fades: practice dates show which ones.",
            "Certificates nearing expiry are listed first.",
        ],
        "giving" => &[
            "Givable now is what is above the household's own reserve.",
            "Every gift needs a head of household's approval; the history shows who gave what, and when.",
        ],
        "locations" => &[
            "What is where, by place, room and storage; the grab list shows what leaves first in an evacuation.",
            "Use it for audits: walk the house with it and mark what is missing.",
        ],
        "longevity" => &[
            "Repairs, maintenance due, and items worn or failing most often.",
            "Every item has a longevity score from 0 to 100 on five parts: dependency, shelf life, service life, repairability and maintenance (the Adjuvandum Longevity Standard, defined at the end). Food shelf life comes from USDA FoodKeeper; the rest are estimates until you rate them on the item's page.",
            "Upgrade the weakest items before they fail when they are needed, and keep a lower-tech way beside each high-tech one.",
        ],
        "medical" => &[
            "Each person's medicines and supplements with dose, times, prescriber, pharmacy and refills, then the shared cabinet and the dosing schedule.",
            "Days left share the stock among everyone on the same medicine. A prescription under 7 days is critical (refills take time); 7 to 30 days, or a refill due within a week, is a caution.",
            "Children's doses come only from published tables (AAP, WHO, the label), by weight first, then age; where no source gives a dose for an age, none is given.",
            "Allergies and the herb cautions that apply to each person follow.",
            "A warning means check with a clinician before using that herb; never stop a prescribed medicine on the strength of this page.",
        ],
        "calling" => &[
            "Call in tiers: the household first, then your bridges (the calling order and the out-of-town contact), then the wider circles.",
            "Each child stays with the adults named; anyone who needs care stays with their next of kin.",
            "\"Would show up\" counts a tie that has not been confirmed or tested in a year as unsure: reconfirm it before you count on it.",
            "Print it for the binder or the car: when the phones are jammed, a paper list still works.",
        ],
        "plans" => &[
            "Meeting places, contacts, the communications plan and the drill log, in one place.",
            "A plan not drilled is a guess: the drill log shows when each was last practiced.",
        ],
        "honesty" => &[
            "Reminders put off more than once, and targets lowered, are listed so readiness isn't quietly flattered.",
            "Each line is a choice to look at again, not a failure.",
        ],
        "redundancies" => &[
            "Backups are the people named for a duty after the first, or the ways to meet a need after the first.",
            "Wanted is the number of backups the household has chosen: more for vital duties and needs (Settings › Thresholds).",
            "SHORT means fewer backups than wanted; NOBODY or NO LEAD comes first.",
        ],
        "chiefs" => &[
            "Each duty should have one lead; two leads for the same duty in the same plan is listed under Needs action.",
            "In charge counts everyone who leads at least one duty, against about one for every three people.",
            "The supreme head has the final word; the succession says who takes it if they can't.",
        ],
        "memory" => &[
            "One section for each person who has died, with their last assignments and ties.",
            "Anything they held that no one has taken up yet is listed under Needs action.",
        ],
        "judgments" => &[
            "Every threshold the app uses, its value now, and where it comes from.",
            "Those marked Settings › Thresholds can be changed by the household; the others are fixed judgments or decided rules.",
            "A value changed from its default is listed under Needs action.",
        ],
        "cascades" => &[
            "Each section imagines one thing failing (grid power, water, fuel, a service, or a person) and follows what fails next.",
            "Round 1 fails directly; round 2 fails because something in round 1 did; a long chain is a hidden weakness.",
            "A backup that is on hand keeps a system running and is listed under the section. Add backups to vital systems first.",
        ],
        "diversity" => &[
            "For each need, the ways to meet it are sorted into five kinds: stored, produced, skill, community and grid.",
            "Diversity (0-100) is Shannon's index: higher when there are more kinds and they share the load evenly.",
            "Many ways of one kind can all fail together, as when every light needs batteries. A different kind is worth more than more of the same.",
        ],
        "resilience" => &[
            "Specified resilience is readiness for the disasters the household has named: tested scenarios, set triggers, full plans, and goals on pace closing the gaps.",
            "General resilience is readiness for surprises: skills, varied ways to meet each need, goods to share or trade, and able hands.",
            "Each part is scored 0-100 and the two totals are their averages. A wide gap between the two shows where to work next.",
        ],
        "practice" => &[
            "Each row is a drill: how long it took the first time, the latest time, and the best.",
            "Times should fall as the household practices. A slower time is a question for the review, not a failure.",
            "A drill practiced but not timed can't show the loop: time it next run.",
        ],
        "tipping" => &[
            "A tipping point is where coping turns into failing. Here it is the 72-hour floor and the household's target, lifeline by lifeline.",
            "The margin is the days left before the line is crossed. The smallest margin is the nearest tipping point.",
            "Trigger lines tied to a plan show what reading outside should set the household moving before it gets there.",
        ],
        "orientation" => &[
            "Every person needs a place: usefulness empowers, and idleness through despair and fear cripples. Rest and recollection are not idleness.",
            "Roles are suggested from careers (the O*NET database), skills held and interests, and steered by age and carrying ability; a person takes a role up on their Household profile.",
            "The six settings run from an inconvenience, through disruption, grid-down, displacement and collapse, to starting over. From age 6, a setting with no role taken up is flagged; ages 4 and 5 get chores as encouragement only.",
            "Vital roles with no one in the household are listed, with who could take them up or who in the network could help.",
            "Specialties (skills at Proficient or above) should be known at Practiced by 1 to 3 others, by the size of the inner network: more hands lighten the load.",
        ],
        "domains" => &[
            "Reviews can name the kind of situation it was: clear, complicated, complex or chaotic (the Cynefin framework).",
            "Each kind calls for a different response; the table checks whether the household has what fits each one it has met.",
            "Naming the kind is optional. The more reviews name it, the truer this report becomes.",
        ],
        "core" => &[
            "The core 20% are the needs the Rule of Threes puts first: without them people are lost in hours or days. It is guidance, not a measured statistic.",
            "Each core need shows what is on hand and its days covered: Missing means nothing is stocked; Under target means it runs short of the household's target.",
            "The supporting 80% fortify survival too. Cover the core first, then the rest, and keep counting days for both.",
        ],
        "after" => &[
            "The latest emergency, from its declaration to its end (or today, if it is still under way).",
            "The day-by-day table comes from the figures taken each day the app was opened during it: the drop shows how fast supplies were used.",
            "Each line of \"what changes\" in the review becomes a recommendation with Create Goal, so the lessons are acted on.",
        ],
        "principles" | "p_systems" | "p_resilience" | "p_antifragility" | "p_community" | "p_ecology" | "p_network" | "p_complexity" | "p_gametheory" => &[
            "Each principle has a score from 0 to 100, the average of its parts, and the same in words: what it means, the strongest parts and the weakest.",
            "Every part comes from figures the app already keeps; the From column says which. A part with nothing entered shows a dash and is not counted.",
            "A score is a mirror, not a grade: grow the weakest part first, one at a time, without letting the others slip. The principles in full are in About › Principles.",
        ],
        "reciprocity" => &[
            "Each tie's help, given and received, from the help log on Network.",
            "\"Both ways\" is a living tie. When they carry more, gratitude returns the kindness; when we carry more, charity gives freely and also lets them give.",
            "Untested ties are hopes, not help: test a few in small ways before a crisis.",
        ],
        "assurance" => &[
            "Everyone outside the household that a plan relies on: plan duties, the out-of-town contact, who may pick up a child.",
            "Confirmed means their trust is yes or likely and was confirmed or tested in the last year. Unsure means it has not been.",
            "A shared effort is only as sure as its least certain member: confirm each one aloud, or name someone who is.",
        ],
        "risk" => &[
            "Every Hunker-Down scenario, scored likelihood × severity and ranked, biggest first. Likelihood is the household's rating, in FEMA's words; severity is worked out from a run today.",
            "Above the line the household's tolerance draws, a risk needs a response: avoid, mitigate, share or transfer. Accepting one above the line is flagged.",
            "Each adult's risk-aversion check shows where members differ: settle the tolerance together.",
        ],
        "bugout_runs" => &[
            "Every run of the Bug-Out Test is kept, newest first, with two answers: leaving right now takes only the kits; with time to get ready, the places ticked for bugging out on Locations go too.",
            "Days are the first thing to run out. Under 3 days leaving right now is flagged: 72 hours is the floor.",
            "Run the test again after packing or moving stock, and compare runs of the same kind (on foot with on foot) to see leaving get safer.",
        ],
        "meals" => &[
            "Each cell is the share of that person's daily calorie need eaten that day, from the meals logged on Inventory › Meals. A dash means nothing was logged for them that day: unknown, not hungry.",
            "Reduced rations are 2/3 of need (decided). A day under 2/3 is flagged; several in a row mean strength and health are falling away.",
            "The whole emergency covers the latest one declared, from its first day to its end (or today), so it is kept on record. Modify or undo a meal on Meals and this report follows.",
        ],
        "maximin" => &[
            "Each scenario's latest Hunker-Down run, with the earliest day something fails in its worst case.",
            "The weakest worst case is the household's floor: raising it protects against the outcome it can least afford.",
            "Run the scenarios again after fixing what fails, to see the floor move.",
        ],
        "focal" => &[
            "The three meeting points from Emergency Plans, and the defaults (check-in times, channel, out-of-town contact).",
            "A focal point works only if everyone knows it without being told: practice it at least once a year.",
            "Print this page for the binder, so the points are known when phones are down.",
        ],
        "bargaining" => &[
            "The fallback is how long the household holds if no trade is made: the longer it is, the less a hard bargain can press.",
            "What it brings: goods above the floor (never below it) and skills someone can teach.",
            "What it lacks: the lifelines under target, which are what it would seek.",
        ],
        "defense" => &[
            "Eight areas, each with the skills that count toward it. Proficient means level Proficient or Can teach; Practiced only means someone has begun.",
            "Covered means two people, so the household keeps the ability if one is away or hurt; One person is a single point of failure.",
            "Outside the household lists only people you trust (yes or likely) who are proficient: help to call on, not to count on.",
            "Means on hand lists security supplies; anything not secured where children live is flagged first.",
        ],
        "barter" => &[
            "What to offer comes only from goods above the floor; the reference value is the last price paid, a starting point for a fair exchange.",
            "What to seek is what runs under target. Deal by the just price: what a thing is worth, not what another's need will pay.",
            "Settling a quarrel follows the Gospel's order (alone, then with witnesses, then the community) and looks for an answer that meets both sides' real interests.",
        ],
        "village_coverage" => &[
            "Principle: Systems Thinking (Prudence). One picture of every lifeline across the households you are paired with.",
            "Each column is a household, as it last shared (never items or places). \"Low\" is under its target; \"under 72 hours\" is the red line.",
            "Households sound counts those at or above target. Two or more on a lifeline means no single point of failure in the village.",
        ],
        "village_gaps" => &[
            "Principle: Resilience (Fortitude). What the whole village lacks, which no neighbor can lend.",
            "A lifeline is a gap when every household sharing it is low or out; vital roles are those every household needs someone to hold.",
            "Close a gap together: one household builds a surplus, or someone takes up the role and trains for it.",
        ],
        "village_fill" => &[
            "Principle: Network Science (Affability). The ties that close each gap.",
            "For each household's shortfall: households with a surplus in it first, then those whose coverage is sound and might spare some.",
            "Open requests show who answered. A surplus is never below a household's own floor.",
        ],
        "village_solidarity" => &[
            "Principle: Communitarianism (Charity and Justice), read through Catholic Social Teaching.",
            "Subsidiarity: each household meets its own needs first, at least 72 hours on every lifeline. Solidarity: the village helps where one cannot, nearest first.",
            "Help both ways is counted from the aid ledger over a year, with no balances: help is not a debt.",
        ],
        "village_swot" => &[
            "Principle: Complexity Science (Humility). Each scenario at its likely length, measured against what each household shares.",
            "Strength: two or more households outlast it. Weakness: none, or only one, does. Opportunity: surplus, open offers and skills to teach. Threat: what the scenario takes away, and ties that count as unsure.",
            "Shared days come from normal readiness, not from a Hunker-Down Test of each scenario: treat them as a first look.",
        ],
        "village_sim" => &[
            "Principle: Complexity Science (Humility): no one knows how long it will last or how fast supplies will go, so the village is run through each emergency 2,000 times.",
            "It needs no more than households already share: days per lifeline and how many people. Lasts alone and Lasts together are the share of runs in which the household gets through the whole emergency.",
            "Together means each keeps its own need first, then leftovers are shared in proportion to need. A big gap between alone and together shows where neighbors carry each other.",
        ],
        "village_principles" => &[
            "The eight principles at village scale, each from what households share, the aid ledger, requests and the simulation.",
            "Scores run 0 to 100; a part below 34 is listed under Needs action. The household's own scores are in The Eight Principles.",
        ],
        // Stewardship (author, 2026-11-30).
        "s_position" => &[
            "Each account now, beside the figures fixed at the last close, with the change. The first close sets the figures to compare with.",
            "Replacement value is each item on hand times the last cost recorded for it: what an insurer would ask for. Items with no cost recorded are counted apart, not guessed.",
            "Skills and ties are counted in their own units: skill points (Novice 1 to Can teach 4, summed), vital skills held by two or more people, steps reached on the role ladders, and households paired and trusted.",
        ],
        "s_flows" => &[
            "For the period being kept (monthly or quarterly), everything that came in by where it came from, and everything that went out by why.",
            "Item by item, opening + in − out must equal closing. A number under Unexplained means the item was changed outside the flows: count its place to settle it.",
            "Money counts only costs that were recorded: stock when it was added, tasks when they were done, and goals' planned money times their progress (an estimate).",
        ],
        "s_reconcile" => &[
            "Start a count of one place (or the quick check of the vital things in an emergency), enter what is on the shelf, and give each difference a reason. The app suggests the likely ones from the records.",
            "Posting the count (both heads) makes the records match the shelf, with the reason. A difference left open, or moved, changes nothing and stays here until it is settled or found.",
            "Where records and shelves drift shows the places that differ most often: the habits to fix.",
        ],
        "s_report" => &[
            "One page for the binder: the period in brief, waste, giving, money, skills, ties, what is owed and what is still open.",
            "Both heads close the period together, with a few words of their own. The close waits while an emergency is declared.",
        ],
        "s_budget" => &[
            "A budget means every resource, not only money. The budget for hours and money is Goals › Monthly capacity, for each month of this period. \"The goals ask\" is their monthly share; \"Recorded\" is what happened.",
            "Hours come from task runs (where \"Hours it took\" was filled in) and help given. Money is stock bought, task costs and repairs, in this household's currency; other currencies are listed apart.",
            "Stores set each item's expected use (its Planning card) against what was used. More than a quarter over the plan is flagged: change the plan or the habit.",
            "Goodwill counts help given and received, and gifts, to see that it is kept up. It is never a debt between neighbors.",
        ],
        _ => &[],
    };
    lines.iter().map(|s| s.to_string()).collect()
}

// ------------------------------------------------------------ calling lists

/// The calling lists as a report (user request 2026-11-24): the household in order with
/// who each child stays with, then the bridges (calling order, out-of-town contact), then
/// the wider circles, with phones, radios and whether each would show up (stale ties
/// count as unsure), and the radio channels and check-in times.
pub fn calling(conn: &Connection, today: &str) -> Result<Report, InvError> {
    let mut r = base("calling", today, "Whom to call, in what order, on which channel and when, when the family is split up and the phones are jammed.")?;
    let k = emergency::network::calling(conn, today)?;
    let comms = emergency::comms(conn)?;
    let trust = crate::people::trust::states(conn, today)?;
    let order = crate::household::stages::household_order(conn, today)?;
    if order.people.is_empty() {
        r.need("Add the household first: the calling lists start with it.", rec("Add each person who lives here.", "household", None));
    }
    for h in order.people.iter().filter(|h| h.phone.is_none()) {
        r.need(format!("{} has no phone number recorded.", h.name), rec(format!("Add {}'s phone on the Household screen, or note how to reach them.", h.name), "household", None));
    }
    if comms.out_of_town.is_none() {
        r.need("No out-of-town contact is chosen.", rec("Choose an out-of-town contact: someone far enough away to be outside the same disaster.", "plans", Some("Choose an out-of-town contact".into())));
    }
    if comms.calling_order.is_empty() {
        r.need("The calling order outside the household is empty.", rec("Put two or three trusted contacts in the calling order.", "plans", None));
    }
    if comms.plan.radio_channels.as_deref().is_none_or(|s| s.trim().is_empty()) {
        r.need("No radio channels are set, for when the phones are down.", rec("Set the radio channels, in order of use (for example GMRS 20, then FRS 1).", "plans", None));
    }
    for c in comms.calling_order.iter().chain(comms.out_of_town.iter()) {
        if let Some(t) = trust.get(&c.id).filter(|t| t.stale) {
            r.need(format!("{} is in the calling order but counts as unsure: {}", c.name, t.note.clone().unwrap_or_default()), rec(format!("Talk with {} and reconfirm, or choose someone you have confirmed.", c.name), "relationships", None));
        }
    }

    let mut t = Table::new(&["#", "Name", "Phone", "Stays with"], &[true, false, false, false]);
    for (i, h) in order.people.iter().enumerate() {
        t.row(vec![
            (i + 1).to_string(),
            format!("{}{}", h.name, if h.supreme { " (supreme head)" } else if h.head { " (head)" } else { "" }),
            h.phone.clone().unwrap_or_else(|| "—".into()),
            h.stays_with.as_ref().map(|w| format!("{w} ({})", h.stays_reason.as_deref().unwrap_or(""))).unwrap_or_default(),
        ]);
    }
    r.sections.push(Section { title: "1. The household, in calling order".into(), note: Some("Heads first, then oldest to youngest, unless the household changed it.".into()), table: Some(t), ..Default::default() });
    for tier in k.tiers.iter().filter(|t| t.key != "household") {
        let mut t = Table::new(&["#", "Name", "Tier", "Phone", "Radio", "Would show up"], &[true, false, false, false, false, false]);
        for (i, p) in tier.people.iter().enumerate() {
            let shows = match trust.get(&p.id) {
                Some(s) if s.stale => "Counts as unsure (not reconfirmed)".to_string(),
                _ => crate::people::trust_label(p.trust.as_deref().unwrap_or("")).to_string(),
            };
            t.row(vec![(i + 1).to_string(), p.name.clone(), p.circle.clone(), p.phone.clone().unwrap_or_else(|| "—".into()), p.radio.clone().unwrap_or_else(|| "—".into()), shows]);
        }
        let empty = t.rows.is_empty();
        r.sections.push(Section { title: tier.title.clone(), note: empty.then(|| "No one yet.".to_string()), table: (!empty).then_some(t), ..Default::default() });
    }
    let mut lines = vec![];
    if let Some(o) = &comms.out_of_town {
        lines.push(format!("Out-of-town contact: {}{}", o.name, comms.plan.out_of_town_note.as_deref().map(|n| format!(" ({n})")).unwrap_or_default()));
    }
    lines.push(format!("Radio channels: {}", comms.plan.radio_channels.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("not set")));
    lines.push(format!("Check-in times: {}", comms.plan.checkin_times.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("not set")));
    if let Some(n) = comms.plan.notes.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Notes: {n}"));
    }
    lines.push(if k.on { "Tiered calling is on: in an emergency the app warns until someone outside the household is reached.".into() } else { "Tiered calling is off.".into() });
    r.sections.push(Section { title: "Channels and times".into(), lines, ..Default::default() });
    Ok(r)
}
