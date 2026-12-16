# How Adjuvandum is put together

This guide grows with each phase. It explains the structure; `docs/spec.md` explains the product.

## The two halves

```
┌─────────────────────────── one desktop window (Tauri) ───────────────────────────┐
│                                                                                   │
│   INTERFACE  (src/, Svelte + TypeScript)        BACKEND  (src-tauri/, Rust)       │
│   what you see and click                        keys, database, files             │
│                                                                                   │
│   screens ─► stores ─► api/index.ts ══ invoke("unlock", …) ══► commands/mod.rs   │
│                                         (the only doorway)        │               │
│                                                                   ├─► crypto/     │
│                                                                   ├─► vault.rs    │
│                                                                   ├─► db/         │
│                                                                   └─► export/     │
└───────────────────────────────────────────────────────────────────────────────────┘
```

- The **interface** never touches the disk. It asks the backend to do things by calling **commands** by name.
- The **backend** holds the database key in memory and does all reading and writing.
- `src-tauri/capabilities/default.json` is the allow-list of native abilities the interface may use. Today that is its own commands and the Save dialog for exports.
- `src-tauri/tauri.conf.json` sets a **Content Security Policy** that blocks every web request, so the window can't reach the internet even by accident.

## Files on disk

Everything lives in `%LOCALAPPDATA%\Adjuvandum\`, never in the project folder:

| File | What it is | Readable without the PIN? |
| --- | --- | --- |
| `adjuvandum.db` | The SQLCipher database: all household data | No: the whole file is encrypted |
| `keys.json` | Two sealed copies of the database key (PIN, recovery key) | No: it holds sealed keys only |
| `lockout.json` | Wrong-PIN counter and lockout end time | Holds no household data |
| `backups\` | Encrypted copies made each time the app closes (newest 7) | No |

Display preferences (theme, contrast, text size) are not household data. They live in the window's own storage, so they also apply on the Unlock screen.

## Keys

```
 PIN ───── Argon2id ──► PIN key ─────────┐
                                         ├─ each unlocks ─► database key ─► SQLCipher
 Recovery key ── Argon2id ──► rec. key ──┘   (random, never shown)
```

- The database key is made once, at setup. Because it never changes, the PIN can be changed, and a new recovery key printed, without re-encrypting anything.
- Argon2id is deliberately slow (about half a second and 64 MB per try), so a copied file resists PIN guessing.
- Five wrong tries in a row start a 5-minute wait. The wait is stored on disk, so restarting the app doesn't skip it.
- Losing both the PIN and the recovery key means the data, backups included, cannot be recovered. That is by design.

## Database conventions (from Phase 1 on)

Every household table is **sync-ready**:

- `id` is a random UUID.
- `created_at` and `modified_at` are ISO-8601 UTC.
- `deleted` is 0 or 1: rows are marked, never erased.
- Every change is written to `change_log`.

Schema changes are numbered files in `src-tauri/migrations/`. Each runs exactly once, and SQLite's `user_version` records how far a database has got.

## The inventory data model (Phase 1)

`src-tauri/migrations/0002_inventory.sql` holds the whole model, commented table by table.

```
category ─< subcategory ─< field_def        (templates are data, not code)
    │            │
    └────────────┴──< product ─< size_variant
                        │   └──< lot ─< stock_reduction (reason: used, donated, spoiled, expired)
                        │         └── location (a tree: Home › Basement › Shelf B)
                        └── catalog_item   (the seed catalog it came from, if any)

