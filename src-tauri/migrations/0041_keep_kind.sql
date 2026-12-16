-- Inventory view (the author, 2026-11-25): Perishable and Non-perishable, each by the
-- nine categories. Whether something is perishable is worked out (a dated lot, or food,
-- water or medicine). Whether a non-perishable is used up (fuel, batteries, soap) or kept
-- and reused (tools, equipment) is the household's own tick on the item.
ALTER TABLE product ADD COLUMN keep_kind TEXT CHECK (keep_kind IN ('used_up', 'kept'));
