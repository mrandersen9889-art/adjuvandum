-- 1. A skill entered on a profile's "Skills and hobbies" field joins the
--    Skills list at level 0, "Level not set", until someone chooses its level.
--    SQLite can't change a CHECK in place, so person_skill is rebuilt.
-- 2. Guides (manuals especially) carry a topic, so the Library can group them.

CREATE TABLE person_skill_new (
  id            TEXT PRIMARY KEY,
  person_id     TEXT NOT NULL REFERENCES person(id),
  skill_id      TEXT NOT NULL REFERENCES skill(id),
  level         INTEGER NOT NULL CHECK (level BETWEEN 0 AND 4),   -- 0 = level not set yet
  last_practiced TEXT,
  notes         TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (person_id, skill_id)
);
INSERT INTO person_skill_new SELECT id, person_id, skill_id, level, last_practiced, notes, created_at, modified_at, deleted FROM person_skill;
DROP TABLE person_skill;
ALTER TABLE person_skill_new RENAME TO person_skill;

ALTER TABLE guide ADD COLUMN topic TEXT;
