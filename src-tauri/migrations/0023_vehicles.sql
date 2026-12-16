-- Vehicles for bug-out (docs/bugout-design.md, round 3): a vehicle is a location
-- of kind 'vehicle'; this adds what its range needs. Range = mpg x (the tank's
-- usual fill + gas cans of the same fuel in inventory). Half a tank by default:
-- Ready.gov, "Keep a half tank of gas in it at all times."
CREATE TABLE vehicle (
  location_id   TEXT PRIMARY KEY REFERENCES location(id),
  mpg           REAL CHECK (mpg > 0),
  tank_gal      REAL CHECK (tank_gal > 0),
  fuel_type     TEXT NOT NULL DEFAULT 'Gasoline',
  fill          REAL NOT NULL DEFAULT 0.5 CHECK (fill >= 0 AND fill <= 1),
  notes         TEXT,
  created_at    TEXT NOT NULL,
  modified_at   TEXT NOT NULL
);
