-- Two plan duties (walk-through F23, author, 2026-12-08): "Cares for someone who needs care" (care) and
-- "Keeps the heat and fuel" (heat). SQLite cannot change a CHECK, so plan_role is rebuilt with the same
-- columns and rows. Nothing references plan_role.
CREATE TABLE plan_role_new (
  id          TEXT PRIMARY KEY,
  plan_id     TEXT REFERENCES emergency_plan(id),   -- NULL = every plan
  person_id   TEXT NOT NULL REFERENCES person(id),
  duty        TEXT NOT NULL CHECK (duty IN ('children', 'go_bags', 'medicine', 'documents', 'pets', 'shutoffs', 'communications', 'care', 'heat', 'other')),
  detail      TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  lead        INTEGER NOT NULL DEFAULT 1 CHECK (lead IN (0, 1))
);
INSERT INTO plan_role_new (id, plan_id, person_id, duty, detail, created_at, modified_at, deleted, lead)
  SELECT id, plan_id, person_id, duty, detail, created_at, modified_at, deleted, lead FROM plan_role;
DROP TABLE plan_role;
ALTER TABLE plan_role_new RENAME TO plan_role;
CREATE INDEX plan_role_by_plan ON plan_role(plan_id);
