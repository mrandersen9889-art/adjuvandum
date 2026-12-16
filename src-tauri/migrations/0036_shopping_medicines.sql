-- Batch C (2026-11-24): shopping trips, vendors, and medicines and supplements
-- assigned to people.
--
--   product.vendor_kind   the kind of vendor that carries it ("Pharmacy")
--   store                 the household's own stores (name, kind, address)
--   product_store         which stores carry a product (any number)
--   shopping_trip         gains the spending plan: what the household meant
--                         to spend and how it was split across need tiers
--   med_plan              a medicine or supplement for one person, or shared
--                         (person_id NULL = the household cabinet)
--
-- The tracked inventory is the STOCKPILE: everyday supplies are not entered
-- and are used first in an emergency (author's rule, 2026-11-24). The
-- household may give a rough figure for how long its everyday pantry lasts
-- (household_setting 'pantry_days'); it is shown beside the results and never
-- counted in a score.

ALTER TABLE product ADD COLUMN vendor_kind TEXT;

CREATE TABLE store (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  vendor_kind TEXT,
  address     TEXT,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE product_store (
  product_id TEXT NOT NULL REFERENCES product(id),
  store_id   TEXT NOT NULL REFERENCES store(id),
  PRIMARY KEY (product_id, store_id)
);

ALTER TABLE shopping_trip ADD COLUMN budget_cents INTEGER;
ALTER TABLE shopping_trip ADD COLUMN split TEXT;          -- JSON: {"1": 55, "2": 25, ...} percent per need tier

CREATE TABLE med_plan (
  id            TEXT PRIMARY KEY,
  product_id    TEXT NOT NULL REFERENCES product(id),
  person_id     TEXT REFERENCES person(id),             -- NULL = shared
  dose          REAL CHECK (dose > 0),                  -- units per dose, in dose_unit
  dose_unit     TEXT,                                   -- "tablet", "mL"
  times         TEXT NOT NULL DEFAULT '[]',             -- JSON: any of "morning", "noon", "evening", "bedtime"
  as_needed     INTEGER NOT NULL DEFAULT 0 CHECK (as_needed IN (0, 1)),
  purpose       TEXT,
  start_on      TEXT,
  stop_on       TEXT,
  prescriber    TEXT,
  pharmacy      TEXT,
  rx_number     TEXT,
  refills_left  INTEGER CHECK (refills_left >= 0),
  next_refill   TEXT,
  notes         TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX med_plan_by_person ON med_plan(person_id);
