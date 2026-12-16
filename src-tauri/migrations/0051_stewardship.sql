-- Stewardship (author, 2026-11-30): docs/proposals/stewards-ledger.md, decided in its section 9.
-- See src-tauri/src/stewardship/mod.rs.

-- A count: one place (or every place), or only the vital things (the quick check in an emergency).
CREATE TABLE steward_count (
    id           TEXT PRIMARY KEY,
    location_id  TEXT REFERENCES location(id),
    vital_only   INTEGER NOT NULL DEFAULT 0 CHECK (vital_only IN (0, 1)),
    started_on   TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'posted', 'cancelled')),
    posted_on    TEXT,
    -- Who agreed to post it, in words ("John and Mary").
    posted_by    TEXT,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL
);

-- One line per lot on the shelf: what the records expected when the count began, and what was found.
CREATE TABLE steward_count_line (
    id           TEXT PRIMARY KEY,
    count_id     TEXT NOT NULL REFERENCES steward_count(id) ON DELETE CASCADE,
    lot_id       TEXT NOT NULL REFERENCES lot(id),
    product_id   TEXT NOT NULL REFERENCES product(id),
    location_id  TEXT REFERENCES location(id),
    expected     REAL NOT NULL,
    counted      REAL,
    -- Why it differs: used, moved, miscounted, spoiled, expired, lent, lost, stolen, found, or open
    -- (left open: carried to the next period, nothing changed).
    reason       TEXT CHECK (reason IN ('used', 'moved', 'miscounted', 'spoiled', 'expired', 'lent', 'lost', 'stolen', 'found', 'open')),
    position     INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX steward_count_line_count ON steward_count_line (count_id, position);

-- A closed period: monthly or quarterly, with what the household held and did, fixed.
CREATE TABLE steward_close (
    id           TEXT PRIMARY KEY,
    period_kind  TEXT NOT NULL CHECK (period_kind IN ('monthly', 'quarterly')),
    period_from  TEXT NOT NULL,
    period_to    TEXT NOT NULL,
    closed_on    TEXT NOT NULL,
    closed_by    TEXT NOT NULL,
    -- The heads' own words: what went well, what to change.
    note         TEXT,
    -- The figures at the close (JSON), compared at the next one.
    snapshot     TEXT NOT NULL,
    created_at   TEXT NOT NULL
);

-- Money where costs arise (author, 2026-11-30): a task can cost money each time it is done (fuel bought,
-- a fee, a part), beside the stock it uses (which carries its own cost).
ALTER TABLE task_run ADD COLUMN cost_cents INTEGER CHECK (cost_cents >= 0);
