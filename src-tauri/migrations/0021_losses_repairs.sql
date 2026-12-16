-- Losses and repairs (user decisions 2026-11-20).
--
--   stock_reduction  gains three reasons: broken (beyond repair), lost and
--                    stolen (theft or robbery). SQLite cannot change a CHECK,
--                    so the table is rebuilt with its rows copied unchanged;
--                    the lot_on_hand view is dropped and made again around it.
--   repair           equipment and other goods that are not eaten, set aside
--                    as "needs repair": still owned, not counted as ready
--                    until marked fixed. What a repair used (parts, glue,
--                    fuel) is taken from stock when it is fixed, optionally.
DROP VIEW lot_on_hand;

CREATE TABLE stock_reduction_new (
  id          TEXT PRIMARY KEY,
  lot_id      TEXT NOT NULL REFERENCES lot(id),
  quantity    REAL NOT NULL CHECK (quantity > 0),
  reason      TEXT NOT NULL CHECK (reason IN ('used', 'donated', 'spoiled', 'expired', 'broken', 'lost', 'stolen')),
  occurred_on TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  gift_id     TEXT REFERENCES gift(id)
);
INSERT INTO stock_reduction_new (id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id)
  SELECT id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id FROM stock_reduction;
DROP TABLE stock_reduction;
ALTER TABLE stock_reduction_new RENAME TO stock_reduction;
CREATE INDEX stock_reduction_by_lot ON stock_reduction(lot_id);

CREATE VIEW lot_on_hand AS
SELECT l.*,
       l.quantity - COALESCE((SELECT SUM(r.quantity) FROM stock_reduction r
                              WHERE r.lot_id = l.id AND r.deleted = 0), 0) AS on_hand
FROM lot l WHERE l.deleted = 0;

CREATE TABLE repair (
  id          TEXT PRIMARY KEY,
  product_id  TEXT NOT NULL REFERENCES product(id),
  quantity    REAL NOT NULL CHECK (quantity > 0),
  what_wrong  TEXT,
  since_on    TEXT NOT NULL,
  fixed_on    TEXT,
  fix_notes   TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX repair_by_product ON repair(product_id, fixed_on);
