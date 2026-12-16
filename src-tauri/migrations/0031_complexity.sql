-- Batch H (2026-11-23): Complexity Science at the household level.
--   household_system  P1, "What depends on what": each household system (fridge,
--                     furnace, phone charging...) and what it needs to run. needs is
--                     JSON [{"kind": "power"|"water"|"fuel"|"internet"|"cell"|"person"|"system",
--                     "ref": person id or system id, else null}]; backups is JSON
--                     [{"covers": a need kind, "productId": inventory product or null,
--                     "note": text or null}]. Cascades are worked out, never stored.
--   hazard_trigger    P2, local hazard thresholds: the hazard, what to watch, the line,
--                     what we do before it, and an optional plan. Starters have blank lines.
--   cynefin           P3, optional on reviews: clear, complicated, complex or chaotic.
-- All rows are sync-ready (id, created_at, modified_at, deleted).

CREATE TABLE household_system (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  needs       TEXT NOT NULL DEFAULT '[]',
  backups     TEXT NOT NULL DEFAULT '[]',
  vital       INTEGER NOT NULL DEFAULT 0 CHECK (vital IN (0, 1)),
  notes       TEXT,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- The starter list. Fixed ids so every device agrees. Edit or remove freely.
INSERT INTO household_system (id, name, needs, vital, sort, created_at, modified_at) VALUES
  ('h5000000-0000-4000-8000-000000000001', 'Refrigerator and freezer', '[{"kind":"power","ref":null}]', 1, 1, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000002', 'Furnace', '[{"kind":"power","ref":null},{"kind":"fuel","ref":null}]', 1, 2, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000003', 'Water heater', '[{"kind":"fuel","ref":null},{"kind":"water","ref":null}]', 0, 3, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000004', 'Running water (city)', '[{"kind":"water","ref":null}]', 1, 4, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000005', 'Well pump', '[{"kind":"power","ref":null}]', 0, 5, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000006', 'Sump pump', '[{"kind":"power","ref":null}]', 0, 6, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000007', 'Stove and oven', '[{"kind":"fuel","ref":null}]', 0, 7, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000008', 'Medical devices (CPAP, oxygen)', '[{"kind":"power","ref":null}]', 1, 8, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000009', 'Phone charging', '[{"kind":"power","ref":null}]', 0, 9, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000010', 'Cell phones', '[{"kind":"cell","ref":null},{"kind":"system","ref":"h5000000-0000-4000-8000-000000000009"}]', 1, 10, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000011', 'Internet and Wi-Fi', '[{"kind":"power","ref":null},{"kind":"internet","ref":null}]', 0, 11, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h5000000-0000-4000-8000-000000000012', 'Garage door opener', '[{"kind":"power","ref":null}]', 0, 12, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z');

CREATE TABLE hazard_trigger (
  id          TEXT PRIMARY KEY,
  hazard      TEXT NOT NULL,
  watch       TEXT,
  line        TEXT,
  action      TEXT,
  plan_id     TEXT REFERENCES emergency_plan(id),
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- Starters: what to watch is filled in; the line and the action are the household's to set.
INSERT INTO hazard_trigger (id, hazard, watch, sort, created_at, modified_at) VALUES
  ('h7000000-0000-4000-8000-000000000001', 'Flooding', 'The river gauge nearest home (National Weather Service, water.noaa.gov)', 1, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h7000000-0000-4000-8000-000000000002', 'High wind', 'National Weather Service wind advisories and warnings', 2, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h7000000-0000-4000-8000-000000000003', 'Extreme heat', 'The heat index in the National Weather Service forecast', 3, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h7000000-0000-4000-8000-000000000004', 'Extreme cold', 'The wind chill in the National Weather Service forecast', 4, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z'),
  ('h7000000-0000-4000-8000-000000000005', 'Poor air quality', 'The Air Quality Index (AirNow)', 5, '2026-11-23T00:00:00Z', '2026-11-23T00:00:00Z');

ALTER TABLE stress_event ADD COLUMN cynefin TEXT CHECK (cynefin IN ('clear', 'complicated', 'complex', 'chaotic'));
ALTER TABLE after_action ADD COLUMN cynefin TEXT CHECK (cynefin IN ('clear', 'complicated', 'complex', 'chaotic'));
ALTER TABLE drill_log ADD COLUMN cynefin TEXT CHECK (cynefin IN ('clear', 'complicated', 'complex', 'chaotic'));
