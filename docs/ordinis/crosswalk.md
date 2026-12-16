# Ordinis crosswalk: Adjuvandum ⇄ Doce Me

**Version 1 · 2026-12-07 · kept in Adjuvandum's repository (provisional until the Ordinis project exists)**

The author asked for "a Crosswalk between the two apps, and then let the knowledge base be built accordingly for each respective app." This page maps each thing Doce Me's spec (§3.1 and the sections it refers to) expects from Adjuvandum onto what Adjuvandum actually has: the table, column, file or value. Doce Me's spec says to "build the integration against what exists, not against this table's wording" (§3.1); this is that page.

Sources of truth that keep this page honest:

| File | What it is | Kept current by |
|---|---|---|
| `docs/ordinis/adjuvandum-schema.sql` | The exact CREATE statements of every table below, from a fully migrated database | `src-tauri/src/ordinis.rs`: a test fails when a migration changes one of them |
| `data/manuals/library-index.json` | The library by Maslow level and trade | `scripts/library-index.mjs`; a test fails if it no longer matches the manifest |
| `src-tauri/src/ordinis.rs` | The list of shared tables and bundled reference files | its tests |

Doce Me reads; it never writes to Adjuvandum's database or folders. The only way back is the skill-proposal inbox (§9 below), which Adjuvandum does not have yet.

---

## 1. Where things are on disk

