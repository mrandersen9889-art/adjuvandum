-- The Table: the record of an exchange agreed at the table (docs/features/exchange-table.md, §9 and §12).
--
-- One row per exchange agreed at the Table, frozen when both households accepted it. Both
-- households hold the same record (the same lines, the same ids, the same closing number); what
-- is only ours (which inventory item, a reason for giving below the floor, private notes) is
-- never sent. The aid ledger entry a line makes uses the line's own id, so both ledgers match.

CREATE TABLE exchange (
    id            TEXT PRIMARY KEY,
    peer_id       TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    mode          TEXT NOT NULL DEFAULT 'live' CHECK (mode IN ('live')),
    -- agreed → completed when every line is handed over; cancelled (with a reason) before that.
    status        TEXT NOT NULL CHECK (status IN ('agreed', 'completed', 'cancelled')),
    on_date       TEXT NOT NULL,
    -- The six-digit number both screens showed, and the digest it comes from.
    number        TEXT NOT NULL,
    digest        TEXT NOT NULL,
    -- Who accepted, each side, in words.
    our_by        TEXT NOT NULL,
    their_by      TEXT NOT NULL,
    -- Their signed acceptance, exactly as it arrived (sealed and signed with their key).
    their_seal    TEXT NOT NULL,
    -- The frozen record both sides agreed (canonical JSON; the digest is of this).
    record        TEXT NOT NULL,
    notes         TEXT,
    review_note   TEXT,
    cancel_reason TEXT,
    completed_on  TEXT,
    created_at    TEXT NOT NULL,
    modified_at   TEXT NOT NULL
);
CREATE INDEX exchange_peer ON exchange (peer_id, on_date);

CREATE TABLE exchange_line (
    id            TEXT PRIMARY KEY,
    exchange_id   TEXT NOT NULL REFERENCES exchange(id) ON DELETE CASCADE,
    -- Who gives it: this household ('ours') or the other ('theirs').
    giver         TEXT NOT NULL CHECK (giver IN ('ours', 'theirs')),
    kind          TEXT NOT NULL CHECK (kind IN ('good', 'skill', 'service', 'loan', 'info')),
    what          TEXT NOT NULL,
    quantity      REAL,
    unit          TEXT,
    -- A loan's date due back; when a lesson or work is to happen.
    due           TEXT,
    -- What the receiving household should know: expiry, cautions, look-alike warning, the information itself.
    details       TEXT,
    category_code INTEGER,
    subcategory   TEXT,
    expires_on    TEXT,
    -- Ours only: the inventory item it comes from, and why we gave it below the 3-month floor.
    product_id    TEXT REFERENCES product(id) ON DELETE SET NULL,
    floor_reason  TEXT,
    handed_on     TEXT,
    -- The receiver's side: it arrived, and the inventory item it became.
    arrived_on    TEXT,
    added_product_id TEXT REFERENCES product(id) ON DELETE SET NULL,
    position      INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX exchange_line_exchange ON exchange_line (exchange_id, position);

-- Every change at the table and after: who changed what, and when.
CREATE TABLE exchange_history (
    id           TEXT PRIMARY KEY,
    exchange_id  TEXT NOT NULL REFERENCES exchange(id) ON DELETE CASCADE,
    at           TEXT NOT NULL,
    text         TEXT NOT NULL
);
CREATE INDEX exchange_history_exchange ON exchange_history (exchange_id, at);
