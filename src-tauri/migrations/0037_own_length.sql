-- rebuild: foreign keys off
-- Batch G (2026-11-25): a Hunker-Down Test may run for the household's own
-- length (1 to 730 days) as well as the scenario's three presets. A saved run
-- keeps that length as its number of days ('45').
--
-- SQLite cannot change a CHECK in place, so the table is rebuilt with the same
-- rows, the way SQLite documents it: foreign keys are off while it runs (the
-- mark on the first line; see db::migrate), legacy_alter_table keeps the
-- rename from rewriting after_action's link, and every link is checked
-- before the change is kept.

PRAGMA legacy_alter_table = ON;
ALTER TABLE test_run RENAME TO test_run_old;
DROP INDEX test_run_by_scenario;

CREATE TABLE test_run (
  id              TEXT PRIMARY KEY,
  scenario        TEXT NOT NULL,              -- an id from data/reference/scenarios.json
  duration        TEXT NOT NULL CHECK (
                    duration IN ('short', 'likely', 'long')
                    OR (duration GLOB '[1-9]*' AND duration NOT GLOB '*[^0-9]*' AND CAST(duration AS INTEGER) BETWEEN 1 AND 730)
                  ),
  duration_days   INTEGER NOT NULL CHECK (duration_days > 0),
  run_on          TEXT NOT NULL,              -- the day the run was made
  first_failure   REAL,                       -- likely case; NULL when everything outlasts the run
  result          TEXT NOT NULL,              -- JSON (testrun::RunResult)
  approved        TEXT NOT NULL DEFAULT '[]', -- JSON list of action keys made into goals
  created_at      TEXT NOT NULL,
  modified_at     TEXT NOT NULL,
  deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
INSERT INTO test_run (id, scenario, duration, duration_days, run_on, first_failure, result, approved, created_at, modified_at, deleted)
  SELECT id, scenario, duration, duration_days, run_on, first_failure, result, approved, created_at, modified_at, deleted FROM test_run_old;
DROP TABLE test_run_old;
CREATE INDEX test_run_by_scenario ON test_run(scenario, run_on);
PRAGMA legacy_alter_table = OFF;