| Thing | Path (installed) | Notes |
|---|---|---|
| Data folder | `%LOCALAPPDATA%\Adjuvandum\` | `ADJUVANDUM_DATA_DIR` overrides it (testing only) |
| Database | `adjuvandum.db` in the data folder | SQLCipher, whole file encrypted |
| Database key | `keys.json` in the data folder | The 32-byte database key, sealed twice with XChaCha20-Poly1305: under an Argon2id key from the PIN (AAD `adjuvandum/v1/pin`) and under one from the recovery key. See `src-tauri/src/crypto/mod.rs`. Doce Me needs the same unwrap to open the database (§10, gap 1). |
| Library books | `manuals\` in the install folder (Tauri resource folder), else `manuals\` in the data folder | Plus `manifest.json`; each book's file name is `guide.resource_path` |
| Library index (Maslow level and trade) | `manuals\library-index.json` | New, this crosswalk |
| Scenario Library | `reference\scenarios.json` in the install folder | Bundled as a file from this version on (the app itself compiles it in) |
| Seasonal triggers | `reference\seasonal.json` | Same |
| Skills library (trades, skills, Maslow tiers) | `reference\skills.json` | Same |
| Emergency plan templates | `reference\plans.json` | Same |
| Lifelines | `reference\lifelines.json` | Same |
| Backups | `backups\` in the data folder | Encrypted with the same key; not for companions |

Ids are stable UUIDs. A bundled guide's id is UUID v5 of its key in the namespace in `src-tauri/src/knowledge/mod.rs` (`seed_id`), so the same book has the same id in every household.

---

## 2. The knowledge base: two orders of one library

Adjuvandum shelves every book **once**, in the order of knowledge: branch › subject › section (Sacred Theology, The Arts of Learning, Theoretical, Practical and Productive Knowledge; `data/manuals/manifest.json`, `guide.topic`). Doce Me's library goes **Maslow level › trade or topic › book** (§6.1). Both orders now exist over the same books:

| Doce Me (§6.1) | Adjuvandum |
|---|---|
| Library | The Library's Manuals (412 public-domain books) plus the household's own documents (`guide.kind = 'document'`, not indexed by level) |
| Maslow level | `library-index.json` › `books[].level`, 1–5: Physiological, Safety, Belonging, Esteem, Self-actualization (Adjuvandum's names, `TIER_NAMES`) |
| Trade or topic | `books[].trades`: Adjuvandum's 48 skill families ("trades"), from `guide.families` |
| Book | `books[].key` (id = `seed_id(key)`), `title`, `file`, and `shelf` (its place in the order of knowledge) |

**The rule** (written in the index): a trade's level is the level most of its skills serve in `skills.json` (a tie goes to the more basic level); a book is listed under every trade it serves; its own level is the most basic of them. Nothing is guessed: every value comes from the two files the app already has. In Adjuvandum, Library › Manuals › **By need (Maslow level and trade)** shows this order; By branch of knowledge stays the default.

Home levels at version 1: Physiological 110, Safety 86, Belonging 43, Esteem 82, Self-actualization 91.

**Doce Me's waves (§6.3) against the index:** wave = the book's level, except that any lesson flagged safety-critical goes in wave 1. Doce Me's wave 4 calls the trades "Esteem"; in Adjuvandum a trade sits where its skills serve, so Water, Plumbing or Food Preservation are Physiological and Metalworking or Pottery are Esteem. Doce Me should follow the index, not the wave table's examples (spec §3.1: build against what exists).

---

## 3. People (learner profiles, §4.1)

| Doce Me | Adjuvandum |
|---|---|
| Household member | `person` with `circle_id = 'c0000000-0000-4000-8000-000000000001'` (the Household circle) and `deleted = 0`. Other circles are outside contacts, not learners. |
| Name | `person.name` |
| Age | from `person.birth_date` (YYYY-MM-DD) and today |
| Parent / head of household (approval rights) | `person.head_of_household = 1`; adults are 18 and over by birth date |
| Needs care | `person.needs_care` (a learner who may need help with practice) |
| Trivium stage, reading level, modes | Not in Adjuvandum: Doce Me's own data |

---

## 4. Goals, skills and levels (§3.1, §8.3, §11)

| Doce Me | Adjuvandum |
|---|---|
| Goals | `goal` where `deleted = 0`. `kind` is one of stock, skill, pathway, dependency, learning, certification, other; `maslow_tier` 1–5; `status` active, done or dropped; `person_ids` (JSON array; empty = whole household); `families` (JSON array of trades); `target_date`, `progress_pct`, `why`. |
| Tier 1 goals (Doce Me's term) | Adjuvandum goals with `kind` in ('skill', 'learning', 'certification'), or with `families` naming a trade, are the ones lessons can serve. Other goals are context, not quests. |
| Skills | `skill` (`name`, `maslow_tier`, `need`); the skills library behind it is `reference\skills.json` (48 trades, each entry `[name, kind, thinking, capacities, serves, Maslow tier]`). |
| Each person's skill rating | `person_skill.level`, per person and skill |
| The four skill levels | **1 Novice, 2 Practiced, 3 Proficient, 4 Can teach**; 0 = level not set yet. (`planning::LEVELS`; the comment in migration 0005 still says "Aware" for 1: the app says Novice.) |
| "Can teach" members (sign-off, §7) | `person_skill.level = 4` for that skill |
| Certifications | `certification` (`kind`: first_aid, cpr, stop_the_bleed, ham, gmrs, firearm_safety, hunter_education, concealed_carry, trade, other; `expires_on`) |

---

## 5. Practice (§7)

| Doce Me | Adjuvandum |
|---|---|
| Practice checklists | `guide.practice_checklist` (JSON array of steps) on the guide that teaches the skill (`guide.skill_name`) |
| Practice records and sign-off | `practice_log`: `person_id`, `skill_id`, `guide_id`, `practiced_on`, `steps_done`, `signed_off_by` (never the same person), `level_before`, `level_after` |
| Scenario drills | `reference\scenarios.json` (each scenario's `id`, `name`, lengths and what it stresses) and `test_run` (`scenario`, `duration_days`, `first_failure`, `result` JSON) |
| Household drills | `drill` (`kind` drill or practice, `every_days`, `next_due`) and `drill_log` (`went_wrong`, `why`, `what_changes`, `cynefin`) |
| Materials check | `product` (`name`, `category_id`, `subcategory_id`, `attributes` JSON, `active`, `deleted`) with `lot.quantity` summed per product for what is on hand; `category` and `subcategory` name them. A lesson's materials list should name catalog items or category › subcategory, not free text. |
| After-action reviews (Kolb reflection) | `after_action` (`kind`: test_run, drill, real_event; `what_happened`, `why`, `what_changes`, `cynefin`) and `drill_log` |

---

## 6. Rhythm and modes (§10, §11, §12)

| Doce Me | Adjuvandum |
|---|---|
| Seasonal focus | `reference\seasonal.json` |
| Emergency mode (pause streaks, open low-power text mode) | `household_setting` key `emergency_mode` = `on` / `off`; a declared emergency is the JSON in key `emergency` (`active`, `scenario`, `stage`, `rations`) |
| Reminders | Adjuvandum shows reminders only when it is open; it has no shared reminder table for companions |

---

## 7. Safety-gated skills (§9)

Doce Me's gated list maps onto Adjuvandum's trades and existing gates:

| Doce Me gate | Adjuvandum trade(s) | Adjuvandum's own gate, to carry forward unchanged |
|---|---|---|
| Firearms | Security and Protection; Hunting, Trapping and Fishing | Child-safety links for weapons |
| Electrical work | Electrical; Power and Energy | |
| Herbal remedies | Herbal Apothecary; First Aid and Medicine | Herbs are never substitutes for prescriptions |
| Plant identification and look-alikes | Foraging and Wild Food | Look-alike warnings; the mushroom identification checklist; no foraging of carrot-family plants; "Photos are never proof of identity" |
| Butchery | Butchery | |
| Chainsaws and power tools | Fire, Heat and Light (chainsaw use); General Workshop; Carpentry | |
| Chemicals | (any) | Child-safety links for chemicals |

A trade on this list does not make every book in it gated: the lesson pack flags the lesson.

---

## 8. Principles

Adjuvandum's eight principles are on its About › Principles and in the Library under Practical Knowledge › The eight principles. Doce Me tags lessons with them (§6.2); use their names as written there.

---

## 9. Proposals back to Adjuvandum (§3.3): not built

Doce Me's accepted skill proposals reach Adjuvandum through an encrypted inbox read on open. Adjuvandum has no inbox reader yet; per the Ordinis note it is built only when a Doce Me change request asks for it. What it will touch is already clear: `person_skill.level` (with the change logged and its evidence in `practice_log`), and possibly `goal.progress_pct`.

---

## 10. Gaps and decisions

1. **Opening the database.** Doce Me's spec says it opens the database "unlocked with the Adjuvandum PIN". The PIN does not key the database directly: it unwraps the database key in `keys.json` (§1). Doce Me must copy that unwrap exactly (Argon2id parameters and the AAD in `crypto/mod.rs`), or a later change request can ask Adjuvandum for another arrangement. To decide in the Doce Me session.
2. **The PIN is the household's.** Five wrong PINs lock Adjuvandum for five minutes (`lockout.json`). Doce Me should not keep its own count that can lock the household out of Adjuvandum; it should only read.
3. **Doce Me's folder.** The Ordinis note names `Doce Me - Learning`; the folder on this computer is `Doce Me - Adjuvandum Companion`.
4. **Reading a live database.** Adjuvandum may be writing while Doce Me reads. Open read-only and keep reads short; SQLite's locking makes this safe.
5. **Household documents** (`guide.kind = 'document'`) have no trades and no level, so they are not in the index. Doce Me's self-study tools (§6.4) can still use them.
