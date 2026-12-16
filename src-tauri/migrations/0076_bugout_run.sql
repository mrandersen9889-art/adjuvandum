-- Bug-Out Test runs kept (audit D2, 2026-12-14), as Hunker-Down Test runs are: each run is saved with its two
-- answers, so the household sees whether leaving is getting safer.
CREATE TABLE bugout_run (
  id           TEXT PRIMARY KEY,
  mode         TEXT NOT NULL CHECK (mode IN ('foot', 'vehicle')),
  run_on       TEXT NOT NULL,          -- the household's day
  now_days     REAL,                   -- leave right now: the first thing to run out, in days (NULL: nothing measured)
  ready_days   REAL,                   -- time to get ready: the same, with the bug-out places
  result       TEXT NOT NULL,          -- JSON (bugout::evac::Evacuation)
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX bugout_run_on ON bugout_run(run_on);
