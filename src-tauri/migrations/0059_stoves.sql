-- The household's own stoves (author, 2026-12-05). See src-tauri/src/inventory/stoves.rs.
-- row_id names a row of data/reference/stove-fuels.json; fuel_per_meal is what one cooked meal
-- takes, in fuel_unit (measured by the household, or worked out from the row's sourced figures).
CREATE TABLE household_stove (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    row_id        TEXT NOT NULL,
    fuel_per_meal REAL CHECK (fuel_per_meal > 0),
    fuel_unit     TEXT,
    notes         TEXT,
    created_at    TEXT NOT NULL,
    modified_at   TEXT NOT NULL,
    deleted       INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
