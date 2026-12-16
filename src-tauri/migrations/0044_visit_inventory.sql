-- Prepare for a visit: an item on the list can be one of our own things from the inventory
-- (author, 2026-11-28: "To bring" and "To promise" should pull from our Inventory listing).
-- How many are on hand is never stored here: it is read from the inventory each time, so the
-- list is always up to date.

ALTER TABLE community_visit_item ADD COLUMN product_id TEXT REFERENCES product(id) ON DELETE SET NULL;
ALTER TABLE community_visit_item ADD COLUMN quantity REAL;
