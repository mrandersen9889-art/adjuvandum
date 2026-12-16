//! The skills and hobbies library and profile tags.
//!
//! ```text
//! data/reference/skills.json ──► library(): 48 families, each entry with
//!                                 kind (skill, hobby, both), ways of thinking,
//!                                 capacities, what it serves, Maslow tier
//! data/reference/skill-notes.json ► each skill's one line, a first step, and where to read
//! data/reference/tags.json ────► starting tags for allergies, diet, medical
//! person columns (comma tags) ─► tags already in use, suggested first
//! person_skill + hobby tags ───► strengths(): who brings which capacity,
//!                                 ways of thinking, and needs nobody covers
//! ```
//!
//! Profile tags are stored as a comma-separated list in the person's
//! existing columns (allergies, diet_restrictions, medical_history,
//! skills_hobbies, which now holds hobbies), so the allergy matching in
//! readiness keeps working unchanged.

use crate::inventory::InvError;
use crate::planning;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct File {
    status: String,
    thinking: BTreeMap<String, String>,
    capacities: BTreeMap<String, String>,
    serves: BTreeMap<String, String>,
    families: Vec<Family>,
}

#[derive(Deserialize)]
struct Family {
    name: String,
    source: String,
    entries: Vec<(String, String, String, String, String, i64)>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    /// "skill", "hobby" or "both".
    pub kind: String,
    pub family: String,
    pub source: String,
    /// Letters: W, L, S, B, M, P, I, N.
    pub thinking: Vec<String>,
    pub capacities: Vec<String>,
    pub serves: Vec<String>,
    pub maslow_tier: i64,
    /// The pathway need it can count toward (water, heat, light, food, medicine, communication).
    pub need: Option<String>,
    /// What it is, in one line (data/reference/skill-notes.json, author 2026-12-01).
    pub about: Option<String>,
    /// A first step.
    pub start: Option<String>,
    /// Where to read: a Library guide or manual.
    pub read: Option<ReadRef>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReadRef {
    /// The Library item's id (opens it), and its title.
    pub id: String,
    pub title: String,
}

#[derive(Deserialize)]
struct NotesFile {
    notes: BTreeMap<String, Note>,
}

#[derive(Deserialize, Clone)]
struct Note {
    about: String,
    start: String,
    read: Option<String>,
}

fn notes() -> BTreeMap<String, Note> {
    static JSON: &str = include_str!("../../../data/reference/skill-notes.json");
    serde_json::from_str::<NotesFile>(JSON).expect("data/reference/skill-notes.json").notes
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub status: String,
    pub thinking: BTreeMap<String, String>,
    pub capacities: BTreeMap<String, String>,
    pub serves: BTreeMap<String, String>,
    pub entries: Vec<Entry>,
}

const NEEDS: &[&str] = &["water", "heat", "light", "food", "medicine", "communication"];

/// Built once (it reads the skills, their notes and the Library's titles), then shared.
pub fn library() -> Library {
    static LIB: std::sync::OnceLock<Library> = std::sync::OnceLock::new();
    LIB.get_or_init(build).clone()
}

fn build() -> Library {
    static JSON: &str = include_str!("../../../data/reference/skills.json");
    let f: File = serde_json::from_str(JSON).expect("data/reference/skills.json");
    let notes = notes();
    let refs = crate::knowledge::seed_refs();
    let mut entries = vec![];
    for fam in f.families {
        for (name, kind, thinking, caps, serves, tier) in fam.entries {
            let serves: Vec<String> = serves.split(',').map(|s| s.trim().to_string()).collect();
            let note = notes.get(&name).cloned();
            entries.push(Entry {
                kind: match kind.as_str() {
                    "s" => "skill",
                    "h" => "hobby",
                    _ => "both",
                }
                .into(),
                family: fam.name.clone(),
                source: fam.source.clone(),
                thinking: thinking.chars().map(|c| c.to_string()).collect(),
                capacities: caps.split(',').map(|s| s.trim().to_string()).collect(),
                need: serves.iter().find(|s| NEEDS.contains(&s.as_str())).cloned(),
                serves,
                maslow_tier: tier,
                about: note.as_ref().map(|n| n.about.clone()),
                start: note.as_ref().map(|n| n.start.clone()),
                read: note.and_then(|n| n.read).and_then(|k| refs.get(&k).cloned()).map(|(id, title)| ReadRef { id, title }),
                name,
            });
        }
    }
    Library { status: f.status, thinking: f.thinking, capacities: f.capacities, serves: f.serves, entries }
}

/// A library entry by name, ignoring case.
pub fn find(name: &str) -> Option<Entry> {
    let n = name.trim();
    library().entries.into_iter().find(|e| e.name.eq_ignore_ascii_case(n))
}

// ------------------------------------------------ families for reading

/// The skill families, in the library's order. Goals, tasks, guides and
/// manuals are all tagged with these names, which is how a goal or task
/// finds what to read.
pub fn family_names() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in library().entries {
        if !out.contains(&e.family) {
            out.push(e.family);
        }
    }
    out
}

