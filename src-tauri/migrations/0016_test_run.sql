-- Phase 6: Test Run (spec, "Scenario library for Test Run", "Test Run SWOT").
--
--   test_run      a saved snapshot of one run: the scenario, the chosen
--                 duration, and the whole result (timeline, failures in order,
--                 best/likely/worst range, assumptions, SWOT and suggested
--                 actions) as JSON, so later runs show whether the buffer grew.
--                 Nothing in inventory changes when a run is made.
--   after_action  after-action review for a Test Run, a drill or a real event:
--                 what happened, why, what changes (spec, Systems-thinking
--                 review: "Learning").
--
-- The household's own order of the scenario picker is a household_setting
-- ('scenario_order', a JSON list of ids).

CREATE TABLE test_run (
  id              TEXT PRIMARY KEY,
  scenario        TEXT NOT NULL,              -- an id from data/reference/scenarios.json
  duration        TEXT NOT NULL CHECK (duration IN ('short', 'likely', 'long')),
  duration_days   INTEGER NOT NULL CHECK (duration_days > 0),
  run_on          TEXT NOT NULL,              -- the day the run was made
  first_failure   REAL,                       -- likely case; NULL when everything outlasts the run
  result          TEXT NOT NULL,              -- JSON (testrun::RunResult)
  approved        TEXT NOT NULL DEFAULT '[]', -- JSON list of action keys made into goals
  created_at      TEXT NOT NULL,
  modified_at     TEXT NOT NULL,
  deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX test_run_by_scenario ON test_run(scenario, run_on);

CREATE TABLE after_action (
  id             TEXT PRIMARY KEY,
  run_id         TEXT REFERENCES test_run(id),
  kind           TEXT NOT NULL CHECK (kind IN ('test_run', 'drill', 'real_event')),
  on_date        TEXT NOT NULL,
  what_happened  TEXT NOT NULL,
  why            TEXT,
  what_changes   TEXT,
  created_at     TEXT NOT NULL,
  modified_at    TEXT NOT NULL,
  deleted        INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX after_action_by_run ON after_action(run_id);
