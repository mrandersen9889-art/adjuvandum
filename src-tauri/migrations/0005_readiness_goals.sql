-- Phase 2: readiness and goals.
--
-- Readiness itself (days of supply, lifelines, the milestone ladder) is
-- computed from inventory and profiles every time; nothing here stores a
-- score. These tables hold what the household decides and records:
--   household_setting   purpose statement, target rung
--   goal                goals with target dates, pacing and resources
--   skill, person_skill four skill levels per person
--   certification       with expiry reminders
--   pathway             independent ways each need is met (beyond stock on hand)
--   dependency          the outside-dependencies map, with backups
-- All rows are sync-ready (id, created_at, modified_at, deleted).

-- ---------------------------------------------------------------- settings
CREATE TABLE household_setting (
  key         TEXT PRIMARY KEY,           -- 'purpose', 'target_rung_days'
  value       TEXT NOT NULL,
  modified_at TEXT NOT NULL
);

-- ------------------------------------------------------------------- goals
-- Every goal has a target date and resources. Resources are not only money
-- (spec, "Resources, not only money"): resources is a JSON list of
-- {"resource": "money"|"labor"|"learning"|"materials"|"land"|"fuel"|"goodwill",
--  "amount": number, "unit": text}, the total the goal needs. The app spreads
-- what remains across the months left.
CREATE TABLE goal (
  id           TEXT PRIMARY KEY,
  title        TEXT NOT NULL,
  kind         TEXT NOT NULL DEFAULT 'other' CHECK (kind IN ('stock', 'skill', 'pathway', 'dependency', 'learning', 'certification', 'other')),
  lifeline     TEXT,                       -- a lifeline id from data/reference/lifelines.json
  maslow_tier  INTEGER NOT NULL DEFAULT 1 CHECK (maslow_tier BETWEEN 1 AND 5),
  rung_days    INTEGER,                    -- the milestone this goal serves (3, 14, 90, 365, 1825)
  person_id    TEXT REFERENCES person(id), -- for skill and learning goals
  start_date   TEXT NOT NULL,
  target_date  TEXT NOT NULL,
  progress_pct REAL NOT NULL DEFAULT 0 CHECK (progress_pct BETWEEN 0 AND 100),
  plan_tag     TEXT NOT NULL DEFAULT 'staple' CHECK (plan_tag IN ('staple', 'experiment')),
  resources    TEXT NOT NULL DEFAULT '[]',
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'done', 'dropped')),
  done_on      TEXT,
  notes        TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ------------------------------------------------------------------ skills
CREATE TABLE skill (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL COLLATE NOCASE UNIQUE,
  maslow_tier INTEGER NOT NULL DEFAULT 4 CHECK (maslow_tier BETWEEN 1 AND 5),
  need        TEXT CHECK (need IN ('water', 'heat', 'light', 'food', 'medicine', 'communication')),  -- a pathway it provides
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- Levels: 1 Aware, 2 Practiced, 3 Proficient, 4 Can teach.
CREATE TABLE person_skill (
  id            TEXT PRIMARY KEY,
  person_id     TEXT NOT NULL REFERENCES person(id),
  skill_id      TEXT NOT NULL REFERENCES skill(id),
  level         INTEGER NOT NULL CHECK (level BETWEEN 1 AND 4),
  last_practiced TEXT,
  notes         TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (person_id, skill_id)
);

CREATE TABLE certification (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  kind        TEXT NOT NULL CHECK (kind IN ('first_aid', 'cpr', 'stop_the_bleed', 'ham', 'gmrs', 'firearm_safety',
                                            'hunter_education', 'concealed_carry', 'trade', 'other')),
  name        TEXT NOT NULL,
  issued_on   TEXT,
  expires_on  TEXT,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ---------------------------------------------------------------- pathways
-- Independent ways a need is met. Stock on hand is found from inventory
-- automatically; these rows add the rest: a garden or well (produced), a
-- skill, a neighbor or parish (community), and the grid.
CREATE TABLE pathway (
  id          TEXT PRIMARY KEY,
  need        TEXT NOT NULL CHECK (need IN ('water', 'heat', 'light', 'food', 'medicine', 'communication')),
  kind        TEXT NOT NULL CHECK (kind IN ('stored', 'produced', 'skill', 'community', 'grid')),
  name        TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ------------------------------------------------------ outside dependencies
-- Removing a dependency is progress (via negativa): removed_on keeps it on
-- the record instead of deleting it.
CREATE TABLE dependency (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  risk        TEXT NOT NULL DEFAULT 'unknown' CHECK (risk IN ('low', 'medium', 'high', 'unknown')),
  backup      TEXT,
  removed_on  TEXT,
  notes       TEXT,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- The spec's starting list. Fixed ids so every device agrees.
INSERT INTO dependency (id, name, sort, created_at, modified_at) VALUES
  ('de000000-0000-4000-8000-000000000001', 'Grid power', 1, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000002', 'Pharmacy', 2, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000003', 'Groceries', 3, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000004', 'Fuel delivery', 4, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000005', 'Internet', 5, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000006', 'Employer', 6, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('de000000-0000-4000-8000-000000000007', 'Neighbors', 7, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z');