/// Check and tidy a list of family names: the library's spelling, no repeats.
pub fn clean_families(names: &[String]) -> Result<Vec<String>, InvError> {
    let all = family_names();
    let mut out: Vec<String> = vec![];
    for n in names {
        let f = all
            .iter()
            .find(|f| f.eq_ignore_ascii_case(n.trim()))
            .ok_or_else(|| InvError::Invalid(format!("Unknown skill family \"{}\".", n.trim())))?;
        if !out.contains(f) {
            out.push(f.clone());
        }
    }
    Ok(out)
}

/// Words that say nothing about the subject of a goal or task.
const STOP: &[&str] = &[
    "a", "an", "and", "the", "for", "with", "from", "into", "onto", "our", "your", "their", "his", "her", "its", "of", "to", "in", "on", "at", "by",
    "or", "can", "how", "what", "all", "every", "each", "one", "two", "three", "four", "five", "six", "week", "weeks", "weekly", "month", "months",
    "monthly", "day", "days", "daily", "year", "years", "yearly", "everyone", "household", "get", "set", "up", "out", "off", "new", "more", "less",
    "learn", "practice", "read", "study", "renew", "earn", "start", "basic", "basics", "good", "better", "test", "check", "about", "least", "per",
    "use", "using", "used", "make", "making", "made", "care", "home", "family", "without", "other", "some", "small", "large", "big", "first",
    "second", "keep", "keeping", "do", "doing", "have", "need", "needs", "this", "that", "these", "those", "who", "when", "where", "us", "we", "my", "raised",
];

