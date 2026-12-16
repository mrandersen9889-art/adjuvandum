-- Household relationships and care.
--
--   person_relation   one row per direction: "Jacob is husband to Kaia" and
--                     "Kaia is wife to Jacob". Entering one writes both, the
--                     reverse worded by the other person's sex (husband, wife
--                     or spouse; son, daughter or child). Parent and child
--                     rows can carry an "adopted" note. "Household member"
--                     (renter, boarder, caregiver, prolonged visitor, other)
--                     reverses to "hosts".
--   person.needs_care someone who needs ongoing care (infirm, disabled,
--                     recovering), for plans and Test Run.
-- Outside contacts (Phase 5) will use the same table with their own roles.

ALTER TABLE person ADD COLUMN needs_care INTEGER NOT NULL DEFAULT 0 CHECK (needs_care IN (0, 1));

CREATE TABLE person_relation (
  id           TEXT PRIMARY KEY,
  person_id    TEXT NOT NULL REFERENCES person(id),
  other_id     TEXT NOT NULL REFERENCES person(id),
  role         TEXT NOT NULL CHECK (role IN ('husband', 'wife', 'spouse', 'father', 'mother', 'parent', 'son', 'daughter', 'child',
                                             'grandparent', 'grandchild', 'sibling', 'sibling_in_law', 'other_relative',
                                             'household_member', 'hosts')),
  member_kind  TEXT CHECK (member_kind IN ('renter', 'boarder', 'caregiver', 'prolonged_visitor', 'other')),
  adopted      INTEGER NOT NULL DEFAULT 0 CHECK (adopted IN (0, 1)),
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (person_id != other_id)
);
CREATE INDEX person_relation_by_person ON person_relation(person_id);
