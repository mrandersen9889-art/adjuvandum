-- Inventory › Meals (author, 2026-12-05). See src-tauri/src/inventory/meals.rs.
--
-- A saved meal is one plate: foods from stock, each with its own portion (½ cup of beans, 1 serving
-- of rice). Its nutrition is worked out from the portions when asked, never stored, so a label
-- entered later improves every saved meal.
CREATE TABLE meal (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    notes       TEXT,
    -- Who it is made for: a JSON list of household member ids; [] = the whole household.
    person_ids  TEXT NOT NULL DEFAULT '[]',
    created_at  TEXT NOT NULL,
    modified_at TEXT NOT NULL,
    deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE meal_part (
    id         TEXT PRIMARY KEY,
    meal_id    TEXT NOT NULL REFERENCES meal(id),
    product_id TEXT NOT NULL REFERENCES product(id),
    -- The portion on one plate: amount × unit. Units: 'serving', 'container', 'g', 'oz', or a
    -- household measure ('cup', 'tbsp', 'tsp', 'fl oz', or the label's own word, such as 'cracker').
    amount     REAL NOT NULL CHECK (amount > 0),
    unit       TEXT NOT NULL,
    position   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX meal_part_meal ON meal_part(meal_id);

-- A meal eaten. Logging takes the food from stock (stock_reduction.meal_log_id); undoing it puts
-- the food back. The nutrition of one plate is kept as it was that day (per_plate, JSON), so a
-- day's totals do not move when a label is edited later.
CREATE TABLE meal_log (
    id          TEXT PRIMARY KEY,
    meal_id     TEXT REFERENCES meal(id),
    name        TEXT NOT NULL,
    eaten_on    TEXT NOT NULL,
    slot        TEXT NOT NULL CHECK (slot IN ('breakfast', 'lunch', 'supper', 'snack')),
    -- What one plate held: [{productId, name, amount, unit, servings}].
    parts       TEXT NOT NULL,
    per_plate   TEXT NOT NULL,
    -- Plates for people outside the household (guests, neighbors).
    guests      REAL NOT NULL DEFAULT 0 CHECK (guests >= 0),
    notes       TEXT,
    created_at  TEXT NOT NULL,
    modified_at TEXT NOT NULL,
    deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX meal_log_day ON meal_log(eaten_on);

-- Who ate, and how much of a plate: 1 = the plate as built, 0.5 = half of it (a small child).
CREATE TABLE meal_log_plate (
    log_id    TEXT NOT NULL REFERENCES meal_log(id),
    person_id TEXT NOT NULL REFERENCES person(id),
    share     REAL NOT NULL CHECK (share > 0),
    PRIMARY KEY (log_id, person_id)
);

ALTER TABLE stock_reduction ADD COLUMN meal_log_id TEXT REFERENCES meal_log(id);
