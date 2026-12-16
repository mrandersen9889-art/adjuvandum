-- Phase 0: foundation.
--
-- Conventions every household table will follow from Phase 1 on ("sync-ready"):
--   id          TEXT PRIMARY KEY   a random UUID, unique across devices
--   created_at  TEXT               ISO-8601 UTC, e.g. 2026-11-16T20:15:00Z
--   modified_at TEXT               updated on every change
--   deleted     INTEGER 0/1        deletions are marked, never erased
-- and every change is written to change_log.

-- Small key/value facts about this installation (household ID, created date).
CREATE TABLE app_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Change history: one row per change, in time order. Grows into the sync log.
CREATE TABLE change_log (
  id          TEXT PRIMARY KEY,
  occurred_at TEXT NOT NULL,
  entity      TEXT NOT NULL,   -- what area or table changed, e.g. 'security'
  entity_id   TEXT,            -- the changed record's id, when there is one
  action      TEXT NOT NULL,   -- created, updated, deleted, exported, ...
  summary     TEXT NOT NULL    -- plain-language description
);
CREATE INDEX change_log_by_time ON change_log(occurred_at);