link:   any record ──type──► any record   (one row, read from both ends)
circle (tiers, closest first): Household › Extended family › Close friends › Friends › Neighbors › Parish, town and civic
person, stress_event
```

- **Units inside a container.** When a non-food product sets `units_per_package` (60 pills in a bottle), its use per week is counted in those units, so it reads the way a habit does (14 pills a week). `inventory::flow` converts to containers for days, reorder points and stock targets; stock, safety stock and spares stay in containers. Food counts by servings instead.
- **Product vs. lot.** A product is what something is. A lot is one purchase of it, at one location. On hand = the lot's quantity minus its reductions (the `lot_on_hand` view).
- **Typed links** (`src-tauri/src/links/`). A link is one row: "Generator **needs** Gasoline". Read from the gasoline's side it says "**Used by** Generator". Since there is only one row, a link added on one record appears on the other, and removing it removes it from both. Symmetric types (Works with, Look-alike of) are stored once.
- **Principle fields on product.** Critical flag and redundancy target (robustness), safety stock, uses count and staple or experiment tag (antifragility), held for (communitarianism), plus burn rate, lead time and the renewable tag (systems thinking).

## The seed catalog

```
data/seed/*.xlsx ──build.rs──► catalog.json (compiled into the app) ──on unlock──► catalog_item + link
```

- `build.rs` reads every tab at build time; the app carries the catalog with it and never reads `data/seed/` at run time.
- On unlock, `catalog::sync` compares the built-in catalog's version with the one the database last imported, and re-imports only if it changed. Entry ids come from workbook + tab + item name, so a re-import updates entries; an entry removed from a workbook is marked deleted.
- **Link check.** Substitutes and Works with are free text. A phrase becomes a link only when it names exactly one catalog entry (same tab preferred, then same workbook). Every other phrase is kept as a plain-text mention, so the import cannot create a broken link. `npm run seed:report` writes `docs/seed-link-report.md`: every link created and every phrase kept as text.

## Templates, profiles and units (Phase 1)

- **Category templates** live in `data/reference/category-templates.json`: each category's subcategories and fields, grouped into sections. `templates::sync` writes them into `field_def` on unlock. Edit the file and rebuild to change a form; no code changes needed.
- **Profiles** (`src-tauri/src/profile/`): energy from the NASEM 2023 equations, protein and macronutrient ranges, and vitamins and minerals from `data/reference/dri-rda-ai.tsv`. Each file names its source.
- **Units** (`src-tauri/src/units/`): the household enters feet, inches and pounds; `household::save` converts once and stores metric; reading converts back. IU conversions for vitamin labels live here too.

## USDA reference foods

```
USDA FoodData Central CSVs ──tools/usda-convert──► data/reference/usda-foods.tsv ──compiled in──► usda::search, usda::nutrition
(SR Legacy 2018, Foundation Foods 2026)            (8,188 foods, nutrients per 100 g, portions)
```

- A food product may name a reference food (`attributes.reference_fdc_id`) and its serving size in grams (`attributes.serving_size_g`).
- `usda::nutrition` gives each nutrient per serving: the label's value if entered, otherwise the reference value scaled to the serving (marked "USDA estimate"), otherwise unknown. Label values always win.
- To refresh: download the SR Legacy and Foundation Foods CSV zips from https://fdc.nal.usda.gov/download-datasets, unzip each, then run
  `cargo run --release --manifest-path tools/usda-convert/Cargo.toml -- <SR folder> <Foundation folder> data/reference/usda-foods.tsv`.
  The raw downloads (about 90 MB) are never committed.

## Phase 1 screens

| Screen or component | What it does |
| --- | --- |
| `screens/Inventory.svelte` | Product list with status cues, and the switch between list, Create New Entry, product detail and Locations |
| `components/EntryForm.svelte` | Create New Entry: search first, prefill, quantity, split, save (catalog matches with Undo; new products after review); Quick save; the safety gates (look-alike warning, mushroom checklist, carrot family) |
| `components/ProductView.svelte` | One product: flows, lots, take from stock, add stock, edit or finish a Quick save, links |
| `components/PlanningCard.svelte` | Always shown on a product: Critical item, use per week, units in each container, units to hold. The dashboard opens a product here with the right field focused (`openProduct` in `stores/nav.svelte.ts`) |
| `components/TemplateFields.svelte`, `PlanningFields.svelte`, `LotFields.svelte` | The template's fields by section; the principle fields; quantity, dates and the location split |
| `components/LinksPanel.svelte` | Typed links for a record, worded from its side |
| `components/Locations.svelte` | The location tree |
| `screens/Household.svelte` | Profiles in U.S. units and each person's daily needs |

## Readiness and goals (Phase 2)

```
profiles ─► household::needs ─┐
                              ├─► readiness::compute ─► days per nutrient ─► Headlines A and B
inventory (eligible lots) ────┤        │                water, cooking fuel, limits, fat quality
data/reference/lifelines.json ┘        └─► 7 lifelines ─► milestone ladder ─► stock targets
                                                    │
pathways, skills, dependencies, goals, certs ───────┴─► planning::dashboard ─► top 7 actions
```

- **Nothing is stored as a score.** `readiness::compute` works everything out from inventory and profiles each time it's asked, so a figure can never go stale. The tables added in `migrations/0005_readiness_goals.sql` hold only what the household decides: goals, skills, certifications, pathways, outside dependencies, the purpose statement and the target rung.
- **Days per nutrient** follow the spec's formula: food on hand ÷ the household's daily need. Three adjustments are built in:
  - **Allergies:** each member's share comes only from food they can eat. The exact answer checks every group of members.
  - **Food that needs heat** counts only while cooking fuel lasts.
  - **Lots that don't count:** use-by lots drop on their date, best-by lots count through their grace period, and giving-reserve lots never count.
- **Headlines:** A (calories and macros) is set by the first of those to run out. B (micronutrients) uses only nutrients with data for at least half the food, and names the rest as "too little data". Both are shown shelf-stable or with power, and at normal or reduced (2/3) rations.
- **Lifelines** come from a data file, like the templates. A product serves a lifeline by category, subcategory or field value. A lifeline's days are the fewest among its *critical* items that have a use rate, plus the food, water and cooking-fuel figures. A lifeline with nothing measurable says "not measured" rather than zero.
- **Pathways:** stock on hand and skills held at Practiced or better are found automatically. The household adds produced, community and grid pathways. A need on a single pathway, or on the grid alone, is flagged.
- **Actions** are ranked by leverage, following Meadows: missing information and structure come before buying more. Examples: finish profiles, a lifeline under 72 hours, a missing or single pathway, a high-risk dependency with no backup, set use rates. Then come expiring certifications, goals behind pace and missing spares, and last, restocking. The dashboard shows the top 7.
- **Tests:** `readiness/tests.rs` builds a test household and checks every figure against arithmetic written out in the test; `planning/tests.rs` checks the single-pathway flag, pacing, certification reminders and action ranking.

| Screen | What it does |
| --- | --- |
| `screens/Dashboard.svelte` | Purpose statement, days by lifeline with status cues, top 7 actions, pathways summary |
| `screens/Readiness.svelte` | Days of supply in full, each lifeline's items, pathways per need, outside dependencies |
| `screens/Goals.svelte` | Milestone ladder and target rung, stock targets, goals with pacing and every resource |
| `screens/Skills.svelte` | Skills at four levels per person, certifications with expiry cues |
| `components/Cue.svelte` | ● OK, ▲ LOW, ■ OUT, ○ NOT MEASURED: color plus symbol plus word |

## Rhythm: digest, tasks and giving (Phase 3)

```
inventory, readiness, goals, certs, tasks ─┐
calendar: rotation, seasonal.json, birthdays ┼─► rhythm::all_reminders ─► digest: critical, warnings,
reminder_ack (done, snoozed + reason) ──────┤                                this week's category, the rest
last opened ────────────────────────────────┘                                (top 7 + more; snoozed listed)
```

- **Nothing runs in the background.** Like readiness, reminders are worked out when the app opens (`open_digest`), and only the household's decisions are stored, in `reminder_ack`. A reminder's key names what it's about and, if it recurs, the period (`seasonal:fall:2026`, `weapon_check:2026-11`), so marking this year's fall review done never hides next year's.
- **Rotation.** One category a week on a 9-week cycle, starting the Monday of the first opening. A week's review is owed until it's marked done; missed weeks roll forward, one after another, rather than being skipped.
- **Seasonal reviews** come from `data/reference/seasonal.json`: fall prep (October), spring water and garden (March 20 to April 30), both daylight-saving changes (U.S. rule), and each birthday. After its window a review stays as an overdue warning for 30 days. Edit the file and rebuild to change the dates.
- **Tiers.** Critical: expired medicine, anything past use-by, a critical item that's out, water under 72 hours, a weapon recorded "Not secured". Warning: expiring within 30 days, below reorder point, no spare, certifications, goals behind, overdue tasks, overdue reviews. Info: the week's category, reviews, tasks due, quick saves, gifts awaiting approval.
- **Time away.** After 7 days or more, critical items come first, then everything that became due while away in one list, then the rest.
- **Snooze** needs a short reason; up to 14 days, critical no more than 3. Conditions (an expired lot) can be snoozed but not marked done: they clear when fixed. `rhythm::honesty_report` lists every snooze, flags repeats, and lists lowered target rungs (logged by `planning::save_settings`). It is the first live report on the Reports screen.
- **Tasks** (`rhythm/tasks.rs`): a template lists what it uses up (taken from stock as "used", oldest lot first, in pills when the item sets inner units) and what it wears (hours or uses, in `wear_log`). A run records planned against actual; each line's plan becomes the average of its last 5 actual runs. A recurring task moves its next date on when run.
- **Giving** (`rhythm/giving.rs`): the 3-month floor (food and water by days over 90; other items by 90 days of use plus safety stock, never below the spare), the giving reserve, near-expiry lots (60 days, oldest first, less what will be used before then), people who can teach, and money. Gifts from surplus wait for a head of household's approval (`person.head_of_household`); the rest are recorded as given. Goods leave stock as "donated", linked to their gift. Stock targets for food, water, hygiene and basic medicine carry a 10% giving reserve (`readiness::GIVING_RESERVE_SHARE`).
- **Tests:** `rhythm/tests.rs` walks a month of dates (rotation with a missed week, the fall and daylight-saving reviews, a birthday, a lot going from expiring to expired, snoozes and their limits) and checks the repeated snooze reaches the report; it also covers tasks, the floor and approval.

| Screen or component | What it does |
| --- | --- |
| `components/DigestCard.svelte` | The digest on the Dashboard: open, mark done, snooze with a reason, show more, the snoozed list |
| `screens/Tasks.svelte` | Build tasks, run them with actual amounts, see planned against actual |
| `screens/Giving.svelte` | The floor, approvals, near expiry, reserve, surplus, skills and money, and the giving record |
| `screens/Reports.svelte` | Snoozes and lowered targets now; the full set in Phase 8 |

## Relationships, tags and the skills library

```
person ─< person_relation (one row each way: "Jacob is husband to Kaia" / "Kaia is wife to Jacob")
person columns: allergies, diet_restrictions, medical_history, skills_hobbies (hobbies) ─ comma-separated tags
data/reference/skills.json ─► library::library() ─► skill suggestions, hobby tags, library::strengths()
data/reference/tags.json ──► starter tags (FDA's 9 major allergens, diets, medical)
```

- **Relationships** (`household/relations.rs`, migration 0008): entering one side writes the reverse, worded by the other person's sex. Parent and child rows can carry "adopted". "Household member" (renter, boarder, caregiver, prolonged visitor) reverses to "Host". `person.needs_care` marks someone who needs ongoing care.
- **Tags** stay in the person's existing text columns as comma-separated lists, so readiness's allergy matching works unchanged. `components/TagInput.svelte` suggests tags already used (most used first), then starter tags, and `lib/tags.ts` catches near-duplicates (other capitals, plural or singular, a one- or two-letter typo) and asks which was meant.
- **Skills library:** 47 families, each entry `[name, kind, thinking, capacities, serves, tier]`. A new skill takes its Maslow tier and pathway need from it, and a known skill keeps its library spelling. `components/PersonSkills.svelte` shows and edits a person's leveled skills on their profile; `components/SkillLibrary.svelte` on the Skills screen is the review page.
- **Strengths** (`library::strengths`): skills at Practiced or better, and hobbies, mapped to capacities and ways of thinking; capacities nobody brings; and who carries each allergy, diet and medical tag. Shown on Reports.

## Interface layers

| Folder | Role |
| --- | --- |
| `src/lib/styles/theme.css` | Color tokens for 4 palettes (dark, light, and a high-contrast version of each). Every color comes from a token. Controls use `--border` (at least 3:1 contrast); decorative lines use `--divider` |
| `src/lib/stores/` | Shared state: preferences, current screen, screen-reader announcements |
| `src/lib/api/` | Typed wrappers for the backend commands |
| `src/lib/components/` | Reusable pieces: sidebar, Ctrl+K search, PIN field, recovery-key sheet |
| `src/lib/screens/` | One file per screen |

**Accessibility rules every screen follows:**

- Each screen starts with an `h1 id="screen-title"`, which receives focus on arrival.
- All controls are real buttons and inputs with visible labels.
- Status messages use `role="status"` or `role="alert"`.
- Sizes are in `rem`, so the text-size slider scales everything.
- Status cues combine color, symbol and word.

## Tests

| Command | What it checks |
| --- | --- |
| `npm test` | Interface: keyboard-only flows, axe accessibility scan of every screen, color contrast of all palettes, theme following Windows, offline guarantees |
| `npm run test:rust` | Backend: encryption (the file is unreadable without the key), PIN and recovery key, lockout, backups, CSV format, migrations |
| `npm run check` | TypeScript and Svelte type checking |

## Running

| Command | Does |
| --- | --- |
| `npm run app` | Builds and opens the app in development mode |
| `npm run app:build` | Builds the Windows installer (`src-tauri/target/release/bundle/nsis/`) |

Setting `ADJUVANDUM_DATA_DIR` to a folder before running makes the app use that folder instead of `%LOCALAPPDATA%\Adjuvandum`. This is useful for trying things on throwaway data.

## Knowledge: the Reference Library (Phase 4)

```
data/reference/guides.json ──┐                            ┌─► Library search (SQLite FTS5: catalog, guides, finds)
data/manuals/manifest.json ──┼─► guide (seed) ────────────┤
household notes, recipes, ───┘   guide_file (bytes, encrypted)
documents                                                  ├─► herb and fungus pages: Tier 1 │ Tier 2 │ Safety
catalog_item (tab 2b) + data/reference/plants.json ────────┤     look-alikes side by side, photos, links, finds
forage_find, practice_log, photo ──────────────────────────┴─► printable binder and quick cards
```

- **Module:** `src-tauri/src/knowledge/` (`mod.rs` guides, search, herb pages; `safety.rs`, `finds.rs`, `practice.rs`, `photos.rs`, `binder.rs`). Tables are in `migrations/0009_knowledge.sql`.
- **Seed guides** are short step-by-step summaries written from a named source (CDC and Ready.gov pages, read on 2026-11-18), synced on unlock like the catalog. Each "needs" names catalog items, which become two-way links; a name that matches nothing is listed on the Library screen as flagged for review. Built-in guides can't be edited; the household adds its own notes, recipes, guides, quick cards and documents.
- **Household documents** (PDFs, owner's manuals) are kept as bytes inside the encrypted database (`guide_file`), up to 50 MB each, and opened in the window from memory (a `blob:` URL), so they never sit unencrypted on disk. The window's security policy allows `blob:` frames for this; it still allows no network.
- **Manuals** (public domain) are listed in `data/manuals/manifest.json`. Each has a **topic** (its Library shelf, 20 in all), the **skill families** it serves, and `commercial_ok` (false = free to share but left out of a future sold edition; see `docs/licensing.md`). `npm run fetch:manuals` downloads them, checking each against the sha256 recorded the first time; the installer bundles the folder (about 3.5 GB, 248 files on 20 shelves; a few long books, such as the Summa Theologica, are Project Gutenberg plain text, which the window shows as text). Sources are U.S. government works and books published before 1931. A military manual is included only when its public-release statement is confirmed. The Library's Manuals tab shows the shelves and, for each skill family, the guides and manuals that serve it; a Rust test fails if any family has none.
- **Reading for goals and tasks** (2026-11-21): goals and tasks carry the same skill families as the Library (`goal.families`, `task_template.families`, migration 0024). `library::suggest_families` guesses up to 3 from the name. It compares word stems ("canning" and "canned" both give "can") with each family's name and skill names. A word shared by many families counts for less, and a skill named in full counts most. `FamilyPicker.svelte` follows the name as it is typed until the household changes the list by hand. `knowledge::reads` ranks every guide and manual tagged with one of those families. The order is: more families matched; then words shared with the book's title, the skill it teaches, or (at half weight) its summary; then guides and quick cards before manuals; then focused books before broad ones. `ReadList.svelte` shows the top 3 under each goal and task, and each title opens in the Library.
- **Search** is SQLite's FTS5 full-text index (`knowledge_fts`), rebuilt on unlock only when the catalog or seed guides changed, and kept current as guides and finds are saved. Titles count ten times body text. Whatever is typed is turned into quoted words, so stray quotes or operators can't break a search.
- **Herb pages:** Tier 1 (clinical evidence) leads with the Combined clinical rating, then each source with its origin: Cochrane, WHO, EU well-established use, U.S. (NIH / Natural Medicines), with Asian traditional systems recorded alongside. Tier 2 (traditional and field use) holds EU traditional use, survival-medicine literature and field preparation. The catalog's single EMA column is split: "Well-established use" goes to Tier 1, "Traditional use" to Tier 2. Safety (cautions, avoid-for) has its own panel, and is checked against the household: allergy and medical tags, pregnancy, nursing, children under 12, and prescriptions on hand. That check is a word match, and the screen says so.
- **Look-alike links:** on import, a Look-alike warning that names another plant or fungus on the same tab becomes a two-way "Look-alike of" link. Pairs where a name appears for another reason ("smells of onion or garlic") are listed in `plants.json` under `lookalike_ignore`.
- **Safety gates in the backend** (`knowledge/safety.rs`). New entries, Quick saves, added stock and finds all pass the same checks: the look-alike warning must be confirmed as read; a mushroom needs all four checklist steps and the spore print color; carrot-family plants (found by botanical family in `data/reference/plants.json`, with the catalog's wording as a second net) are stocked only as bought or garden-grown and are never harvested as finds; dangerous plants and deadly fungi are never stocked or harvested. A product typed in by hand under a plant's name ("morels") meets the same gates. The `forage_find` table also refuses a mushroom row without the checklist, so no code path can skip it.
- **Finds** are harvested or sightings. Anything unidentified, carrot-family or dangerous is a sighting only. A recorded spore print color that doesn't match the catalog's makes a find a sighting only.
- **Practice and sign-off:** a practice session records which steps of a guide's practice checklist were done. A household member at "Can teach" in that skill signs it off (never their own), every step must be done, and the learner moves up one level. Signed-off sessions stay in the record.
- **Photo library:** `tools/photo-fetch` (run with `npm run fetch:photos`) downloads openly licensed iNaturalist photos (CC0, CC BY, CC BY-SA only) by scientific name: curated taxon photos first, then research-grade observations. It writes them as WebP (at most 1024 px) with `data/photos/manifest.json` recording each photo's license, photographer and source page for credit. The photos are bundled with the installer, not committed to git. The household's own photos are kept in the encrypted database. Every photo strip says photos are never proof of identity.
- **Binder:** one printable HTML page: quick cards (one per page), guides, "Know on sight" (dangerous plants and fungi), every herb and fungus page, and the household's notes and recipes. Sections are numbered and links become "see §12" (HTML can't know printed page numbers). Saving it records the date; any later change to a guide, card or note, or a catalog update, puts "Reprint the binder" in the digest.

| Screen or component | What it does |
| --- | --- |
| `screens/Library.svelte` | Search, then sections: guides and cards, herbs and fungi, finds, practice, binder; Back and a breadcrumb trail |
| `components/HerbView.svelte` | One herb or fungus: both tiers, safety, facts, photos, look-alikes side by side, related links, finds, add a photo |
| `components/GuideView.svelte`, `GuideEditor.svelte` | A guide, card, manual or document (PDFs open from memory); add or edit the household's own |
| `components/FindForm.svelte` | Log a find: harvested or sighting, the gates, and a live list of what's still needed |
| `components/PracticePanel.svelte` | Log practice against a checklist; sign-offs |
| `components/SafetyGates.svelte`, `lib/safety.ts` | The gates on screen, shared by Create New Entry, Add stock and finds |
| `components/PhotoStrip.svelte` | Photos with credit, loaded on demand |

## People: human capital and relationships (Phase 5)

```
person (outer tier: Extended family, Close friends, Friends, Neighbors, Parish, town and civic)
  ├─< person_relation      one row each way, as in the household: "Ruth is neighbor to Jacob" / "Jacob is neighbor to Ruth"
  ├─< person_skill         the same table as household skills, so a skill search finds everyone who has it
  ├─< person_resource      truck, generator, well, chainsaw, radio, and the needs each serves
  ├─< person_availability  likely, maybe or unlikely for each scenario; "default" covers the rest
  └─< help_log             help given and received, dated
data/reference/scenarios.json ─► the 15 Test Run scenarios (Omaha order), with who may be unavailable in each
```

- **Module:** `src-tauri/src/people/` (`mod.rs`, `tests.rs`); tables in `migrations/0013_people.sql`. `0014_tiers_roles.sql` (user decision, 2026-11-19) makes the circles six tiers (Household, Extended family, Close friends, Friends, Neighbors, Parish, town and civic: Parish and Town and civic merged, the town circle retired and its people and gifts moved) and adds the roles doctor/patient, teacher/student and engineer; "Priest/Pastor" is the priest label.
- **One person table.** Outside contacts are `person` rows outside the household circle. Every household figure filters on the household circle: energy needs, birthdays, allergies and the herb safety check, strengths, the Skills screen, certifications and skill pathways. A test proves a contact's skill never becomes a household pathway.
- **Relationships** use the household's pattern: one entry writes both sides, the reverse worded by the other person's sex (aunt and nephew, godmother and goddaughter, priest and parishioner, employer and employee). A role outside the family (friend, neighbor, priest) can be set to everyone in the household at once; a family role belongs to one person. Household relationships stay household-only, and household roles (husband, renter) can't be given to a contact.
- **Search** (`people::search`) covers everyone, household included, by name, trade, skill, tool or need. A need ("water", "medicine") matches skills that serve it (from the skills library) and tools tagged with it. Best skill level first.
- **Availability:** each person can be rated per scenario, with a reason; a scenario left unrated uses the person's default; no rating at all means "not rated". `people::counts_on` is true only for "likely": Test Run (Phase 6) counts on no one else.
- **Family and stays (0015_stays.sql, `people/stay.rs`):** family proper = blood, marriage or adoption ties within the household (`stay::is_family`); renters, boarders, caregivers and visitors living with us are tier Parish, town and civic. `stay::take_in` moves a contact into the household (non-family get a household-member tie to the whole family) and opens a stay; `stay::depart` closes it, ends household-member ties, and moves family to Extended family and others to Parish, town and civic. Consent records its date (`person.consent_on`).
- **Travel time:** when only miles are entered, the screen shows an estimate at 2.4 mph on foot (the average of a healthy adult's 3.0 mph and the 1.8 mph, 0.8 m/s, gait speed that marks frailty, so someone infirm or in need of care is not overpromised) and 30 mph by car (safe or delayed emergency driving), marked as an estimate (user decision, 2026-11-19).
- **Privacy:** records stay in the encrypted database. Each contact has a consent box ("They have chosen to share what is kept here"); until it's ticked, the screen reminds the household to ask.
- **Tests:** `people/tests.rs` checks both "done when" items (a skill search lists every holder, best first; availability changes by scenario and only "likely" counts), both-sided wording, and that contacts never enter household figures. `tests/people.test.ts` drives the screen by keyboard with an accessibility scan.

| Screen or component | What it does |
| --- | --- |
| `screens/Relationships.svelte` | Find someone (name, trade, skill, tool, need); who is available in a chosen scenario, rated inline; people by group, and trades and professionals |
| `components/ContactView.svelte` | One person: details and offline contact, how we know them, skills, tools and resources, availability by scenario, help given and received |

## Test Run (Phase 6)

```
readiness + inventory ──testrun::gather──► engine::Inputs ──engine::run × (best, likely, worst)──► failures by day
                       testrun::assumptions (sourced defaults, household changes) ──► each case's figures
people (likely available), pathways, dependencies, library ─► SWOT + 3-5 actions ─► approved actions become goals
RunResult ─► test_run (saved snapshot, JSON) ─< after_action (what happened, why, what changes)
```

- **Module:** `src-tauri/src/testrun/` (`engine.rs` pure and hand-checked, `mod.rs` database side, `tests.rs`); tables in `migrations/0016_test_run.sql`. Scenario effects, durations, cascades and sources live in `data/reference/scenarios.json`.
- **Engine:** day by day. A stock S drawn at R a day from day D fails on day D + ⌊S ÷ R⌋. The grid and municipal water go on the scenario's days; cascades: heat (in the cold), cooking fuel, the cold chain, backup power and the devices it runs, phones the day after the grid. Critical items with a use rate are drawn every day. No resupply.
- **Range:** best (reduced rations, filters count, freezer 48 h), likely (normal intake, freezer 24 h), worst (water +25%, items +25% faster, fridge lost at 4 h). The assumptions are listed with every run.
- **Screen:** `screens/TestRun.svelte`: scenario picker (household order), length, timeline, lifeline grid (amber within 3 days of failing, then red; rows read to Narrator as one sentence), failures with fixes (people likely available, library entries), written briefing (prints; Microsoft Print to PDF), SWOT, actions to goals, after-action review, saved runs.
- **Tests:** `testrun/tests.rs` checks failure days by hand for a test household, the range, SWOT, actions, goals, snapshots and reviews; `tests/testrun.test.ts` drives the screen by keyboard with an accessibility scan.

## Emergency Plans and Emergency mode (Phase 7)

```
data/reference/plans.json ──first open──► emergency_plan (+ one drill each)
emergency_plan ─< plan_role (person, duty)          household_setting 'comms_plan' (JSON)
child_pickup (child, place, who may pick up)        utility_shutoff (where, tool → product)
drill ─< drill_log (when, with time; minutes; what went wrong, why, what changes)

household_setting 'emergency' (JSON, while one is declared) ─┬─► rations: food logged as used vs plan → suggestion → household confirms
                                                             ├─► rhythm::all_reminders: warnings escalate to critical
                                                             └─► stress_event (opened on declare, closed with its review)
```

- **Module:** `src-tauri/src/emergency/` (`mod.rs`, `tests.rs`); tables in `migrations/0018_emergency.sql`. Starting plans and their sources are in `data/reference/plans.json`.
- **Emergency mode is a mode of the whole app, not the emergency.** `stores/emergency.svelte.ts` holds whether the mode is on (and the screen to return to), and Ctrl+E switches it in `Shell.svelte`. While it is on, Shell sets `html[data-emergency="on"]`, which forces the dark palette (`prefs.applyPrefs`, called untracked) and turns off every transition and animation (`theme.css`). Shell also shows the emergency banner over every screen; the banner reads `emergency_state` when the mode opens and on each change of screen, with no timers. Emergency home (`screens/Emergency.svelte`, screen id `emergency`) is the starting screen. Declaring an emergency is a separate action on it.
- **Phases:** `EmergencyState.phase` is "hits" while a sudden event is happening (the scenario has `impact`), then "aftermath". `emergency::passed` sets the first day of the aftermath (`aftermath_on`), which is day 1 of the day count. `emergency_plan.after_steps` (migration 0019) holds the "Afterward" list; plans made before it get the starting steps once (`plan_after_steps_filled`).
- **Rations:** `emergency::rations` uses calories, because rations are defined as 2/3 of energy need. Another nutrient that runs out first is named in a note, since cutting portions doesn't fix it. "Faster than plan" means more than 110% of the planned calories per day, from food taken from stock as "used" since the emergency began.
- **Energy:** nothing runs on a timer. Emergency mode fetches its figures when it opens and after each action. The chime sounds once for each new critical item (Web Audio, no sound file).
- **Event times:** lists of events carry `recordedAt` (the row's `created_at`). `eventStamp(date, recordedAt)` in `src/lib/api` shows "YYYY-MM-DD, HH:MM:SS" when the event was recorded on its own day, and the date alone otherwise.
- **Screens:** `screens/Plans.svelte` (plans, roles, communications plan, pickup, shutoffs, drills, one-page print) and `screens/Emergency.svelte` (terminal view). Test Run shows "The plan for this scenario", with gaps from `emergency::walk`.
- **Tests:** `emergency/tests.rs` covers the starting plans, saving, drill dates and reminders, escalation, the ration arithmetic and the plan walk-through. `tests/emergency.test.ts` drives both screens by keyboard, with accessibility scans.

## Bug-out, part A (Phase 7)

```
product.weight_g | product.volume_ml × density(liquid | own figure) ──► weight per container
kit (kind, purpose, days, owner, carrier, weighed_g) ── its own storage location ◄── Move ("Packed")
product.grab, grab_tier, grabber_id ("Grab when leaving": stays where it is)
person: body weight × ability % (household) | carry_limit_g (consenting relations) ──► limit; kits carried ──► load
```

- **Module:** `src-tauri/src/bugout/` (`mod.rs`, `tests.rs`); migration `0020_bugout.sql`. Densities: water 1 g/mL (USGS); gasoline, diesel, kerosene and propane from EPA Table MM-1 (metric tons per 42-gallon barrel). Food liquids count as water unless the item gives its own figure.
- **Units:** `src/lib/units.ts` holds the exact US customary constants. Weights are stored in grams and volumes in milliliters. `weightText` shows "25 lb 8 oz (11.57 kg)".
- **Screens:** `screens/Bugout.svelte` (capacity, kits, the marked list) and `components/BugoutCard.svelte` (on every item's page: weight or volume, and Grab when leaving).
- **Rules:** a weighed bag wins over the calculated sum. A kit can't be removed while it holds anything. Only contacts with consent can be counted, and only by their stated limit.

## The process-map redesign (Phase 7)

The redesign follows the process map that the user reviewed (current and proposed states; decisions of 2026-11-20). The principles are intuitive flow, efficient entry, and no lumbering processes in planning, testing or a live emergency.

- **Menus** (`stores/nav.svelte.ts` `MENU` and `CORNER`; `components/Sidebar.svelte`): the Dashboard, then 1 Parameters (People: Household, Relationships · Supplies: Inventory, Kits), 2 Assessment (Hunker-Down Test, Bug-Out Test, Reports), 3 Planning (Emergency Plans · Doing: Tasks · Growing: Skills, Goals, Giving). The lower-left corner holds reference and action: Library, Bug out, Declare emergency. The order is input, assess, plan, act, as a loop.
- **Take and Add** (`components/StockDialog.svelte`): a modal from each Inventory row and from the item's page. Reasons: used, gave, spoiled, expired, broken, lost, stolen (migration 0021 rebuilt `stock_reduction`). "Needs repair" sets equipment aside (`inventory/repairs.rs`, the `repair` table), and readiness subtracts open repairs. `components/RepairsCard.svelte` marks a repair fixed and can log what it used.
- **New item:** one check before saving (Confirm and save, Go back and edit, Discard). There is no separate Undo.
- **The item's page** (`components/ProductView.svelte`): At a glance comes first. The one Edit form embeds `PlanningCard` and `BugoutCard` (`bind:this`, `changes()` and `commit()`) and saves them together. Food weight comes from its label (`bugout::label_weight_g`).
- **Kits** (`components/PackChecklist.svelte`, `bugout/pack.rs`): a checklist with one save. The freshest stock is packed first, and stock taken out returns to where most of it is kept.
- **Giving** (`rhythm/giving.rs`: `give_from_stock`, `resolve_recipient`): one action records the stock, the gift and the help log. `gift.person_id` (migration 0022) remembers who received it, and a typed name can be saved as a contact.

## Bug-out, part B (Phase 7)

- **The grab list** (`bugout/grab.rs`, `components/GrabList.svelte`): whole kits plus items marked to grab, sorted into tiers (first, then, if_time) with who grabs each. `household_setting` `grab_targets` holds the minutes for each tier, shown beside the last evacuation drill.
- **The kit check** (`bugout/check.rs`): `function_of(category, subcategory, name)` gives each item a function, `needs(kind)` lists what each kind of kit needs, and each `Kit` carries its `check`. Documents count when an item's name mentions them. The start-over list is `data/reference/startover.json` plus `check::start_over`.
- **Vehicles** (`bugout/vehicles.rs`, migration 0023): range = mpg × (tank × usual fill + gas cans of the same fuel with a known volume kept with the vehicle: in its location subtree, or in a vehicle kit not inside any vehicle). Fuel stored elsewhere is `elsewhereGal`/`couldAddMiles`. The best mpg is the default. `add_vehicle` makes the location and the figures in one step, from Kits or Inventory › Locations.
- **Towns in reach** (`bugout/towns.rs`, `components/TownsInReach.svelte`): from the home ZIP (`household_setting` `home_zip`), the farthest town of 10,000+ (else 2,500+) in each of 8 directions, within range ÷ 1.25 (circuity, Ballou et al. 2002). Data: `data/reference/towns.tsv` and `zcta.tsv`, built from Census files by `tools/towns-convert`. A town opens its coordinates and FM 21-26 (`nav.openGuide` → Library).
- **Documents and cash** (`bugout/papers.rs`, `components/PapersCard.svelte`): checked by hand; `household_setting` `papers_checked_on`; due every 182 days.
- **The Bug-Out Test** (`bugout/evac.rs`, `components/EvacTest.svelte`, screen `screens/BugoutTest.svelte` under Assessment) is a focused calculation; the general Hunker-Down Test engine (screen id `testrun`) reads the whole house. Only kits go, plus the vehicle when driving. It reports days of water (1 gal per person per day), food (calories) and critical medicines, at 1, 3, 7 and 30 days.
- **Emergency mode:** `emergency::BUG_OUT` is a declarable event with lengths of 1, 3, 7 or 30 days. While it is happening, Emergency home shows the grab list to tick off and the evacuation plan. The Bug out screen's Go declares it and opens the mode.

## Reports and the network (Phase 8)

```text
Parameters (inputs)                          Assessment (reads them)
person.trust, contact_kind, org_kind ───┐
contact_group + member, person_knows ───┼──► network::assess ──► Network screen (7 reports + the arc)
emergency_route, 'succession' setting ──┤
repair, drill_log, help_log ────────────┘
snapshot (monthly; daily in an emergency) ──► trends, recovery trajectory
everything ──► reports::build::build(key) ──► Report ──┬─► Reports screen (ReportView, TrendChart)
                                                       ├─► reports::csv  (UTF-8 + BOM, ISO dates)
                                                       ├─► reports::pdf  (written directly, grayscale, US Letter)
                                                       └─► reports::html (print dialog; front of the binder)
```

- **Network inputs** (migration 0025): each contact has a trust rating ("Would they show up?": yes, likely, unsure, no), is a person or an organization (with a kind; emergency services, government, utilities, medical and charities are *linking* ties), can be in groups (`people/network.rs`; a group counts as everyone in it knowing one another) and can be linked one-to-one ("knows"). Emergency Plans keeps routes (`emergency_route`), a succession order, and the tiered-calling setting (`emergency/network.rs`). In Emergency mode the contacts are called in tiers (household, the calling order and out-of-town contact, then the wider circles; "no" left out), ticks are kept in `EmergencyState.reached`, and a warning shows until someone outside the household is reached. The end-of-emergency review asks which ties held, broke or are new (`TieAudit`, on `stress_event` and `after_action`).
- **The arc** (migration 0026): `EmergencyState.stage` runs event → acute → recovery → rebuilding; declaring is the event (or acute for slow events), "It has passed" is acute, Emergency mode moves it on, and ending it is adaptation. `stress_event.stages` keeps the dates.
- **Network screen** (`network/mod.rs`, `screens/Network.svelte`, under Assessment): single points of failure (a skill held at Proficient+ by one household member, a need on one pathway, a dependency with no backup, a duty held by one person, one person holding more than half the duties, one route to a place, one reliable outside tie, no successor); bridges (scored from skills the household lacks, tools, linking, trust, availability and links), and what is left without the top three; tie quality (trust beside help given and received); bonding, bridging and linking with the outside-to-inside (E-I) index; who takes charge; the arc and the recovery trajectory; repair times (MTTR, MTBF) and drill times. "Plan this" turns a finding into a goal due in 90 days.
- **Reports** (`reports/`): thirteen, the spec's twelve plus "Snoozes and lowered targets" (which also carries the trap alerts). Each is a `Report`: purpose, "Needs action" first, an optional trend, then sections with tables, then sources. One template feeds the screen, the CSV, the PDF and the print page, so they never disagree. The PDF writer (`reports/pdf.rs`) uses the two standard fonts every reader has (Helvetica, Helvetica-Bold, WinAnsi), gray only, wraps cells, repeats a table's header on a new page, and draws the trend with dashes so lines read in grayscale. Charts on screen are plain SVG (`components/TrendChart.svelte`) with the figures repeated in a table for screen readers; uPlot was not needed.
- **Snapshots** (migration 0027): `reports::take_due` runs when the app opens (`open_digest`) and on the Emergency screen: one a month, and one a day during an emergency. Each holds days of food, water and each lifeline, containers per category, goals, and the last 30 days' waste. Nothing runs in the background.
- **What matters** (`reports/matters.rs`, migration 0028): a monthly check-in on morale, health, relationships, and faith or meaning (a note and an optional 1-5 rating each), on the Dashboard and in the Readiness report. Trap alerts: drift to low performance, rule beating, shifting the burden, success to the successful, seeking the wrong goal (escalation and the tragedy of the commons wait for the community layer); on the Dashboard and in the honesty report. A rise in waste two months running is flagged in the Expiry report.
- **Binder:** the four household reports (Emergency plans and drills, Readiness dashboard, Inventory by location, Medicines and medical safety) print at the front of the binder; a change to plans, people, places or settings since the last print adds them to the reprint prompt.

## Goals rework, batch D (2026-11-22, after the Phase 8 hand-test)

Decided with the author (build notes, rounds 4 and 5). Migration 0029.

- **Purpose**: `goal.why` (open text) beside the existing Maslow need tier. An active goal
  without one shows an "Add a why" prompt that opens the form on that field.
- **Anti-vision**: `goal.anti_vision` and `task_template.anti_vision`. Shown beside a goal that
  is behind, overdue or due a check-in, beside a task that is due or overdue, and in the Goals
  report ("If these slip"). "Plan this" fills it in: Hunker-Down Test (`testrun::anti_vision`,
  the failure day and range from the run) and Network (the finding's text).
- **Measurable**: `target_amount` + `target_unit`. A stock goal can also name a `measure`
  (`product:<id>` or `target:<Readiness stock target name>`); then `planning::goals` counts
  progress live from Inventory (on hand / target amount) and `auto_progress` is true. Other
  goals keep the progress typed in. `planning::measure_choices` lists the options.
- **Monthly capacity**: household settings `goal_capacity_money` and `goal_capacity_hours`
  (`planning::capacity`, `save_capacity`). When all active goals together ask more a month
  than a line allows, every active goal drawing on that line is flagged `stretch`.
- **S.M.A.R.T.** (`planning::smart`), advisory only: Specific (3+ words), Measurable (amount and
  unit), Achievable (resources entered, capacity set, not a stretch), Relevant (a lifeline,
  milestone or skill family), Time-bound (target after start). The form shows the same checks
  live (`smartPreview` in Goals.svelte); the list folds them under each goal.
- **Emergency mode**: the goal form asks only what, for whom and by when, with "Show every step".

## Batch A: quick fixes and the household (2026-11-22)

```text
theme.css  (narrow windows, max-width 1024px) ─► <dl> stacks: value under its title, in italics
household/stages.rs
  date of birth ─► life stage (child · transitional 14-17 · adult 18-20 · maturity 21-25 · unique 26+)
  heads + Husband/Wife ─► supreme head (husband; else a wife with children; else the oldest head)
  heads first, then oldest to youngest ─► household calling order (setting household_call_order)
        minors stay with the oldest adult; "needs care" with next of kin
  record_death ─► person.deleted = 1 + person_death snapshot ─► hand-over prompt (TakeOver.svelte)
people/network.rs quick_contact ─► outer tier (Parish, town and civic) + met_through + knows link
plan_role.lead ─► Lead / Backup on each duty
reports/thresholds.rs ─► Settings › Thresholds (editable) and the Judgments and thresholds report
reports/build3.rs ─► Redundancies · Too Many Chiefs · In Memory · Judgments; how_to_read(key) for all 17
```

Migration 0030 adds person.emancipated, person.met_through, plan_role.lead and person_death.
A death marks the person deleted, so every query that reads living people drops them without
change; emergency::roles now also filters on the person. Removing the record (entered by
mistake) restores them. The outside calling order and out-of-town contact drop household members.

## Batch H: Complexity Science at the household level (2026-11-23)

```text
complexity/mod.rs
  household_system (needs: power, water, fuel, internet, cell, a person, another system;
                    backups: an inventory item, counted only while some is on hand, or a note)
     └─► cascade(input) ─► round 1: systems that need it, with no usable backup, fail
                           round 2: systems that need a failed system fail ... until nothing new fails
  hazard_trigger (hazard, what to watch, the line, what we do before it, plan) ─► Plans (TriggersCard)
                                                                             └─► beside the plan in Emergency mode
  DOMAINS (Cynefin: clear, complicated, complex, chaotic) ─► optional on stress_event (end of an emergency),
                                                             drill_log and after_action (CynefinField)
reports/build4.rs (group "Complexity")
  Cascades · Diversity of sources (Shannon index of pathway kinds, scaled to five kinds)
  Specified and general resilience · Practice loop (drill_log.minutes) · Tipping points · Kinds of situation
```

Migration 0031 adds household_system (12 starters with fixed ids, editable), hazard_trigger (5
starters: what to watch filled in, the line and the action left blank) and a nullable cynefin
column on stress_event, after_action and drill_log. Cascades are computed on request, never
stored. Screens: Readiness › What depends on what (DependsOn.svelte), Emergency Plans ›
Triggers (TriggersCard.svelte). The reports list now holds 23.

## Batch R: Recommendations on every report (2026-11-23)

```text
build fn ── r.need(exception, rec(text, screen, goal)) ──► Report { exceptions, recommendations }
                                                             ├─► ReportView: under Needs action, "Open <screen>" + "Create Goal"
                                                             ├─► PDF / HTML: a numbered "Recommendations" list, "(on <screen>)"
                                                             └─► CSV: "Recommendations, Where" rows
```

- `reports::Rec` (mod.rs): the action, the screen where it is done (`screen_name` mirrors the sidebar), an
  optional goal title with its kind and Maslow tier, and `because` (the exception, which becomes the goal's
  anti-vision: "If nothing changes: ..."). `Report::need` pushes both; the same action is listed once.
- A goal is offered only where one fits; approvals, settings and one-off fixes just link to their screen.
- "Create Goal" makes a goal due in 90 days, like Network's findings. Every button that makes goals now
  reads "Create Goal" ("Create Goals" on Hunker-Down when several are ticked).
- Nothing to act on: "All is well. Maintain current discipline." (screen, PDF, CSV, print).
- `Table.links` (CellLink row, col, screen): a cell that opens the screen its figure comes from. Used on
  Kinds of situation's "The household has" column (clear and chaotic → Emergency Plans, complicated →
  Skills, complex → Readiness); each kind that doesn't fit yet gets a recommended step.

## The Social Map, and Emergency mode on reopening (2026-11-23)

```text
person (circle, trust, contact_kind, met_through) ─► people::socialmap::map ─► SocialMap.svelte (Assessment › Network › Social Map)
person_tier  ◄── triggers on INSERT and on UPDATE OF circle_id (migration 0032): every tier change, from any screen
help_log count ─► tie strength (line weight)   person.trust ─► crisis trust (line dashes)
person_knows + contact_group_member + met_through ─► links, shown behind "Show people known only through someone"
social_map_pos ─► dragged places; "Tidy up" deletes them all
```

- Rings = the six tiers (Household at the center). Faint zones behind them carry Bronfenbrenner's names
  (micro: Household to Close friends; meso: Friends and Neighbors; exo: Parish, town and civic; macro: the band
  beyond); in forced-colors mode they become dashed outlines. The time slider is the chronosystem: the screen
  works out each person's tier on a date from the history it was sent, so moving the slider asks nothing of
  the backend. People who existed before 0032 start in their current tier from the day they were added.
- Pan (drag the background, or arrow keys on the focused map), zoom (wheel, +, -, 0 to reset), drag a person
  (or focus them and use the arrow keys; Shift for bigger steps). Enter or a click opens the profile through
  `nav.openPerson` → `pending.person`, which Household and Relationships read on load. A table view lists
  the same people for screen readers. No animation and no timers.
- Emergency mode reopens the way it was left: `emergency_mode` in household_setting (encrypted), saved by
  `toggleEmergency`; declaring an emergency turns it on. A declared emergency with the mode off shows a
  notice with "Open Emergency mode" above every screen instead of forcing the mode.
- Round 2 (user hand-test, 2026-11-23): those who have died stay on the map (person_death joins the
  query) until their death date on the slider, with their links, so the map shows who knew them. Reading a
  crowded map, after Obsidian's graph: names in a crowded ring wait for zoom (1.6×) or hover; hover or focus
  lights a person and everyone they know (all link kinds, even behind the toggle) and dims the rest; a card
  beside the map lists who they know; people linked to each other sit side by side (union-find clusters);
  a crowded ring spreads into up to three lanes; lines use non-scaling strokes and names keep their screen
  size, so zooming in opens the map up.
- Round 3 (2026-11-23): a contact's relationships to household members (person_relation) are "relation"
  links, and the household's tie is drawn from the contact to each member who holds it (to the center only
  when there is none). The card lists them ("In the household: ...") apart from who they know, and connects
  or disconnects "knows" links in place ("<name> also knows" → Connect; Remove). Ending an emergency now
  leaves Emergency mode (emergency::end and the Emergency screen).

## Careers and Welcome and Orientation (2026-11-23)

```text
tools/onet-convert ─► data/reference/onet-occupations.tsv (1,016: interests, top elements, task keywords)
                      data/reference/onet-titles.tsv      (61,526 alternate titles, for search)
data/reference/roles.json: 28 survival roles (draft), six settings, chores for ages 4-5, the app's own careers

person_career (past/current, O*NET code or own words, employer = an organization) ─┐
person_skill (Practiced+), person.interest_pick or careers' interests ─────────────┼─► careers::what_they_bring
person.carry_ability (Bug out), birth date (stage: none <4, chores 4-5, helper 6-13) ┘     roles, by setting,
person_role (taken up, household only) ──► Welcome and Orientation report                transferable skills,
goal.measure "share:<skill>|<person>" ──► progress = others at Practiced+ in the inner     specialties to share
                                          network (household, Extended family, Close friends)
```

- Matching (careers/mod.rs): a role's score from a career = 45% the O*NET elements it leans on (importance
  above 3), 40% its keywords found among the career's keywords and title, 15% shared interest types; skills
  held in the role's families and the person's interests add to it. Roles need score 0.3 to be suggested;
  with too little to go on, a few starting roles (runner, caregiver, cook, water, grower) are offered.
- Screens: CareerWork.svelte (search, own words, employer, work status, interest pick up to three) and
  WhatTheyBring.svelte (roles with Take up / Set down, Create Goal, Create Task; Roles by setting; skills
  with Add, at Practiced; Share your specialty) on each Household profile and each contact page.
- Report "orientation" (Household group; 24 reports): idleness from age 6 (a setting with no role taken up),
  the nine vital roles with no one in the household (offer to a fitting member, else ask a contact, else
  Create Goal), specialties known by fewer than 1-3 others (Create Goal with the share measure), chores
  for ages 4-5 as encouragement only. Linked from the Social Map and from each panel.
- Goal and Task definitions on the Goals and Tasks screens: a goal is new ground (strategic, finite); a
  task keeps up what is within reach (tactical, a to-do or a rhythm).
- O*NET 30.3 is CC BY 4.0: credited in About › Credits, the report's sources and docs/licensing.md.

## Batch B: the opening window and the "!" buttons (2026-11-24)

```text
readiness lifelines, lots, tasks, goals,      src-tauri/src/attention   attention()  ─► { critical[], caution[] }
drills, careers vital roles, help_log, ──────►  (no new data; reuses         │
emergency state                                  existing figures)            ▼
                                              src/lib/stores/attention.svelte.ts  (asked on unlock, after every
                                              save via api onSaved/noteCall, and once at local midnight; no polling)
                                                   │                          │
                                   AlertButtons.svelte (red ! / yellow ! with counts,     AttentionWindow.svelte
                                   top right of Dashboard and Emergency home)  ──────►    (opening window, both lists)
```

- Critical: a declared emergency not ended; a lifeline under 3 days (water counts inside Food, Water, Shelter);
  expired food, water or medicine; overdue tasks; a vital careers role nobody in the household holds; slipping goals.
- Caution: tasks due within 7 days; lots expiring within 30 days; goal check-ins due; lifelines at 3 to 14 days;
  drills or practice stressors due; trusted contacts (yes or likely) with no help exchanged in 365 days.
- No dismissing or snoozing: a line leaves only when the thing is dealt with.
- The window opens on every unlock, except when the app reopens in Emergency mode, or on first launch (About first).
- `api` in src/lib/api is `rawApi` wrapped by `withSaveHook`: calls whose names look like saves (save, delete, set..., log...,
  take, record, ...) fire `noteCall`, and the store folds several into one refresh. The test helper's mock calls `noteCall` too.

## After the batch B hand-test (2026-11-24)

- **Stale ties count as unsure** (`people/trust.rs`, migration 0034 `person.trust_confirmed_on`). A "yes" or "likely" with no
  confirmation and no help exchanged in 365 days, or someone known only through another contact and never confirmed,
  counts as "unsure" in the network assessment, the calling order, the Social Map, Hunker-Down help (stale ties and "no"
  are not counted) and the opening window. Saving a new rating on a directly entered contact confirms it; "Reconfirmed
  with them" (contact page or opening window) resets the year.
- **Opening window:** water has its own line; Food, Water, Shelter is skipped when water sets its figure. Vital roles
  nobody holds are one line, yellow in ordinary times and red during a declared emergency.
- **One active goal per aim** (migration 0035 `goal.source_key`): `planning::active_same` matches the title (any case) or
  the suggestion's source ("testrun:<action key>"). `planning::underway` gives each active goal's label and credit
  (progress when on pace, else 0). Hunker-Down actions show "Goal underway"; the Readiness report shows "Being addressed"
  and "Goals underway on the lifelines"; Specified resilience gains "Gaps being closed by goals on pace". Supply figures
  never include planned goods. Active goals list newest first, then alphabetically.
- **Stays with:** a minor stays with their parents (one or both), else the nearest kin, else the oldest adult; the
  household can tick the adults per child on Emergency Plans (`household_setting` "stays_with").
- **Calling lists report** (`reports/build3.rs`, 25 reports). **Readiness** is in the sidebar, first under Assessment.
- **The seven liberal arts** are kept whole as the Trivium and Quadrivium subjects of the Arts of Learning (see
  "The order of knowledge" below, which replaced the flat shelves).

## Batch C: shopping trips and medicines (2026-11-24)

- **The stockpile rule (author, 2026-11-24).** Inventory is the stockpile. Everyday supplies are not entered; in an
  emergency they are used first and the stockpile after. Said on Setup, Inventory, About, the Shopping trip and the
  Hunker-Down Test. The household may give a rough "everyday pantry lasts about N days" (`household_setting`
  `pantry_days`), shown beside Hunker-Down results and never counted in a score.
- **Vendors** (`shopping/`, migration 0036): `product.vendor_kind`, the household's `store` list, `product_store`
  (any number per product). `data/reference/vendors.json` lists kinds of vendor with well-known chains as examples
  (offline: the household keeps its own stores current). Product page › "Where to buy it" (`VendorCard.svelte`).
- **Shopping trip** (screen `shopping`, under Supplies): `shopping::list` = readiness gaps to the target rung, then
  restocks from the digest (out, reorder, spare, water, expired), each with a need tier (catalog Maslow tier, else
  by category) and the last price paid. The household types how much it will spend; the split gives each tier a
  percentage. No source publishes percentages, so the default is each tier's share of the list's estimated cost
  (by item count when no prices exist); the ORDER is FEMA/Ready.gov's (water, food, medicine, warmth first). On the
  trip, money a tier does not need goes on to the next (`src/lib/shopping.ts` `allocate`). The household's own
  split is `household_setting` `shop_split`. Finish = one `shopping_trip` row (budget, split) and a lot per item
  tied to it; food, medicine and baby goods without a date are marked incomplete to finish at home. The Shopping
  list report adds trips and spending by month and tier.
- **Medicines** (`medicine/`, screen `medicines`, under People): `med_plan` per person or shared (person NULL), with
  dose, times (morning, noon, evening, bedtime) or as needed, purpose, dates, prescriber, pharmacy, Rx number,
  refills, next refill and notes. Days left = on hand (packages x units per package) / every active plan's daily use
  of that product. Rules: prescription under 7 days critical; 7-30 days or a refill within 7 days caution;
  non-prescription never above caution. Lines go to the opening window (kind "medicine"). The medical report is
  renamed **Medicines and medical safety** and gains each person's medicines, the shared cabinet, the dosing
  schedule, and children's doses.
- **Dosing** (`data/reference/dosing.json`): 13 ingredients with the adult label dose for reference; children's lines
  only from published sources (AAP weight tables for acetaminophen and ibuprofen; WHO for oral rehydration; FDA
  labels; CDC, NIH, Cochrane). Picked by weight first, then age; too young for a table = no dose, at any weight.
  Under 2, the screen says plainly what sources still give when no doctor or pharmacist can be reached, and gives
  nothing where none exists (no scaling of adult doses; Clark's and Young's rules shown as history only).

## The order of knowledge: the Library reorganized (2026-11-24)

- **Branch › Subject › Section.** `data/manuals/manifest.json` `branches` holds the order, each branch with its definition and
  its basis; `scripts/library-order.mjs` writes it and every manual's `topic` ("Productive Knowledge › Agriculture ›
  Soil and compost"). The script refuses to write if a book is unplaced, placed twice, or names an unknown skill family.
  Branches: I. Sacred Theology (above the natural order); II. The Arts of Learning (Trivium, then Literature and
  poetry beside it, then Quadrivium, Languages, Study); III. Theoretical (first philosophy, natural theology, natural
  philosophy); IV. Practical (Ethics; Economics as oikonomia: preparedness, survival, children, relationships,
  accounts; Politics: political philosophy and economy, guilds, law, leadership, war); V. Productive, on Hugh of St
  Victor's seven mechanical arts in the household's order (Agriculture, Hunting and the table, Medicine,
  Fabric-making, Armament, Commerce and navigation, Theatrics).
- **One shelf per book, by its end.** Skill families cross-list it (coverage table unchanged).
- **Evidence notes** (`evidence` on a manual: verdict supported / mixed / none, text, sources with organization and
  country). Read from the bundled manifest at run time (`knowledge::evidence_for`), not stored in the database.
  Sources were checked: DOIs against Crossref, WHO/FAO/EMA/EuroCoppice pages fetched. 22 notes; herbals and old
  midwifery say plainly where they are untested or out of date.
- **55 new books** (332 manuals): soil, seed saving, grafting and pruning, woodland and coppice, livestock and hay,
  veterinary, fishing, salt, brewing and cider, home nursing, midwifery, herbals, spinning/weaving/dyeing, shoes,
  harness, baskets, brooms, wheelwright, masonry, lime, brick, timber framing, roofs, stoves, ice houses, mills and
  windmills, charcoal, candles, seamanship and navigation, bookkeeping, games, Scholastic metaphysics, natural
  theology, De Anima, psychology, and natural history (Comstock, White, Faraday). Darwin was removed at the author's request: evolutionary theory is not part of this library. All Internet Archive scans
  checked open (not lending-only), locked by sha256 in manifest.lock.json.
- **Size:** the manuals folder is about 5.6 GB; the spec's "about 2 GB" was already passed (4.15 GB) before this
  batch. Flagged to the author.
- **Medieval Way** (YouTube) could not be read by the tools; its topics wait on the author's list of video titles.

## Before you begin, and where we live (2026-11-24)

- **Before you begin** (`src-tauri/src/welcome`, `src/lib/screens/BeforeYouBegin.svelte`): five understandings
  ticked before using the app (planning aid, not advice; the stockpile rule; PIN and recovery key; foraging and
  "Photos are never proof of identity"; dosing at one's own risk). Asked after first setup (Setup writes nothing until
  the recovery key is confirmed, so it comes right after, on the open database) and after each MAJOR update: a new
  major version, or a new minor below 1.0 (semver). Saved in `household_setting` "acknowledged" (version, date,
  keys). A newly added understanding is asked too. "Open Emergency mode now" goes straight in and asks again next
  time: never a trap in a crisis.
- **Where we live** (`src-tauri/src/location`): home ZIP (Before you begin, Settings › Where we live) and a temporary
  ZIP on the move (Kits › Vehicles; `household_setting` "current_zip"). Towns in reach works from the temporary ZIP
  when set, else home, and no longer overwrites the home ZIP. `ZipField.svelte` takes a ZIP, or finds it from a town
  and state: `data/reference/places.tsv` (every Census place of any size, 31,830, with land area; built by
  `tools/towns-convert/places.mjs` from the 2024 Gazetteer) → the ZCTA nearest the town's center. A typed ZIP is shown
  back as "Near Bennington, NE": the smallest town whose circle (from its land area, ×1.2) holds the ZIP's point,
  else the town whose edge is nearest; so downtown Omaha is Omaha, not Carter Lake.
- **Terms of Use** (author, 2026-11-24): `welcome::UNDERSTANDINGS` (key, heading, text) is the one list: twelve
  statements under five headings (What Adjuvandum is; Safety; Law; Knowledge and data; My data), all ticked one by
  one in Before you begin, and shown in full in About › Terms of Use (`TermsOfUse.svelte`) with an intro and closing.
  A new key re-asks at the next unlock. To be reviewed by a lawyer before the app is given to others.
- John Dewey removed from the Library at the author's decision (REMOVED in scripts/library-order.mjs). 342 manuals.

## Batch E: new reports and the eighth principle (2026-11-24)

- `reports/build5.rs`, 17 reports (42 in all), two new groups:
  - **80/20: the core 20%** (Readiness, in the binder): the Rule of Threes core (shelter, clothing and fire; water;
    basic first aid; communication and a plan; power and light), each with what is on hand (by subcategory, plus a
    practiced first-aider and the calling plan) and its days covered; then the supporting 80% (every lifeline, food).
    Labeled as guidance, not a statistic; days still counted.
  - **After the emergency** (Readiness): the latest `stress_event` "Emergency:%": dates and stages, the daily
    snapshots as a table, stock used by category (`stock_reduction` used), help log in the window, ties held and
    broken, the review; each "what changes" line becomes a recommendation with Create Goal; earlier ones listed.
  - **The Eight Principles** plus one report per principle (`p_systems` … `p_gametheory`): each a 0-100 score (the
    mean of its parts, `principle_parts`, all from existing figures) AND a description (what it is, what the score
    means, strongest and weakest parts). Weak parts (under 34) become needs with recommendations.
  - **Game theory**: Reciprocity (help log per tie; gratitude), Assurance (people outside the household the plans
    rely on: plan roles, out-of-town contact, authorized pickups; confirmed = effective trust yes/likely), Worst
    cases (maximin over the latest Hunker-Down runs), Focal points (the three meeting points, defaults, practiced
    this year; in the binder), Bargaining position (fallback days, what it lacks, what it brings), Negotiation and
    barter (surplus above the floor with the last price paid, what to seek, the just price, settling a quarrel).
- **Principle 8, Game Theory (Gratitude)**, in About › Principles, in the same narrative, its own principle, ordered
  under Catholic Social Teaching (Rerum Novarum, Quadragesimo Anno; Aquinas II-II q.106, q.77, q.61).
- **Resolving a quarrel**, a Library guide (Matthew 18:15-17; Aquinas II-II q.33; Follett's integration), shelved
  under Practical › Economics › Relationships and communication.

## Batch W: where am I now, and all of North America (2026-11-24)

- **Data** (`tools/na-convert`, from GeoNames CC BY 4.0 and Natural Earth 5.1.2, public domain):
  `na-places.tsv` (29,799 towns of 500+ outside the 50 states and DC, plus small Canadian places from postal
  community names), `na-postal.tsv.gz` (1,048,467 codes: Canada's full six-character codes, Mexico, Central America,
  the Caribbean, Greenland, Bermuda; gzipped 7.5 MB, read through on demand with `flate2`, nothing kept in memory),
  `na-map.json` (131 regions: U.S. states, Canadian provinces, Mexican states, and the other countries; Albers
  equal-area conic 20/60 N, center 40 N 96 W; Douglas-Peucker; 148 KB). Every town and code is placed in its region
  by point-in-polygon at build time, so a click on a state narrows the town search with no code tables.
- **`location::grid`**: U.S. National Grid both ways (test vectors from the proj4js mgrs library, including the
  Washington Monument, 18S UJ 23478 06483), degrees-minutes-seconds, and coordinates as typed (decimal, DMS, with or
  without hemisphere letters; an unsigned longitude in North America is west).
- **`location::here`**: `locate` (grid, coordinates, postal code in every country that has it, or "Town, Region"),
  `find_towns` (Census places + North America, biggest first, by region), `nearest_town` ("2.3 miles northwest of
  Bennington"), the current location (`household_setting` "current_location", replacing the temporary ZIP), home as
  any North American postal code, `where_now` (nearest town, postal code, three coordinate forms, legs to home and
  each meeting point read from its text), walking pace and `on_foot` reach.
- **Walking pace**: FM 21-18 (1 June 1990), Figure 3-1 and ¶4-20: foot troops 4 km/h on roads, 20-32 km a day, an
  8-hour march day; halts 15 minutes after the first 45, then 10 each hour. A household = the low end, 20 km (12.4 mi)
  a day; a child under 10 or someone in care = half (the app's estimate, said so).
- **Towns in reach** now covers all North America (GeoNames towns of 2,500+) from any point (`in_reach_from`);
  kilometers beside miles outside the U.S.
- **Screens**: "Where am I now" panel (`WhereAmI.svelte`, store `where.svelte.ts`) from the sidebar on every screen
  (Emergency mode too), the command palette, Emergency home and Bug Out; `NaMap.svelte` (click = a point and its
  region; the same choice in a menu for the keyboard and Narrator; markers for home, here and towns). Vehicles works
  from the current place. ZIP fields take Canadian codes; a non-U.S. town gets its postal code when picked.
- **Credits** (About): Census, GeoNames, Natural Earth, mgrs, Army manuals, Health Canada, NASEM, iNaturalist,
  Internet Archive and Project Gutenberg, Corpus Thomisticum, flate2.
- **W hand-test fixes (2026-11-24):** Towns in reach skips towns closer than a tenth of the reach (0.5 to 5 miles), not
  a fixed 5 miles, so a day's walk finds the towns next door; it never lists the town the start is in, and says it
  (`Reach.near`, "Starting point: In Council Bluffs, ..."). The map zooms (wheel about the pointer, buttons, the menu
  zooms to the place chosen) and pans (drag; a press that doesn't move is a click), with labels from 3x; drawn finer
  (tolerance 0.15, 467 KB) so it holds up at 8x or more; strokes and markers keep their size on screen.
- **Towns in reach on the map (2026-11-24):** Where am I now works out a day's walk, three days' walk and the reach of
  the best-mpg vehicle when it opens, and marks each town once, in the nearest band: blue circle (a day), green square
  (three days), grey diamond (by car, with a link to that vehicle on Kits › Vehicles). Shapes as well as colors.

## Batch F: longevity (2026-11-24)

- **The Adjuvandum Longevity Standard** (`data/reference/longevity.json`): five parts rated 1-5 with written levels:
  dependency 25%, shelf life 20%, service life 20%, repairability 20%, maintenance 15% (the author's weights; no
  standard weights these five; precedents cited: France's repairability index, equal 20% across its five criteria;
  EN 45554; ISO 15686). Score = Σ weight × (rating − 1) × 25 ÷ Σ weights of the parts that apply. A consumable rates
  shelf life and dependency only.
- **`src-tauri/src/longevity`**: defaults by category and subcategory (all 9 categories), then FoodKeeper for food
  shelf life (`tools/foodkeeper-convert` → `foodkeeper.tsv`, 661 foods, unopened days in pantry, fridge, freezer, by
  the product's storage type; matching by the food's name or keywords, the form (canned, dried, frozen...) deciding,
  shelf-stable never matched to fresh produce or meat, the product's last word breaking ties; no match keeps the
  estimate), dependency from storage (refrigerated or frozen = 1) or power source, materials as whole-word lists
  (cast iron, nonstick, wool, cotton, hand-crank...), clothing's warm-when-wet note, and the household's own ratings in
  `attributes.longevity`, which always win. Swaps: the same purpose from high tech to low (17 spectra).
- **Screens**: LongevityCard on each product (ratings with their source, Save my ratings, Go back to the defaults, the
  spectrum, the standard in a fold); Inventory has a Longevity column and Sort by longevity.
- **Report**: Longevity and maintenance adds Longevity by subcategory, Weakest items to upgrade (durable items under
  40, each with a lower-tech backup as Create Goal), and the standard.
- **Hunker-Down**: scenarios of 90 days or more list critical durable items whose service life ends before the last
  day, with a lower-tech backup, as weaknesses. Day counts unchanged.

## Phase 9, stage 1: the Community layer (2026-11-25)

Households help one another with no server and no network. The Table is designed in `docs/features/exchange-table.md`.

```text
src-tauri/src/community/
  identity.rs   seed (32 random bytes, in the encrypted database)
                  └─ HKDF ─┬─ Ed25519 key: signs cards and packages
                           └─ X25519 key:  opens packages sealed to us
                household ID (XXXX-XXXX-XXXX) and six words (EFF short list) from the public keys
                household card (name + public keys, self-signed); household key file (seed sealed with the recovery key)
  decide.rs     who must agree: both spouses; one if the other is dead or missing; else next in succession
  peers.rs      pairing (their card + their six words, typed); Community / Cooperation; trust (365 days);
                still close? (182 days, cooperations); revoke (any one decider); stale 30 / removed 90 days
  share.rs      what goes out, by category and level (below)
  seal.rs       the package: X25519 + HKDF → XChaCha20-Poly1305, signed with Ed25519, numbered
  courier.rs    USB stick or SD card: "Adjuvandum courier\To <them> from <us>.adjx", one per household
  ledger.rs     aid ledger: gift, loan (return date), help, practice; both sides see; only the writer edits
migration 0038  community_self, community_peer, community_share(_contact), community_peer_person,
                community_received, aid_entry; person.missing_since
```

**What is shared** (nothing until the deciders turn it on for one household):

| Category | Community | Cooperation |
|---|---|---|
| coverage | days per FEMA lifeline | same |
| offers / needs | category-level lists | same |
| skills | counts by skill | with names |
| employability | named: careers, roles, what they teach (each person may opt out) | same |
| town | never | town only |
| contacts | ticked one by one | same |
| ledger | entries between the two | same |

Exact items, quantities and storage places are never shared; `community::tests` checks it.

**A package is refused when** it is for another household (left on the stick), from a household not paired
or revoked, altered (signature or seal fails), or an old copy (its number is not newer than the last one).

**Hooks elsewhere:** a gift on the Giving screen to someone linked to a paired household also goes into the
ledger (`rhythm::giving::log_help_for`); the "!" lists add reconfirm trust, still close?, exchange again, and
overdue loans (`attention`); the Household screen marks someone Missing.

**Test mode:** `npm run app` (first household), then `npm run app:second` (a second window with its own
data in `%LOCALAPPDATA%\Adjuvandum-second`). Save each card to a folder, pair both ways, and use that folder
as the courier stick.

The Open dialog is now allowed (`capabilities/default.json`), for choosing cards, packages, key files and
the courier stick. Nothing reaches any network.

### Simple mode (2026-11-25)

Community opens on **Start here** (`CommunityStart.svelte`) with three big buttons:

- **Meet a new household** (`community_meet`, `community_meet_finish`): the app finds the USB stick by itself
  (`courier::removable_drives`, Windows GetDriveTypeW), puts our card on it (`Adjuvandum courier\cards\`) and
  in the sharing folder, and looks for theirs. One instruction per screen: hand the stick over, say your words,
  type theirs, choose what to share (the basics come ticked: coverage, have extra, lack, ledger), both agree.
- **Swap news** (`community_swap` → `courier::swap`): receive, then send, in the Community Sharing folder and on
  the stick. The same package goes to both, so it is news once. Order does not matter.
- **Record help**: plain verbs (we gave, lent, received, borrowed, helped, practiced together); a gift or loan
  may be chosen from the inventory (`aid_entry.product_id`, migration 0039). The item shows **On loan** on its
  Inventory page (`OnLoanCard.svelte`, `ledger::loans_for`); the borrower presses **Arrived** (`arrived_on`, sent
  back as `Share.acks`).

**Community Sharing folder:** `Documents\Adjuvandum Community` by default (setting `community_folder`), the one
place every way of exchange feeds and draws from. Bluetooth (preferred) and QR will use it too.
The pairing word "yo-yo" is shown as "yoyo" so every word is one unbroken word.

**Out of our hands, out of the count** (the author, 2026-11-25). A gift chosen from the inventory in the
aid ledger leaves stock for good (reason *donated*). A loan leaves stock with the new reason *lent*
(migration 0040 rebuilds `stock_reduction` to allow it and adds `aid_id`); marking it returned undoes those
rows, so the stock comes back into the very lots it left, with their dates. Removing a mistaken entry puts
back whatever it took. Neither counts as use, so burn rates stay true. The Inventory list shows
"On loan: 1 to Test Family"; the item's page shows the loan, its due date and whether it arrived.
Start here numbers its steps 1 Meet, 2 Swap news, 3 Record help, and points households already met to 2.

### QR codes (2026-11-25): a backup to Bluetooth and the stick

`src/lib/qr.ts` splits text into a loop of codes (`ADJQ1|kind|set|i|n|piece`, 600 characters each) and an
`Assembler` puts them back in any order. `QrShow.svelte` draws codes offline (node-qrcode) and turns the loop
twice a second, except in Emergency mode or with reduced motion (Next/Previous then). `QrScan.svelte` reads
them with the webcam (jsQR, about five frames a second; the camera is on only while it is open).
Meeting: "Use QR codes" shows our card and reads theirs (`community_card_in` checks it and keeps it in the
Community Sharing folder, then the words step goes on as usual). Swap news: "No stick? Swap news by QR codes"
shows our sealed package for the chosen household (`community_package_text`) and reads theirs
(`community_accept_text`). This household › "Print our card" prints the code, name and ID; never the six words.

### The Inventory view (2026-11-25)

The list folds into **Perishable** (a dated lot on hand, or category 1 Food and Water or 2 Medicine; undated food
and medicine say "Add a date") and **Non-perishable**, each split by the nine categories. Non-perishables carry
the household's own tick, **Used up** or **Kept and reused** (`product.keep_kind`, migration 0041; set on the
item's page, `KeepKindCard.svelte`), shown and sortable as Kind. Every column heading sorts: names A to Z,
numbers greatest first, dates soonest first; a second click reverses; blanks stay at the bottom
(`aria-sort` on each heading). The old "Sort by" list is gone; Longevity sorts from its heading.

### Village and Fellowship (2026-11-25)

The author's names: the wider circle of paired households is the **Village**, the close circle the
**Fellowship** (Old European words in place of "community" and "cooperation"). Two menu items under
Relationships: **Village** (screen id `community`: Start here, This household, Paired households, Courier
stick, Aid ledger) and **Fellowship** (`fellowship`, `Fellowship.svelte`: the fellowship households, the
twice-yearly "still close?", moving back to the village, and "Invite from the village" with the advice and
both agreeing). Both use `PeerCard.svelte` for one household. Stored values are unchanged
(`community` = village, `cooperation` = fellowship), so nothing already exchanged breaks.

### The Table (2026-11-29): an exchange window between two households

Specified in `docs/features/exchange-table.md` (decisions of 2026-11-29 in its §12). Live only, each household
on its own computer; the stick and QR codes keep the snapshot swap under "Other ways".

```text
Start here › 2, Go to the Table ─► table_open (paired only: exchange::can_open)
   ├─ opens the "table" window: index.html?window=table → main.ts mounts TableWindow.svelte
   └─ nearby::start(Mode::Table) finds that household (UDP beacon, lower ID connects, TCP)
seated ─► courier package both ways (news), then each side's prepared lists (Msg::Lists)
live   ─► table.rs messages, each sealed and signed: Put / Take / Answer / Say / Propose / Counter /
          Decline / Accept / Handed / Cancel / Bye; TableView::apply runs the same on both computers
agreed ─► digest of the record (lines by giver's household ID) → the six-digit number on both screens;
          exchange::save_agreed keeps the frozen record and their signed acceptance (migration 0045)
handed ─► exchange::hand_over: stock leaves, aid_entry written with the line's own id; the other
          side writes the same entry (ledger::add_theirs), so both ledgers match
close  ─► Seal and part closes the window; RunEvent WindowEvent Destroyed("table") → close_table
```

- **What crosses:** only what is laid on the table (words, kind, number, date, what the receiver should know).
  Inventory ids, on-hand counts, locations and the floor reason stay home (`table::Private`).
  `nearby::tests::two_live_exchanges_a_loan_and_a_gift_leave_matching_ledgers` opens every sealed message
  that crossed and checks.
- **Who may say yes:** one head for what either household prepared; a big item (not prepared, or a loan longer
  than 30 days) needs every head (`table::approve`, `table::is_big`).
- **Locks** (`exchange::place`): prescription medicines, carrot-family and dangerous plants never; firearms and
  ammunition hidden until both heads allow them (setting `table_firearms`, Settings › Firearms at the Table).
- **Floor:** giving below the 3-month floor or into the 10% reserve returns a warning; with a reason it goes
  ahead, and the reason is kept on the line and in the change log.
- **Impact preview** (`exchange::preview`): Test Run for the scenario last run (else the household's first),
  before, and after our lines are taken from stock inside a savepoint that is rolled back.
- **Records:** Village › Exchanges (`ExchangeRecords.svelte`): hand over later, Arrived, "Add to our
  inventory?" (location chosen at home), cancel with a reason, after-action note, history.
- **Reminders** (`attention`): a loan due back within a week, on both sides; work or a lesson agreed at the
  Table within a week or past.
- **Emergency mode:** the window becomes a text screen, the same regions stacked, actions by number; it
  follows the main window through the `emergency-mode` event.
