-- rebuild: foreign keys off
-- Taking stock, agreed 2026-12-10: every take says where it came from and why. Food goes down only by Meals
-- (snacks too), Giving, Spoiled, Lost, Stolen, Pet food, Traded at the Table and Count correction.
--
--   count_correction  a new reason: the records were wrong, nothing was used (not counted as use).
--   detail            what kind of use, when "used" needs saying more ("pet_food").
--
-- SQLite cannot change a CHECK, so the table is rebuilt with its rows copied unchanged;
-- the lot_on_hand view is dropped and made again around it (as in 0021 and 0040).
DROP VIEW lot_on_hand;

CREATE TABLE stock_reduction_new (
  id          TEXT PRIMARY KEY,
  lot_id      TEXT NOT NULL REFERENCES lot(id),
  quantity    REAL NOT NULL CHECK (quantity > 0),
  reason      TEXT NOT NULL CHECK (reason IN ('used', 'donated', 'spoiled', 'expired', 'broken', 'lost', 'stolen', 'lent', 'count_correction')),
  occurred_on TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  gift_id     TEXT REFERENCES gift(id),
  aid_id      TEXT REFERENCES aid_entry(id),
  meal_log_id TEXT REFERENCES meal_log(id),
  detail      TEXT
);
INSERT INTO stock_reduction_new (id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id, aid_id, meal_log_id)
  SELECT id, lot_id, quantity, reason, occurred_on, notes, created_at, modified_at, deleted, gift_id, aid_id, meal_log_id FROM stock_reduction;
DROP TABLE stock_reduction;
ALTER TABLE stock_reduction_new RENAME TO stock_reduction;
CREATE INDEX stock_reduction_by_lot ON stock_reduction(lot_id);
CREATE INDEX stock_reduction_by_aid ON stock_reduction(aid_id);

CREATE VIEW lot_on_hand AS
SELECT l.*,
       l.quantity - COALESCE((SELECT SUM(r.quantity) FROM stock_reduction r
                              WHERE r.lot_id = l.id AND r.deleted = 0), 0) AS on_hand
FROM lot l WHERE l.deleted = 0;
