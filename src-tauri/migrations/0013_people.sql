-- Phase 5: People (spec, "Human Capital and Relationships").
--
-- Outside contacts are rows in `person` with an outer circle (Extended
-- family, Friends, Neighbors, Parish, Town and civic), so their skills use
-- the same person_skill table and a skill search finds everyone who has it.
-- Household-only figures (energy needs, allergies, pathways, strengths)
-- filter on the household circle.
--
--   person (new columns)  trade, offline contact, distance and travel time,
--                         what they may need from us, and consent: they have
--                         chosen to share what is kept here (spec, Privacy).
--   person_relation       rebuilt with the contact roles (friend, neighbor,
--                         professional associate, pastor and parishioner...)
--   person_resource       tools and resources a person has (truck, generator,
--                         well, chainsaw, radio) and the needs they serve
--   person_availability   likely, maybe or unlikely, per scenario, with a
--                         reason; 'default' applies where no scenario is set
--   help_log              help given and received, with a date

-- A sixth circle for friends, beside extended family.
INSERT INTO circle (id, parent_id, name, rank, created_at, modified_at) VALUES
  ('c0000000-0000-4000-8000-000000000006', 'c0000000-0000-4000-8000-000000000001', 'Friends', 2, '2026-11-19T00:00:00Z', '2026-11-19T00:00:00Z');

ALTER TABLE person ADD COLUMN trade TEXT;                -- what they do: electrician, nurse, farmer
ALTER TABLE person ADD COLUMN address TEXT;
ALTER TABLE person ADD COLUMN phone TEXT;
ALTER TABLE person ADD COLUMN radio TEXT;                -- call sign, channel or frequency
ALTER TABLE person ADD COLUMN meeting_point TEXT;
ALTER TABLE person ADD COLUMN distance_miles REAL CHECK (distance_miles >= 0);
ALTER TABLE person ADD COLUMN walk_minutes INTEGER CHECK (walk_minutes >= 0);
ALTER TABLE person ADD COLUMN drive_minutes INTEGER CHECK (drive_minutes >= 0);
ALTER TABLE person ADD COLUMN may_need TEXT;             -- what they may need from us
ALTER TABLE person ADD COLUMN consent INTEGER NOT NULL DEFAULT 0 CHECK (consent IN (0, 1));

CREATE TABLE person_relation_new (
  id           TEXT PRIMARY KEY,
  person_id    TEXT NOT NULL REFERENCES person(id),
  other_id     TEXT NOT NULL REFERENCES person(id),
  role         TEXT NOT NULL CHECK (role IN (
                 -- household (migration 0008)
                 'husband', 'wife', 'spouse', 'father', 'mother', 'parent', 'son', 'daughter', 'child',
                 'grandparent', 'grandchild', 'sibling', 'sibling_in_law', 'other_relative',
                 'household_member', 'hosts',
                 -- wider family
                 'uncle', 'aunt', 'aunt_uncle', 'nephew', 'niece', 'niece_nephew', 'cousin',
                 'father_in_law', 'mother_in_law', 'parent_in_law', 'son_in_law', 'daughter_in_law', 'child_in_law',
                 'godfather', 'godmother', 'godparent', 'godson', 'goddaughter', 'godchild',
                 -- outside contacts
                 'friend', 'neighbor', 'professional_associate', 'coworker', 'employer', 'employee',
                 'fellow_parishioner', 'priest', 'parishioner', 'mentor', 'mentee', 'provider', 'client', 'acquaintance')),
  member_kind  TEXT CHECK (member_kind IN ('renter', 'boarder', 'caregiver', 'prolonged_visitor', 'other')),
  adopted      INTEGER NOT NULL DEFAULT 0 CHECK (adopted IN (0, 1)),
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (person_id != other_id)
);
INSERT INTO person_relation_new SELECT id, person_id, other_id, role, member_kind, adopted, created_at, modified_at, deleted FROM person_relation;
DROP TABLE person_relation;
ALTER TABLE person_relation_new RENAME TO person_relation;
CREATE INDEX person_relation_by_person ON person_relation(person_id);

CREATE TABLE person_resource (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  name        TEXT NOT NULL,
  serves      TEXT,                       -- comma-separated needs from the skills library's "serves" list
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX person_resource_by_person ON person_resource(person_id);

CREATE TABLE person_availability (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  scenario    TEXT NOT NULL,              -- an id from data/reference/scenarios.json, or 'default'
  rating      TEXT NOT NULL CHECK (rating IN ('likely', 'maybe', 'unlikely')),
  reason      TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE UNIQUE INDEX person_availability_one ON person_availability(person_id, scenario) WHERE deleted = 0;

CREATE TABLE help_log (
  id          TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES person(id),
  direction   TEXT NOT NULL CHECK (direction IN ('given', 'received')),
  on_date     TEXT NOT NULL,
  what        TEXT NOT NULL,
  hours       REAL CHECK (hours >= 0),
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX help_log_by_person ON help_log(person_id);
