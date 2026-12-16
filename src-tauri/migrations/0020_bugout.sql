-- Phase 7, bug-out part A (docs/bugout-design.md, rounds 1-4, user decisions 2026-11-20).
--
--   product   weight per container: solids by weight (weight_g), liquids by
--             volume (volume_ml) converted to weight in the background by
--             their liquid (water unless named) or the item's own density.
--             Grab marks: an item grabbed on the way out stays where it is.
--   person    carry ability (none, light, normal, strong) or an exact
--             percent of body weight; cooperating relations outside the
--             household give their own limit (carry_limit_g) instead.
--   kit       a bug-out kit is a storage location with a kind, a purpose, a
--             length in days, an owner and a carrier, and a weighed weight.
--             Packing a kit is a Move into its location.
ALTER TABLE product ADD COLUMN weight_g REAL CHECK (weight_g >= 0);
ALTER TABLE product ADD COLUMN volume_ml REAL CHECK (volume_ml >= 0);
ALTER TABLE product ADD COLUMN liquid TEXT;
ALTER TABLE product ADD COLUMN density_g_ml REAL CHECK (density_g_ml > 0);
ALTER TABLE product ADD COLUMN grab INTEGER NOT NULL DEFAULT 0 CHECK (grab IN (0, 1));
ALTER TABLE product ADD COLUMN grab_tier TEXT CHECK (grab_tier IN ('first', 'then', 'if_time'));
ALTER TABLE product ADD COLUMN grabber_id TEXT REFERENCES person(id);

ALTER TABLE person ADD COLUMN carry_ability TEXT CHECK (carry_ability IN ('none', 'light', 'normal', 'strong'));
ALTER TABLE person ADD COLUMN carry_pct REAL CHECK (carry_pct >= 0 AND carry_pct <= 100);
ALTER TABLE person ADD COLUMN carry_limit_g REAL CHECK (carry_limit_g >= 0);

CREATE TABLE kit (
  id           TEXT PRIMARY KEY,
  location_id  TEXT NOT NULL UNIQUE REFERENCES location(id),
  kind         TEXT NOT NULL CHECK (kind IN ('go_bag', 'household', 'vehicle', 'get_home', 'child', 'medical', 'documents',
                                             'hygiene', 'shelter_in_place', 'pet', 'start_over')),
  purpose      TEXT,
  days         INTEGER CHECK (days > 0),
  owner_id     TEXT REFERENCES person(id),     -- whose kit it is
  carrier_id   TEXT REFERENCES person(id),     -- who carries it (may differ: a parent carries a child's bag)
  weighed_g    REAL CHECK (weighed_g >= 0),    -- from a scale; wins over the calculated sum
  weighed_on   TEXT,
  tier         TEXT CHECK (tier IN ('first', 'then', 'if_time')),
  notes        TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
