-- Phase 8, step 3: snapshots for trends (spec, Reports: "a small summary
-- snapshot is saved each month; reports show a trend line and 'since last
-- month' changes"). During a declared emergency one is also kept each day, for
-- the recovery trajectory (Network report 6: how deep readiness dropped and how
-- fast it came back).
--
--   kind 'monthly'  one per calendar month, taken the first time the app is
--                   opened that month
--   kind 'daily'    one per day while an emergency is in progress
--   data            JSON: days of food (normal and reduced rations), water,
--                   each lifeline, containers on hand per category, goals
CREATE TABLE snapshot (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL CHECK (kind IN ('monthly', 'daily')),
  taken_on    TEXT NOT NULL,                 -- the household's local date
  data        TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  UNIQUE (kind, taken_on)
);
CREATE INDEX snapshot_by_kind ON snapshot(kind, taken_on);
