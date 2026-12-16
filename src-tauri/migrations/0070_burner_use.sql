-- Fuel & Heating, simplified (author, 2026-12-10): a burner is In use or Stored ("distinguishing stored and
-- actively used heaters ... estimate based on the number of active units"); only burners in use draw on the
-- fuel. A cooking stove's fuel a day is minutes a day × its rate (option a), not fuel per plate.
ALTER TABLE household_stove ADD COLUMN stored INTEGER NOT NULL DEFAULT 0 CHECK (stored IN (0, 1));
ALTER TABLE household_stove ADD COLUMN minutes_per_day REAL CHECK (minutes_per_day > 0 AND minutes_per_day <= 1440);
