-- One availability scale (walk-through F24, author, 2026-12-08): "Would they show up?" (Yes / Likely / Unsure / No)
-- and "Who is available" (Likely / Maybe / Unlikely) asked the same thing two ways. The first is used everywhere:
-- likely stays likely, maybe becomes unsure, unlikely becomes no. Yes and likely are counted on.
CREATE TABLE person_availability_new (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  scenario    TEXT NOT NULL,              -- an id from data/reference/scenarios.json, or 'default'
  rating      TEXT NOT NULL CHECK (rating IN ('yes', 'likely', 'unsure', 'no')),
  reason      TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
INSERT INTO person_availability_new (id, person_id, scenario, rating, reason, created_at, modified_at, deleted)
  SELECT id, person_id, scenario, CASE rating WHEN 'maybe' THEN 'unsure' WHEN 'unlikely' THEN 'no' ELSE rating END,
         reason, created_at, modified_at, deleted FROM person_availability;
DROP TABLE person_availability;
ALTER TABLE person_availability_new RENAME TO person_availability;
CREATE UNIQUE INDEX person_availability_one ON person_availability(person_id, scenario) WHERE deleted = 0;
