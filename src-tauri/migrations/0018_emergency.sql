-- Phase 7: Emergency Plans and drills (spec, "Emergency Plans"; "Emergency mode").
--
--   emergency_plan   one plan per event (tornado, fire, evacuation,
--                    shelter-in-place, or any other the household adds), with
--                    its places, routes and checklist steps, linked to the
--                    Test Run scenarios it answers
--   plan_role        who does what: gets the children, the go-bags, the
--                    medicine, the documents (one plan, or every plan)
--   child_pickup     school and daycare pickup arrangements, and who may pick up
--   utility_shutoff  where each shutoff is, the tool it needs (linked to
--                    inventory) and the steps
--   drill            a drill or practice stressor on a schedule
--   drill_log        each time it was practiced: when, how long, what went
--                    wrong, and its after-action review (why, what changes)
--
-- The communications plan (radio channels, check-in times, out-of-town
-- contact, calling order) is one per household: household_setting
-- 'comms_plan' (JSON). An emergency in progress is household_setting
-- 'emergency' (JSON); each one is also a stress_event, so it joins the record
-- of what the household learned.

CREATE TABLE emergency_plan (
  id            TEXT PRIMARY KEY,
  event         TEXT NOT NULL,                  -- 'tornado', 'fire', 'evacuation', 'shelter_in_place', or a household key
  title         TEXT NOT NULL,
  scenarios     TEXT NOT NULL DEFAULT '[]',     -- JSON list of Test Run scenario ids this plan answers
  shelter_spot  TEXT,                           -- tornado: the safest spot in the home
  exits         TEXT,                           -- fire: two ways out of each room
  meet_near     TEXT,                           -- outside meeting spot near the home
  meet_far      TEXT,                           -- meeting point outside the neighborhood
  destination   TEXT,                           -- out-of-region destination
  routes        TEXT,                           -- routes to the meeting points and destination
  steps         TEXT NOT NULL DEFAULT '[]',     -- JSON list of checklist steps, in order
  notes         TEXT,
  sort          INTEGER NOT NULL DEFAULT 0,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE plan_role (
  id          TEXT PRIMARY KEY,
  plan_id     TEXT REFERENCES emergency_plan(id),   -- NULL = every plan
  person_id   TEXT NOT NULL REFERENCES person(id),
  duty        TEXT NOT NULL CHECK (duty IN ('children', 'go_bags', 'medicine', 'documents', 'pets', 'shutoffs', 'communications', 'other')),
  detail      TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX plan_role_by_plan ON plan_role(plan_id);

CREATE TABLE child_pickup (
  id           TEXT PRIMARY KEY,
  child_id     TEXT NOT NULL REFERENCES person(id),
  place        TEXT NOT NULL,                 -- school, daycare, therapy center
  arrangement  TEXT,                          -- what the place does in an emergency, and what we do
  authorized   TEXT NOT NULL DEFAULT '[]',    -- JSON list of person ids allowed to pick up
  notes        TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE utility_shutoff (
  id               TEXT PRIMARY KEY,
  utility          TEXT NOT NULL CHECK (utility IN ('electric', 'gas', 'water', 'propane', 'other')),
  name             TEXT NOT NULL,
  location_id      TEXT REFERENCES location(id),
  where_text       TEXT,                      -- "north wall of the basement, behind the furnace"
  tool_product_id  TEXT REFERENCES product(id),
  tool_text        TEXT,                      -- when the tool is not in inventory
  steps            TEXT,
  notes            TEXT,
  created_at       TEXT NOT NULL,
  modified_at      TEXT NOT NULL,
  deleted          INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE drill (
  id          TEXT PRIMARY KEY,
  plan_id     TEXT REFERENCES emergency_plan(id),
  kind        TEXT NOT NULL DEFAULT 'drill' CHECK (kind IN ('drill', 'practice')),
  name        TEXT NOT NULL,
  every_days  INTEGER NOT NULL CHECK (every_days > 0),
  next_due    TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE drill_log (
  id            TEXT PRIMARY KEY,
  drill_id      TEXT NOT NULL REFERENCES drill(id),
  done_at       TEXT NOT NULL,                -- when it was practiced (UTC, with time)
  minutes       REAL CHECK (minutes >= 0),    -- time taken
  went_wrong    TEXT,
  why           TEXT,
  what_changes  TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX drill_log_by_drill ON drill_log(drill_id, done_at);
