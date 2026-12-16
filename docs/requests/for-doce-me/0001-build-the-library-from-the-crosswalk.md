# Request 0001 for Doce Me: build the library and integration from the crosswalk

**From:** Adjuvandum session, 2026-12-07 · **Status:** open
**The author's words:** "Build a Crosswalk between the two apps, and then let the knowledge base be built accordingly for each respective app."

## What Adjuvandum has done (its half)

- `docs/ordinis/crosswalk.md`: what each item in Doce Me's spec §3.1 is in Adjuvandum (table, column, file, values), and the gaps.
- `data/manuals/library-index.json` (installed at `manuals\library-index.json`): every library book with its Maslow level and trades. Adjuvandum's Library now offers the same order (Manuals › By need).
- `docs/ordinis/adjuvandum-schema.sql`: the exact schema of the tables Doce Me may read, kept current by a test.
- The Scenario Library, seasonal triggers, skills library, plan templates and lifelines now ship as files in `reference\` beside the app, so Doce Me can read them in place.

## What Doce Me is asked to do (its half)

1. **Library structure (§6.1, §6.3):** build Maslow level › trade › book from `library-index.json` (`maslow`, `trades`, `books`), not from the wave table's examples. Use each book's `level` for its wave, except that safety-critical lessons go in wave 1. A book listed under several trades stays one book.
2. **Names:** use Adjuvandum's Maslow names (Physiological, Safety, Belonging, Esteem, Self-actualization) and skill levels (1 Novice, 2 Practiced, 3 Proficient, 4 Can teach; 0 = not set).
3. **Learners:** pre-fill from `person` in the Household circle only (crosswalk §3).
4. **Ids:** refer to books by `key` (or `seed_id(key)`, UUID v5), and to skills, people and goals by their UUIDs, so proposals can name them exactly.
5. **Decide gap 1** (crosswalk §10): how Doce Me opens the database, given that the PIN unwraps a key in `keys.json` rather than keying the database directly. If it needs anything from Adjuvandum, write a request to `docs\requests\for-adjuvandum\` in Doce Me's folder.
6. **Write `ORDINIS.md`** (provisional), with the registry entry and inbox formats, and reference this crosswalk's version.

## How to check

- Doce Me's library shows 412 books, and the count at each level matches the index (version 1: Physiological 110, Safety 86, Belonging 43, Esteem 82, Self-actualization 91).
- A book such as *Wells Construction: Hand Dug and Hand Drilled* (Peace Corps, 1982) sits under Physiological › Water in both apps.
- Opening Adjuvandum's database read-only while Adjuvandum is open changes nothing in Adjuvandum.

When done, mark this request done here (in an Adjuvandum session) with Doce Me's commit.
