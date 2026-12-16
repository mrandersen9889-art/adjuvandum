-- Careers and Welcome and Orientation (2026-11-23; docs/feedback-2026-11-22.md,
-- "Careers intake" rounds 1-3).
--
--   person_career        each person's careers: past or current, an O*NET-SOC code (or one of the
--                        app's own: x-homemaker, x-student...) or free text, and for current work the
--                        employer (an organization in Relationships)
--   person.work_status   employed, self-employed, seeking work, retired, student, at home, unable, other
--   person.interest_pick up to three of Holland's six interest types (R I A S E C), chosen by the person
--                        (children exploring, adults shifting); otherwise worked out from their careers
--   person_role          the survival roles a household member has taken up (roles.json keys)
--
-- Goals gain a third measure, "share:<skill>|<person id>": how many others have a working knowledge
-- (Practiced or above) of a person's specialty ("Share your specialty").

CREATE TABLE person_career (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  kind        TEXT NOT NULL CHECK (kind IN ('past', 'current')),
  code        TEXT,
  title       TEXT NOT NULL,
  employer_id TEXT REFERENCES person(id),
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX person_career_by_person ON person_career(person_id);

ALTER TABLE person ADD COLUMN work_status TEXT CHECK (work_status IN
  ('employed', 'self_employed', 'seeking', 'retired', 'student', 'home', 'unable', 'other'));
ALTER TABLE person ADD COLUMN interest_pick TEXT;

CREATE TABLE person_role (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  role_key    TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (person_id, role_key)
);
