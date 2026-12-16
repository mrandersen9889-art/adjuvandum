-- Phase 4: Knowledge.
--
--   guide          the Reference Library: step-by-step guides, quick cards,
--                  public-domain manuals (bundled with the app), household
--                  documents (PDFs, owner's manuals, family recipes) and notes.
--                  Seed guides come from data/reference/guides.json and are
--                  re-synced on unlock; household ones are the household's own.
--   guide_file     a household document's bytes. Kept inside the encrypted
--                  database, so a PDF never sits unencrypted on disk.
--   forage_find    a plant or mushroom found in the wild. The mushroom
--                  identification checklist is enforced HERE, by the schema,
--                  as well as by the backend and the screen: a fungus row
--                  cannot exist unless every step is checked.
--   photo          the household's own dated, located photos. (The built-in
--                  photo library ships as files with the app; see
--                  data/photos/README.md.)
--   practice_log   hands-on practice of a skill, with the guide's checklist
--                  and an optional sign-off by someone at "Can teach".
--   knowledge_fts  the full-text search index (SQLite FTS5) over the catalog,
--                  guides and finds. It is rebuilt from those tables, never
--                  edited by hand.
--
-- The link table is rebuilt so guides, finds, photos, practice logs, skills,
-- tasks and goals can be linked like everything else (spec: "Linking inside
-- the app"). SQLite cannot change a CHECK constraint in place.

CREATE TABLE link_new (
  id          TEXT PRIMARY KEY,
  from_type   TEXT NOT NULL CHECK (from_type IN ('catalog_item', 'product', 'location', 'person', 'stress_event',
                                                 'guide', 'forage_find', 'photo', 'practice_log', 'skill', 'task', 'goal')),
  from_id     TEXT NOT NULL,
  link_type   TEXT NOT NULL CHECK (link_type IN ('needs', 'substitute_for', 'works_with', 'look_alike_of',
                                                 'teaches', 'source', 'stored_at', 'part_of', 'led_to')),
  to_type     TEXT NOT NULL CHECK (to_type IN ('catalog_item', 'product', 'location', 'person', 'stress_event',
                                               'guide', 'forage_find', 'photo', 'practice_log', 'skill', 'task', 'goal')),
  to_id       TEXT NOT NULL,
  origin      TEXT NOT NULL DEFAULT 'household' CHECK (origin IN ('household', 'seed')),
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (NOT (from_type = to_type AND from_id = to_id)),
  UNIQUE (from_type, from_id, link_type, to_type, to_id)
);
INSERT INTO link_new SELECT id, from_type, from_id, link_type, to_type, to_id, origin, notes, created_at, modified_at, deleted FROM link;
DROP TABLE link;
ALTER TABLE link_new RENAME TO link;
CREATE INDEX link_by_to ON link(to_type, to_id);

-- ------------------------------------------------------------------- guides
CREATE TABLE guide (
  id                 TEXT PRIMARY KEY,
  kind               TEXT NOT NULL CHECK (kind IN ('guide', 'quick_card', 'manual', 'document', 'recipe', 'note')),
  title              TEXT NOT NULL,
  summary            TEXT,
  body               TEXT,                         -- plain text; blank lines separate paragraphs
  steps              TEXT NOT NULL DEFAULT '[]',   -- JSON array of step strings
  practice_checklist TEXT NOT NULL DEFAULT '[]',   -- JSON array: what to do hands-on before a sign-off
  skill_name         TEXT,                         -- the skill this guide teaches (library spelling), if any
  source             TEXT,                         -- who wrote what it's based on (required for seed guides)
  source_url         TEXT,
  license            TEXT,                         -- for bundled manuals: "Public domain (U.S. government work)"
  resource_path      TEXT,                         -- bundled manual file, relative to the app's manuals folder
  origin             TEXT NOT NULL DEFAULT 'household' CHECK (origin IN ('household', 'seed')),
  file_name          TEXT,                         -- household document: original file name
  file_mime          TEXT,
  file_size          INTEGER,
  created_at         TEXT NOT NULL,
  modified_at        TEXT NOT NULL,
  deleted            INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (origin = 'household' OR source IS NOT NULL)
);
CREATE INDEX guide_by_kind ON guide(kind, deleted);

CREATE TABLE guide_file (
  guide_id TEXT PRIMARY KEY REFERENCES guide(id),
  bytes    BLOB NOT NULL
);

-- -------------------------------------------------------------------- finds
CREATE TABLE forage_find (
  id                  TEXT PRIMARY KEY,
  catalog_item_id     TEXT REFERENCES catalog_item(id),   -- NULL = not identified
  kind                TEXT NOT NULL CHECK (kind IN ('plant', 'fungus')),
  found_on            TEXT NOT NULL,
  place               TEXT,
  location_id         TEXT REFERENCES location(id),
  person_id           TEXT REFERENCES person(id),
  harvested           INTEGER NOT NULL DEFAULT 0 CHECK (harvested IN (0, 1)),
  amount              TEXT,
  notes               TEXT,
  look_alike_seen     INTEGER NOT NULL DEFAULT 0 CHECK (look_alike_seen IN (0, 1)),
  spore_print_color   TEXT,
  check_spore_print   INTEGER NOT NULL DEFAULT 0 CHECK (check_spore_print IN (0, 1)),
  check_base_cup      INTEGER NOT NULL DEFAULT 0 CHECK (check_base_cup IN (0, 1)),
  check_cross_section INTEGER NOT NULL DEFAULT 0 CHECK (check_cross_section IN (0, 1)),
  check_habitat       INTEGER NOT NULL DEFAULT 0 CHECK (check_habitat IN (0, 1)),
  created_at          TEXT NOT NULL,
  modified_at         TEXT NOT NULL,
  deleted             INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  -- Safety gate (never weakened): no mushroom find without the full checklist.
  CHECK (kind <> 'fungus' OR (check_spore_print = 1 AND check_base_cup = 1 AND check_cross_section = 1
                              AND check_habitat = 1 AND spore_print_color IS NOT NULL AND trim(spore_print_color) <> '')),
  -- An unidentified find is never harvested.
  CHECK (catalog_item_id IS NOT NULL OR harvested = 0)
);

-- ------------------------------------------------------------------- photos
CREATE TABLE photo (
  id              TEXT PRIMARY KEY,
  catalog_item_id TEXT REFERENCES catalog_item(id),
  find_id         TEXT REFERENCES forage_find(id),
  caption         TEXT,
  part            TEXT,               -- whole plant, leaf or cap, flower, underside, harvested part
  taken_on        TEXT,
  place           TEXT,
  taken_by        TEXT,
  mime            TEXT NOT NULL,
  bytes           BLOB NOT NULL,
  created_at      TEXT NOT NULL,
  modified_at     TEXT NOT NULL,
  deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX photo_by_item ON photo(catalog_item_id);

-- ------------------------------------------------------------- practice log
CREATE TABLE practice_log (
  id            TEXT PRIMARY KEY,
  person_id     TEXT NOT NULL REFERENCES person(id),
  skill_id      TEXT NOT NULL REFERENCES skill(id),
  guide_id      TEXT REFERENCES guide(id),
  practiced_on  TEXT NOT NULL,
  minutes       INTEGER CHECK (minutes IS NULL OR minutes >= 0),
  steps_done    TEXT NOT NULL DEFAULT '[]',   -- JSON array of checklist steps done
  notes         TEXT,
  signed_off_by TEXT REFERENCES person(id),
  signed_off_at TEXT,
  level_before  INTEGER,
  level_after   INTEGER,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (signed_off_by IS NULL OR signed_off_by <> person_id)
);
CREATE INDEX practice_by_person ON practice_log(person_id, skill_id);

-- ------------------------------------------------------------ search index
CREATE VIRTUAL TABLE knowledge_fts USING fts5(
  kind UNINDEXED, ref_id UNINDEXED, title, body,
  tokenize = 'porter unicode61 remove_diacritics 2'
);
