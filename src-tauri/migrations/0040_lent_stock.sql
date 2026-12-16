-- rebuild: foreign keys off
-- Lent and given through the aid ledger (the author, 2026-11-25): what is out of our hands is
-- not counted in stock.
--
--   lent    a new reason: the stock leaves while it is on loan. When the loan is marked
--           returned, these rows are set deleted, so the stock comes back into the very
--           lots it left (same purchase and expiry dates). Not counted as use.
--   aid_id  which aid-ledger entry a reduction belongs to (lent, or given from inventory).
--
-- SQLite cannot change a CHECK, so the table is rebuilt with its rows copied unchanged;
-- the lot_on_hand view is dropped and made again around it (as in 0021).
DROP VIEW lot_on_hand;

CREATE TABLE stock_reduction_new (
  id          TEXT PRIMARY KEY,
  lot_id      TEXT NOT NULL REFERENCES lot(id),
  quantity    REAL NOT NULL CHECK (quantity > 0),
  reason      TEXT NOT NULL CHECK (reason IN ('used', 'donated', 'spoiled', 'expired', 'broken', 'lost', 'stolen', 'lent')),
  occurred_on TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  gift_id     TEXT REFERENCES gift(id),
  aid_id      TEXT REFERENCES aid_entry(id)
);
INSERT INTO stock_reduction_new (id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id)
  SELECT id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id FROM stock_reduction;
DROP TABLE stock_reduction;
ALTER TABLE stock_reduction_new RENAME TO stock_reduction;
CREATE INDEX stock_reduction_by_lot ON stock_reduction(lot_id);
CREATE INDEX stock_reduction_by_aid ON stock_reduction(aid_id);

CREATE VIEW lot_on_hand AS
SELECT l.*,
       l.quantity - COALESCE((SELECT SUM(r.quantity) FROM stock_reduction r
                              WHERE r.lot_id = l.id AND r.deleted = 0), 0) AS on_hand
FROM lot l WHERE l.deleted = 0;

-- How many were lent or given, when an entry names an inventory item.
ALTER TABLE aid_entry ADD COLUMN quantity REAL CHECK (quantity > 0);
