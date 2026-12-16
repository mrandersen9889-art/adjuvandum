-- Things added to the shopping trip by hand (audit A1, author 2026-12-11): Readiness's "Add to shopping trip",
-- from the second window. The trip still works out gaps and restocks itself; these join them until bought
-- (finishing a trip that buys the product) or removed.
CREATE TABLE shop_added (
    id          TEXT PRIMARY KEY,
    product_id  TEXT REFERENCES product(id),
    title       TEXT NOT NULL,
    amount      REAL CHECK (amount IS NULL OR amount > 0),
    unit        TEXT NOT NULL DEFAULT '',
    -- Where it was added from, in words ("Readiness: Water, 2 days").
    why         TEXT,
    done        INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
    created_at  TEXT NOT NULL,
    modified_at TEXT NOT NULL,
    deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
