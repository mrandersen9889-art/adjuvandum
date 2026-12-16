-- Step 3 of the 2026-11-23 plan: the Social Map (docs/feedback-2026-11-22.md,
-- 2026-11-23 rounds 2 and 3).
--
--   person_tier      each person's tier from a date on: the time slider reads it.
--                    Existing people start in their current tier from the day
--                    they were added. From now on, triggers record every new
--                    person and every tier change, whichever screen makes it
--                    (Relationships, Take in, Moved out, Record a death...).
--   social_map_pos   where someone was dragged on the map; "Tidy up" clears it.

CREATE TABLE person_tier (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  circle_id   TEXT NOT NULL REFERENCES circle(id),
  from_on     TEXT NOT NULL,                       -- local date (YYYY-MM-DD)
  created_at  TEXT NOT NULL
);
CREATE INDEX person_tier_by_person ON person_tier(person_id, from_on);

INSERT INTO person_tier (id, person_id, circle_id, from_on, created_at)
  SELECT lower(hex(randomblob(16))), id, circle_id, substr(created_at, 1, 10), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  FROM person;

CREATE TRIGGER person_tier_on_insert AFTER INSERT ON person
BEGIN
  INSERT INTO person_tier (id, person_id, circle_id, from_on, created_at)
  VALUES (lower(hex(randomblob(16))), NEW.id, NEW.circle_id, date('now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;

CREATE TRIGGER person_tier_on_move AFTER UPDATE OF circle_id ON person
WHEN NEW.circle_id IS NOT OLD.circle_id
BEGIN
  INSERT INTO person_tier (id, person_id, circle_id, from_on, created_at)
  VALUES (lower(hex(randomblob(16))), NEW.id, NEW.circle_id, date('now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;

CREATE TABLE social_map_pos (
  person_id   TEXT PRIMARY KEY REFERENCES person(id),
  x           REAL NOT NULL,
  y           REAL NOT NULL,
  modified_at TEXT NOT NULL
);
