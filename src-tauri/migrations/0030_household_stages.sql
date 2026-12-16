-- Batch A (2026-11-22): life stages, death records, leads and backups.
--   person.emancipated   "Emancipated or trusted as an adult": only offered in the
--                        transitional-adult stage (14-17); the life stage itself is
--                        worked out from the date of birth, never stored.
--   person_death         a death record. Entering it also marks the person deleted,
--                        so they drop out of every plan, list and figure; the record
--                        keeps who they were and what they last did (In Memory report).
--                        Removing the record (entered by mistake) restores them.
--   plan_role.lead       1 = the lead for that duty, 0 = a backup. Existing duties are
--                        leads. Two leads for one duty in one plan is "Too Many Chiefs".
--   person.met_through   a lighter "also knows" entry: the contact who knows them.
ALTER TABLE person ADD COLUMN emancipated INTEGER NOT NULL DEFAULT 0 CHECK (emancipated IN (0, 1));
ALTER TABLE person ADD COLUMN met_through TEXT REFERENCES person(id);
ALTER TABLE plan_role ADD COLUMN lead INTEGER NOT NULL DEFAULT 1 CHECK (lead IN (0, 1));
CREATE TABLE person_death (
  person_id   TEXT PRIMARY KEY REFERENCES person(id),
  died_on     TEXT NOT NULL,
  note        TEXT,
  name        TEXT NOT NULL,
  circle_id   TEXT NOT NULL,
  -- JSON: [{"what": "Duty: Medicine (all plans)", "kind": "duty"}, ...] at the time of death
  last_roles  TEXT NOT NULL DEFAULT '[]',
  -- JSON: ["Wife to Kaia", "Member of Saint Mary's"]
  associated  TEXT NOT NULL DEFAULT '[]',
  created_at  TEXT NOT NULL
);
