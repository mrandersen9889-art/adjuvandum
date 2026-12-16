-- Heaters and lights beside stoves (author, 2026-12-07: "Option #1": cooking, heating and lighting
-- drawing on one fuel stock). purpose is cook, heat or light. A heater or light burns
-- btu_per_hour (as printed on its label) or fuel_per_hour (in fuel_unit) for hours_per_day.
-- device_id names a sourced device of data/reference/stove-fuels.json, when one was chosen.
ALTER TABLE household_stove ADD COLUMN purpose TEXT NOT NULL DEFAULT 'cook' CHECK (purpose IN ('cook', 'heat', 'light'));
ALTER TABLE household_stove ADD COLUMN btu_per_hour REAL CHECK (btu_per_hour > 0);
ALTER TABLE household_stove ADD COLUMN fuel_per_hour REAL CHECK (fuel_per_hour > 0);
ALTER TABLE household_stove ADD COLUMN hours_per_day REAL CHECK (hours_per_day > 0 AND hours_per_day <= 24);
ALTER TABLE household_stove ADD COLUMN device_id TEXT;
