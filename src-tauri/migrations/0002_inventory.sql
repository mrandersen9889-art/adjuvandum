-- Phase 1: inventory core.
--
-- The five structural decisions of the spec ("Data model foundations"):
--   1. product (what something is)  vs.  lot (one purchase of it)
--   2. category templates are data: category, subcategory, field_def
--   3. locations form a tree (location.parent_id)
--   4. sync-ready rows: id, created_at, modified_at, deleted, plus change_log
--   5. every stock reduction records a reason
-- plus typed two-way links, household members, and the principles review
-- (critical / N+1, safety stock, uses, held for, staple or experiment,
-- circles of obligation, stress events).

-- ---------------------------------------------------------------- categories
CREATE TABLE category (
  id          TEXT PRIMARY KEY,
  code        INTEGER NOT NULL UNIQUE,        -- 1..9, as numbered in the spec
  name        TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE subcategory (
  id          TEXT PRIMARY KEY,
  category_id TEXT NOT NULL REFERENCES category(id),
  name        TEXT NOT NULL,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (category_id, name)
);

-- A category template is a list of field definitions. A field belongs to a
-- whole category (subcategory_id NULL) or to one subcategory. Product values
-- for these fields live in product.attributes (JSON), keyed by field key.
CREATE TABLE field_def (
  id             TEXT PRIMARY KEY,
  category_id    TEXT NOT NULL REFERENCES category(id),
  subcategory_id TEXT REFERENCES subcategory(id),
  key            TEXT NOT NULL,
  label          TEXT NOT NULL,
  kind           TEXT NOT NULL CHECK (kind IN ('text', 'number', 'integer', 'date', 'choice', 'yesno', 'rating')),
  unit           TEXT,
  options        TEXT,            -- JSON array of choices, for kind = 'choice'
  help           TEXT,
  sort           INTEGER NOT NULL DEFAULT 0,
  created_at     TEXT NOT NULL,
  modified_at    TEXT NOT NULL,
  deleted        INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  UNIQUE (category_id, subcategory_id, key)
);

-- ------------------------------------------------------------ seed catalog
-- The curated catalog from data/seed/. Read-only reference rows; ids are
-- derived from workbook + tab + item name, so a re-import updates rather
-- than duplicates. A household product may point at the entry it came from.
CREATE TABLE catalog_item (
  id              TEXT PRIMARY KEY,
  workbook        TEXT NOT NULL,
  sheet           TEXT NOT NULL,
  category_id     TEXT NOT NULL REFERENCES category(id),
  subcategory_id  TEXT REFERENCES subcategory(id),
  name            TEXT NOT NULL,
  tags            TEXT,
  power_type      TEXT,
  maslow_tier     INTEGER CHECK (maslow_tier BETWEEN 1 AND 5),
  what            TEXT,
  how_used        TEXT,
  skill           TEXT,
  inputs_consumed TEXT,
  maintenance     TEXT,
  survival_role   TEXT,
  thriving_role   TEXT,
  hazards         TEXT,
  substitutes     TEXT,          -- original wording; resolved ones also become links
  works_with      TEXT,
  shelf_life      INTEGER CHECK (shelf_life BETWEEN 1 AND 5),
  service_life    INTEGER CHECK (service_life BETWEEN 1 AND 5),
  repairability   INTEGER CHECK (repairability BETWEEN 1 AND 5),
  independence    INTEGER CHECK (independence BETWEEN 1 AND 5),
  low_upkeep      INTEGER CHECK (low_upkeep BETWEEN 1 AND 5),
  source          TEXT,
  active          INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
  extra           TEXT NOT NULL DEFAULT '{}',  -- JSON: herbal, fungi and any other extra columns
  created_at      TEXT NOT NULL,
  modified_at     TEXT NOT NULL,
  deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX catalog_item_by_name ON catalog_item(name COLLATE NOCASE);

-- Phrases from Substitutes / Works with that are not catalog items
-- ("Boiling", "Rotating every 6 months"). Kept and shown as plain text;
-- never a link, so they can never be a broken link.
CREATE TABLE catalog_mention (
  catalog_item_id TEXT NOT NULL REFERENCES catalog_item(id),
  relation        TEXT NOT NULL CHECK (relation IN ('substitute_for', 'works_with')),
  phrase          TEXT NOT NULL,
  PRIMARY KEY (catalog_item_id, relation, phrase)
);

-- ---------------------------------------------------------------- locations
CREATE TABLE location (
  id          TEXT PRIMARY KEY,
  parent_id   TEXT REFERENCES location(id),     -- NULL = a top-level place
  name        TEXT NOT NULL,
  kind        TEXT NOT NULL DEFAULT 'place' CHECK (kind IN ('place', 'room', 'storage', 'vehicle', 'offsite')),
  notes       TEXT,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ----------------------------------------------------------------- products
CREATE TABLE product (
  id                 TEXT PRIMARY KEY,
  catalog_item_id    TEXT REFERENCES catalog_item(id),
  name               TEXT NOT NULL,
  brand              TEXT,
  category_id        TEXT NOT NULL REFERENCES category(id),
  subcategory_id     TEXT REFERENCES subcategory(id),
  unit               TEXT NOT NULL DEFAULT 'each',
  condition          TEXT,
  notes              TEXT,
  photo              TEXT,
  attributes         TEXT NOT NULL DEFAULT '{}',   -- JSON: values of the category template's fields
  incomplete         INTEGER NOT NULL DEFAULT 0 CHECK (incomplete IN (0, 1)),  -- Quick save
  active             INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
  -- Systems thinking: flows, delays, renewables
  min_on_hand        REAL,                         -- set by hand; overrides the computed reorder point
  burn_rate_estimate REAL,                         -- expected use per week, from profiles or by hand
  lead_time_days     REAL,                         -- delay from deciding to having it
  renewable          TEXT NOT NULL DEFAULT 'unknown' CHECK (renewable IN ('renewable', 'non_renewable', 'unknown')),
  -- Robustness
  critical           INTEGER NOT NULL DEFAULT 0 CHECK (critical IN (0, 1)),
  redundancy_target  INTEGER CHECK (redundancy_target >= 1),  -- units to hold; NULL = 2 when critical (N+1)
  safety_stock       REAL CHECK (safety_stock >= 0),
  -- Antifragility
  uses_count         INTEGER CHECK (uses_count >= 1),  -- versatility: how many distinct jobs it does
  plan_tag           TEXT CHECK (plan_tag IN ('staple', 'experiment')),
  -- Communitarianism
  held_for           TEXT NOT NULL DEFAULT 'household' CHECK (held_for IN ('household', 'giving_reserve', 'lendable')),
  created_at         TEXT NOT NULL,
  modified_at        TEXT NOT NULL,
  deleted            INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX product_by_name ON product(name COLLATE NOCASE);
CREATE INDEX product_by_brand ON product(brand COLLATE NOCASE);

-- Product, then size variant, then lot (spec: "Sizes").
CREATE TABLE size_variant (
  id            TEXT PRIMARY KEY,
  product_id    TEXT NOT NULL REFERENCES product(id),
  label         TEXT NOT NULL,                -- "15 oz can", "5 gal"
  amount        REAL,
  amount_unit   TEXT,
  per_container TEXT NOT NULL DEFAULT '{}',   -- JSON, e.g. nutrition per container
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE shopping_trip (
  id                  TEXT PRIMARY KEY,
  store               TEXT,
  trip_date           TEXT NOT NULL,
  receipt_total_cents INTEGER,
  notes               TEXT,
  created_at          TEXT NOT NULL,
  modified_at         TEXT NOT NULL,
  deleted             INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- One purchase (or harvest, or gift received) of a product, at one location.
CREATE TABLE lot (
  id           TEXT PRIMARY KEY,
  product_id   TEXT NOT NULL REFERENCES product(id),
  variant_id   TEXT REFERENCES size_variant(id),
  location_id  TEXT REFERENCES location(id),
  trip_id      TEXT REFERENCES shopping_trip(id),
  quantity     REAL NOT NULL CHECK (quantity >= 0),   -- what was received
  acquired_on  TEXT NOT NULL,
  expires_on   TEXT,
  date_type    TEXT NOT NULL DEFAULT 'none' CHECK (date_type IN ('best_by', 'use_by', 'none')),
  cost_cents   INTEGER,
  held_for     TEXT CHECK (held_for IN ('household', 'giving_reserve', 'lendable')),  -- NULL = as the product
  notes        TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX lot_by_product ON lot(product_id);

-- Every reduction: how much, from which lot, and why.
CREATE TABLE stock_reduction (
  id          TEXT PRIMARY KEY,
  lot_id      TEXT NOT NULL REFERENCES lot(id),
  quantity    REAL NOT NULL CHECK (quantity > 0),
  reason      TEXT NOT NULL CHECK (reason IN ('used', 'donated', 'spoiled', 'expired')),
  occurred_on TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX stock_reduction_by_lot ON stock_reduction(lot_id);

-- On hand per lot = received minus reductions (deleted reductions ignored).
CREATE VIEW lot_on_hand AS
SELECT l.*,
       l.quantity - COALESCE((SELECT SUM(r.quantity) FROM stock_reduction r
                              WHERE r.lot_id = l.id AND r.deleted = 0), 0) AS on_hand
FROM lot l WHERE l.deleted = 0;

-- -------------------------------------------------------------------- links
-- A typed link is stored once and read from both ends, so a link added on
-- one record always appears on the other. link_kinds in src/links/ gives
-- each type its wording from each side ("Needs" / "Used by").
CREATE TABLE link (
  id          TEXT PRIMARY KEY,
  from_type   TEXT NOT NULL CHECK (from_type IN ('catalog_item', 'product', 'location', 'person', 'stress_event')),
  from_id     TEXT NOT NULL,
  link_type   TEXT NOT NULL CHECK (link_type IN ('needs', 'substitute_for', 'works_with', 'look_alike_of',
                                                 'teaches', 'source', 'stored_at', 'part_of', 'led_to')),
  to_type     TEXT NOT NULL CHECK (to_type IN ('catalog_item', 'product', 'location', 'person', 'stress_event')),
  to_id       TEXT NOT NULL,
  origin      TEXT NOT NULL DEFAULT 'household' CHECK (origin IN ('household', 'seed')),
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (NOT (from_type = to_type AND from_id = to_id)),
  UNIQUE (from_type, from_id, link_type, to_type, to_id)
);
CREATE INDEX link_by_to ON link(to_type, to_id);

-- ---------------------------------------------------- circles of obligation
-- Subsidiarity: household, then extended family, neighbors, parish, town.
-- Each circle's parent is the next one in; ids are fixed so every device agrees.
CREATE TABLE circle (
  id          TEXT PRIMARY KEY,
  parent_id   TEXT REFERENCES circle(id),
  name        TEXT NOT NULL,
  rank        INTEGER NOT NULL,           -- 1 = closest
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
INSERT INTO circle (id, parent_id, name, rank, created_at, modified_at) VALUES
  ('c0000000-0000-4000-8000-000000000001', NULL, 'Household', 1, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('c0000000-0000-4000-8000-000000000002', 'c0000000-0000-4000-8000-000000000001', 'Extended family', 2, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('c0000000-0000-4000-8000-000000000003', 'c0000000-0000-4000-8000-000000000002', 'Neighbors', 3, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('c0000000-0000-4000-8000-000000000004', 'c0000000-0000-4000-8000-000000000003', 'Parish', 4, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('c0000000-0000-4000-8000-000000000005', 'c0000000-0000-4000-8000-000000000004', 'Town and civic', 5, '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z');

-- ------------------------------------------------------------------- people
-- Household members now; outside contacts (Phase 5) use the same table
-- with an outer circle.
CREATE TABLE person (
  id                TEXT PRIMARY KEY,
  circle_id         TEXT NOT NULL DEFAULT 'c0000000-0000-4000-8000-000000000001' REFERENCES circle(id),
  name              TEXT NOT NULL,
  birth_date        TEXT,
  sex               TEXT CHECK (sex IN ('female', 'male')),
  height_cm         REAL CHECK (height_cm > 0),
  weight_kg         REAL CHECK (weight_kg > 0),
  weight_updated_on TEXT,
  activity_level    TEXT CHECK (activity_level IN ('sedentary', 'light', 'active', 'heavy')),
  body_fat_pct      REAL CHECK (body_fat_pct BETWEEN 2 AND 70),
  blood_type        TEXT,
  pregnant_nursing  TEXT NOT NULL DEFAULT 'none' CHECK (pregnant_nursing IN ('none', 'pregnant_1', 'pregnant_2', 'pregnant_3', 'nursing_0_6', 'nursing_7_12')),
  allergies         TEXT,
  diet_restrictions TEXT,
  medical_history   TEXT,
  skills_hobbies    TEXT,
  notes             TEXT,
  created_at        TEXT NOT NULL,
  modified_at       TEXT NOT NULL,
  deleted           INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ------------------------------------------------------------ stress events
-- Antifragility: every outage, shortage, illness, drill or practice stressor,
-- with its after-action review. "led_to" links connect it to what changed.
CREATE TABLE stress_event (
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('outage', 'shortage', 'illness', 'weather', 'drill', 'practice', 'other')),
  title         TEXT NOT NULL,
  started_on    TEXT NOT NULL,
  ended_on      TEXT,
  what_happened TEXT,
  why           TEXT,
  what_changes  TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL,
  deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- ----------------------------------------------------------- the 9 categories
INSERT INTO category (id, code, name, created_at, modified_at) VALUES
  ('ca000000-0000-4000-8000-000000000001', 1, 'Food and Water', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000002', 2, 'Medicine and Medical Supplies', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000003', 3, 'Utilities', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000004', 4, 'Knowledge Base and Tools', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000005', 5, 'Security, Weapons and Ammo', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000006', 6, 'Communications', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000007', 7, 'Baby and Child Supplies', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000008', 8, 'General Household Items', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z'),
  ('ca000000-0000-4000-8000-000000000009', 9, 'Morale and Enrichment', '2026-11-17T00:00:00Z', '2026-11-17T00:00:00Z');
