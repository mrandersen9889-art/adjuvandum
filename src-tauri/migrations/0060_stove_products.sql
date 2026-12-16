-- A stove kept as an Inventory product (author, 2026-12-07: "Both; stoves as products"). Chosen from
-- the stove and fuel table on Create new entry, it is also one of Our stoves; product_id ties the two,
-- and the row follows the product (see inventory::stoves::sync_product).
ALTER TABLE household_stove ADD COLUMN product_id TEXT;