/// Lower-case word stems: "Canning" and "canned" both give "can"; stop words are dropped.
pub fn stems(text: &str) -> Vec<String> {
    let mut out = vec![];
    for w in text.split(|c: char| !c.is_alphanumeric()).map(|w| w.to_lowercase()) {
        if w.len() < 3 || STOP.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let s = stem(&w);
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

fn stem(w: &str) -> String {
    let mut s = w.to_string();
    for suf in ["ing", "ers", "er", "ed", "es", "s"] {
        if s.len() >= suf.len() + 3 && s.ends_with(suf) && !(suf == "s" && s.ends_with("ss")) {
            s.truncate(s.len() - suf.len());
            break;
        }
    }
    // A doubled final consonant left by the suffix: "cann" → "can", "chopp" → "chop".
    let b = s.as_bytes();
    if b.len() >= 4 && b[b.len() - 1] == b[b.len() - 2] && !b"aeiouls".contains(&b[b.len() - 1]) {
        s.pop();
    }
    s
}

/// Skill families a goal or task most likely draws on, from its name and
/// notes, best first (at most 3). Each word counts for less the more
/// families share it, so "water" alone leans to Water, not Plumbing; a word
/// from the family's own name counts double; a skill named in full counts most.
pub fn suggest_families(text: &str) -> Vec<String> {
    let words = stems(text);
    if words.is_empty() {
        return vec![];
    }
    let lower = text.to_lowercase();
    let lib = library();
    // Family → its vocabulary (stems of its name and of every entry's name).
    let mut vocab: Vec<(String, Vec<String>)> = vec![];
    for e in &lib.entries {
        let name = e.name.split('(').next().unwrap_or(&e.name);
        let i = match vocab.iter().position(|(f, _)| *f == e.family) {
            Some(i) => i,
            None => {
                vocab.push((e.family.clone(), stems(&e.family)));
                vocab.len() - 1
            }
        };
        for s in stems(name) {
            if !vocab[i].1.contains(&s) {
                vocab[i].1.push(s);
            }
        }
    }
    let spread = |w: &String| vocab.iter().filter(|(_, v)| v.contains(w)).count().max(1) as f64;
    let mut scored: Vec<(f64, usize, String)> = vec![];
    for (order, (fam, v)) in vocab.iter().enumerate() {
        let own = stems(fam);
        let mut score: f64 = words.iter().filter(|w| v.contains(w)).map(|w| 1.0 / spread(w)).sum();
        score += words.iter().filter(|w| own.contains(w)).map(|w| 1.0 / spread(w)).sum::<f64>();
        for e in lib.entries.iter().filter(|e| &e.family == fam) {
            let name = e.name.split('(').next().unwrap_or(&e.name).trim().to_lowercase();
            if name.len() >= 4 && lower.contains(&name) {
                score += 2.0;
            }
        }
        if score >= 0.5 {
            scored.push((score, order, fam.clone()));
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(a.1.cmp(&b.1)));
    scored.into_iter().take(3).map(|(_, _, f)| f).collect()
}

// ------------------------------------------------------------------- tags

/// Profile tag fields and the person column each is kept in.
pub const TAG_FIELDS: &[(&str, &str)] =
    &[("allergies", "allergies"), ("diet", "diet_restrictions"), ("medical", "medical_history"), ("hobbies", "skills_hobbies")];

#[derive(Deserialize)]
struct TagFile {
    allergies: Vec<String>,
    diet: Vec<String>,
    medical: Vec<String>,
}

fn starter(field: &str) -> Vec<String> {
    static JSON: &str = include_str!("../../../data/reference/tags.json");
    let f: TagFile = serde_json::from_str(JSON).expect("data/reference/tags.json");
    match field {
        "allergies" => f.allergies,
        "diet" => f.diet,
        "medical" => f.medical,
        // "Skills and hobbies" on the profile: the whole library.
        "hobbies" => library().entries.into_iter().map(|e| e.name).collect(),
        _ => vec![],
    }
}

/// Split a stored tag list: commas or semicolons, trimmed, blanks dropped.
pub fn split_tags(s: &str) -> Vec<String> {
    s.split([',', ';', '\n']).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagSuggestions {
    /// Tags the household already uses, most used first, with how many people have each.
    pub used: Vec<(String, i64)>,
    /// Starting suggestions not yet used.
    pub starter: Vec<String>,
}

pub fn tag_suggestions(conn: &Connection, field: &str) -> Result<TagSuggestions, InvError> {
    let col = TAG_FIELDS.iter().find(|(f, _)| *f == field).map(|(_, c)| *c).ok_or_else(|| InvError::Invalid("Unknown tag field.".into()))?;
    let mut counts: Vec<(String, i64)> = vec![];
    let mut stmt = conn.prepare(&format!("SELECT {col} FROM person WHERE deleted = 0 AND circle_id = 'c0000000-0000-4000-8000-000000000001' AND {col} IS NOT NULL"))?;
    for v in stmt.query_map([], |r| r.get::<_, String>(0))? {
        for t in split_tags(&v?) {
            match counts.iter_mut().find(|(x, _)| x.eq_ignore_ascii_case(&t)) {
                Some(c) => c.1 += 1,
                None => counts.push((t, 1)),
            }
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    let starter = starter(field).into_iter().filter(|s| !counts.iter().any(|(u, _)| u.eq_ignore_ascii_case(s))).collect();
    Ok(TagSuggestions { used: counts, starter })
}

// -------------------------------------------------------------- strengths

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonStrengths {
    pub person: String,
    /// Way of thinking (letter) → how many of their skills and hobbies draw on it.
    pub thinking: BTreeMap<String, i64>,
    pub capacities: Vec<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Strengths {
    pub people: Vec<PersonStrengths>,
    /// Capacity id → the people who bring it (skills at Practiced or better, and hobbies).
    pub capacities: BTreeMap<String, Vec<String>>,
    /// Capacities nobody in the household brings yet.
    pub missing: Vec<String>,
    /// Field → tag → people, for allergies, diet and medical tags.
    pub tags: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Skills and hobbies not in the library: they count, but can't be mapped.
    pub unmapped: Vec<String>,
}

/// What the household brings: capacities, ways of thinking, and gaps.
pub fn strengths(conn: &Connection) -> Result<Strengths, InvError> {
    let lib = library();
    let mut people: BTreeMap<String, PersonStrengths> = BTreeMap::new();
    let mut capacities: BTreeMap<String, Vec<String>> = lib.capacities.keys().map(|k| (k.clone(), vec![])).collect();
    let mut unmapped = vec![];
    let mut add = |person: &str, name: &str, people: &mut BTreeMap<String, PersonStrengths>| {
        let p = people.entry(person.to_string()).or_insert_with(|| PersonStrengths { person: person.into(), thinking: BTreeMap::new(), capacities: vec![] });
        match lib.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name.trim())) {
            Some(e) => {
                for t in &e.thinking {
                    *p.thinking.entry(t.clone()).or_default() += 1;
                }
                for c in &e.capacities {
                    if !p.capacities.contains(c) {
                        p.capacities.push(c.clone());
                    }
                    let who = capacities.entry(c.clone()).or_default();
                    if !who.iter().any(|w| w == person) {
                        who.push(person.to_string());
                    }
                }
            }
            None => {
                if !unmapped.iter().any(|u: &String| u.eq_ignore_ascii_case(name)) {
                    unmapped.push(name.trim().to_string());
                }
            }
        }
    };
    for s in planning::person_skills(conn)?.into_iter().filter(|s| s.level >= 2) {
        add(&s.person, &s.skill, &mut people);
    }
    let rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>)> = conn
        .prepare(
            "SELECT name, skills_hobbies, allergies, diet_restrictions, medical_history FROM person
             WHERE deleted = 0 AND circle_id = 'c0000000-0000-4000-8000-000000000001' ORDER BY name",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut tags: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for (name, hobbies, allergies, diet, medical) in rows {
        for h in split_tags(hobbies.as_deref().unwrap_or("")) {
            add(&name, &h, &mut people);
        }
        for (field, v) in [("allergies", allergies), ("diet", diet), ("medical", medical)] {
            for t in split_tags(v.as_deref().unwrap_or("")) {
                let m = tags.entry(field.into()).or_default();
                let key = m.keys().find(|k| k.eq_ignore_ascii_case(&t)).cloned().unwrap_or(t);
                m.entry(key).or_default().push(name.clone());
            }
        }
    }
    let missing = capacities.iter().filter(|(_, who)| who.is_empty()).map(|(k, _)| k.clone()).collect();
    capacities.retain(|_, who| !who.is_empty());
    Ok(Strengths { people: people.into_values().collect(), capacities, missing, tags, unmapped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};

    /// Skill descriptions (author, 2026-12-01): every skill has one line and a first step, every
    /// "where to read" names a real Library item, and the notes name no skill that is not in the library.
    #[test]
    fn every_skill_has_a_line_a_first_step_and_a_real_place_to_read() {
        let lib = library();
        assert_eq!(lib.entries.len(), 405);
        for e in &lib.entries {
            assert!(e.about.as_deref().is_some_and(|a| a.len() > 10 && a.ends_with('.')), "{}: about", e.name);
            assert!(e.start.as_deref().is_some_and(|a| a.len() > 10 && a.ends_with('.')), "{}: start", e.name);
        }
        let n = notes();
        let names: Vec<&str> = lib.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(n.keys().all(|k| names.contains(&k.as_str())), "a note for a skill that is not in skills.json");
        let refs = crate::knowledge::seed_refs();
        for (k, v) in &n {
            if let Some(r) = &v.read {
                assert!(refs.contains_key(r), "{k}: {r} is not in the Library");
            }
        }
        let wp = lib.entries.iter().find(|e| e.name == "Water purification").unwrap();
        assert_eq!(wp.read.as_ref().map(|r| r.id.clone()), Some(crate::knowledge::seed_id("water-boil-bleach-card")));
        // Most skills point somewhere to read.
        assert!(lib.entries.iter().filter(|e| e.read.is_some()).count() > 330);
        // The safety rules hold in the first steps too.
        let fg = lib.entries.iter().find(|e| e.name == "Foraging (with expert identification)").unwrap();
        assert!(fg.start.as_deref().unwrap().contains("never eat a carrot-family plant"));
    }

    #[test]
    fn families_are_suggested_from_a_goal_or_task_name() {
        let s = |t: &str| suggest_families(t);
        for (title, fam) in [
            ("Practice canning tomatoes", "Food Preservation"),
            ("Build a raised garden bed", "Gardening and Seed"),
            ("Two weeks of water for everyone", "Water"),
            ("Renew CPR and first aid", "First Aid and Medicine"),
            ("Monthly generator test", "Power and Energy"),
            ("Get a ham radio license", "Radio and Communications Technology"),
            ("Build a chicken coop", "Farming and Animal Care"),
            ("Sharpen the chainsaw and split firewood", "Fire, Heat and Light"),
        ] {
            assert_eq!(s(title).first().map(String::as_str), Some(fam), "{title}: {:?}", s(title));
        }
        assert!(s("Meet the three nearest neighbors").len() <= 3);
        assert!(s("the and of").is_empty());
        assert_eq!(clean_families(&["water".into(), "Water".into()]).unwrap(), ["Water"]);
        assert!(clean_families(&["Juggling".into()]).is_err());
        assert_eq!(family_names().len(), 48);
    }

    #[test]
    fn the_library_loads_and_maps_needs() {
        let lib = library();
        assert!(lib.entries.len() > 300);
        let fishing = find("fishing").unwrap();
        assert_eq!((fishing.kind.as_str(), fishing.need.as_deref()), ("hobby", Some("food")));
        assert_eq!(find("Knitting").unwrap().thinking, ["B", "S"]);
        // Every entry's codes are defined.
        for e in &lib.entries {
            assert!(e.thinking.iter().all(|t| lib.thinking.contains_key(t)), "{}", e.name);
            assert!(e.capacities.iter().all(|c| lib.capacities.contains_key(c)), "{}", e.name);
            assert!(e.serves.iter().all(|s| lib.serves.contains_key(s)), "{}", e.name);
        }
    }

    #[test]
    fn tags_suggest_what_is_used_first_and_strengths_follow_skills_and_hobbies() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        let p = |name: &str, all: &str, hob: &str| {
            household::save(&c, None, &PersonInput { name: name.into(), allergies: Some(all.into()), skills_hobbies: Some(hob.into()), ..Default::default() }, "2026-11-18")
                .unwrap()
        };
        let jacob = p("Jacob", "Peanuts, Penicillin", "Fishing, Woodturning");
        p("Kaia", "peanuts", "Knitting, Tatting");
        let s = tag_suggestions(&c, "allergies").unwrap();
        assert_eq!(s.used[0], ("Peanuts".to_string(), 2), "case-insensitive, most used first");
        assert!(!s.starter.iter().any(|x| x == "Peanuts"), "a used tag isn't offered twice");
        assert!(s.starter.iter().any(|x| x == "Sesame"));
        assert!(tag_suggestions(&c, "hobbies").unwrap().starter.iter().any(|x| x == "Beekeeping"));

        planning::save_person_skill(&c, &planning::PersonSkillInput { person_id: jacob, skill: "First aid".into(), level: 3, ..Default::default() }).unwrap();
        let st = strengths(&c).unwrap();
        assert!(st.capacities["care"].contains(&"Jacob".to_string()));
        assert!(st.capacities["forage"].contains(&"Jacob".to_string()), "fishing");
        assert!(st.capacities["fine"].contains(&"Kaia".to_string()), "knitting");
        assert_eq!(st.unmapped, ["Tatting"]);
        assert_eq!(st.tags["allergies"]["Peanuts"], ["Jacob", "Kaia"]);
        assert!(st.missing.contains(&"machines".to_string()));
    }

    /// Audit P2 (author, 2026-12-11): the profile keeps hobbies only; skills are entered on the Skills screen.
    #[test]
    fn the_profile_keeps_hobbies_and_leaves_skills_alone() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
        let p = |tags: &str| PersonInput { name: "Jacob".into(), skills_hobbies: Some(tags.into()), ..Default::default() };
        let jacob = household::save(&c, None, &p("first aid, Fishing"), "2026-11-18").unwrap();
        let skills = || planning::person_skills(&c).unwrap().into_iter().map(|s| (s.skill, s.level)).collect::<Vec<_>>();
        assert!(skills().is_empty());
        planning::save_person_skill(&c, &planning::PersonSkillInput { person_id: jacob.clone(), skill: "Carpentry".into(), level: 3, ..Default::default() }).unwrap();
        // The profile shows what was typed, and saving it again never removes a skill.
        assert_eq!(household::list(&c, "2026-11-18").unwrap()[0].skills_hobbies.as_deref(), Some("first aid, Fishing"));
        household::save(&c, Some(&jacob), &p("Fishing"), "2026-11-18").unwrap();
        assert_eq!(skills(), vec![("Carpentry".into(), 3)]);
    }
}
