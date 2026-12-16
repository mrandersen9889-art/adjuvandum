-- Phase 9, simple mode (docs/phase9-intake.md, 2026-11-25).
--
-- A ledger entry may name an item from this household's inventory (a loaned hammer).
-- The item stays in stock and shows "On loan to …" until it is returned. Only the
-- household that owns the item knows which inventory record it is.
ALTER TABLE aid_entry ADD COLUMN product_id TEXT REFERENCES product(id);
-- The receiving household's "Arrived": the one field the other side may set.
ALTER TABLE aid_entry ADD COLUMN arrived_on TEXT;
