-- Phase 8, step 1: the network inputs (docs/integration-ecology-network.md,
-- user answers 2026-11-21). They feed the Network assessment (step 2).
--
--   person.trust          "Would they show up?" yes, likely, unsure or no
--   person.contact_kind   a person or an organization (parish, school,
--                         utility, emergency management, hospital...)
--   person.org_kind       what kind of organization, for linking ties
--   contact_group         a group of contacts (the parish, the school, the
--                         co-op): the light way to show clusters
--   contact_group_member  who is in each group
--   person_knows          two contacts who know each other: the detailed way
--   emergency_route       routes to the meeting points, destination, hospital
--   after_action / stress_event: the network audit: which ties held, which
--                         broke, and which are new (JSON lists of person ids)
--
-- The succession order (who coordinates if the head of household can't) and
-- the tiered-calling setting are kept in household_setting.

ALTER TABLE person ADD COLUMN trust TEXT CHECK (trust IN ('yes', 'likely', 'unsure', 'no'));
ALTER TABLE person ADD COLUMN contact_kind TEXT NOT NULL DEFAULT 'person' CHECK (contact_kind IN ('person', 'organization'));
ALTER TABLE person ADD COLUMN org_kind TEXT CHECK (org_kind IN (
  'parish', 'school', 'emergency_services', 'government', 'utility', 'medical', 'charity', 'business', 'club', 'other'));

CREATE TABLE contact_group (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL COLLATE NOCASE,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE contact_group_member (
  id          TEXT PRIMARY KEY,
  group_id    TEXT NOT NULL REFERENCES contact_group(id),
  person_id   TEXT NOT NULL REFERENCES person(id),
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (group_id, person_id)
);
CREATE INDEX contact_group_member_by_person ON contact_group_member(person_id);

-- Each pair is stored once, the smaller id first.
CREATE TABLE person_knows (
  id          TEXT PRIMARY KEY,
  a_id        TEXT NOT NULL REFERENCES person(id),
  b_id        TEXT NOT NULL REFERENCES person(id),
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (a_id, b_id),
  CHECK (a_id < b_id)
);
CREATE INDEX person_knows_by_b ON person_knows(b_id);

CREATE TABLE emergency_route (
  id          TEXT PRIMARY KEY,
  plan_id     TEXT REFERENCES emergency_plan(id),   -- NULL = any plan
  name        TEXT NOT NULL,
  goes_to     TEXT NOT NULL CHECK (goes_to IN ('meet_near', 'meet_far', 'destination', 'hospital', 'shelter', 'other')),
  to_text     TEXT,                                  -- the place, in words
  via         TEXT,                                  -- the way: roads, landmarks, turns
  mode        TEXT NOT NULL DEFAULT 'either' CHECK (mode IN ('foot', 'vehicle', 'either')),
  miles       REAL CHECK (miles >= 0),
  notes       TEXT,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX emergency_route_by_plan ON emergency_route(plan_id);

ALTER TABLE after_action ADD COLUMN ties_held TEXT NOT NULL DEFAULT '[]';
ALTER TABLE after_action ADD COLUMN ties_broke TEXT NOT NULL DEFAULT '[]';
ALTER TABLE after_action ADD COLUMN ties_new TEXT NOT NULL DEFAULT '[]';
ALTER TABLE stress_event ADD COLUMN ties_held TEXT NOT NULL DEFAULT '[]';
ALTER TABLE stress_event ADD COLUMN ties_broke TEXT NOT NULL DEFAULT '[]';
ALTER TABLE stress_event ADD COLUMN ties_new TEXT NOT NULL DEFAULT '[]';
