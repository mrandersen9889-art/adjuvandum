-- Who lives under our roof, and when (user decision, 2026-11-19).
--
-- Family proper is the household's ties of blood and marriage, adopted
-- children included. Renters, boarders, caregivers and visitors who live with
-- us are not family: their tier is Parish, town and civic (they belong to the
-- Church or the town), though while they live here they eat, drink and
-- shelter with us and count in the household's supplies.
--
--   stay   one row per time someone lived with us: when they came, when they
--          left (NULL while they are still here), and as what. Taking someone
--          in moves them into the household circle; their departure moves them
--          back out (family to Extended family, others to Parish, town and
--          civic), so the household's figures follow who is actually here.

CREATE TABLE stay (
  id           TEXT PRIMARY KEY,
  person_id    TEXT NOT NULL REFERENCES person(id),
  arrived_on   TEXT,                       -- NULL when not recorded
  departed_on  TEXT,                       -- NULL while they still live with us
  member_kind  TEXT CHECK (member_kind IN ('family', 'renter', 'boarder', 'caregiver', 'prolonged_visitor', 'other')),
  notes        TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (departed_on IS NULL OR arrived_on IS NULL OR departed_on >= arrived_on)
);
CREATE INDEX stay_by_person ON stay(person_id);
CREATE UNIQUE INDEX stay_one_open ON stay(person_id) WHERE deleted = 0 AND departed_on IS NULL;

-- When they agreed to have their information kept here (see the Consent box).
ALTER TABLE person ADD COLUMN consent_on TEXT;
