-- Inventory › Fuel & Heating (author, 2026-12-10).
-- Where each burner runs (indoors; indoors, installed and vented to the outside; or outdoors), so its safe combination can be looked up (data/reference/fuel-safety.json), and when the
-- household acknowledged the risk of a combination the sources call unsafe (refused unless acknowledged twice).
ALTER TABLE household_stove ADD COLUMN place TEXT CHECK (place IN ('indoors', 'vented', 'outdoors'));
ALTER TABLE household_stove ADD COLUMN risk_accepted_at TEXT;
-- "Protect the fuel for leaving" on each plan (author, 2026-12-10): NULL follows the default (on for evacuation and
-- for plans whose scenarios last more than 3 days, off for short ones); 1 or 0 is the household's own choice.
ALTER TABLE emergency_plan ADD COLUMN protect_leaving INTEGER CHECK (protect_leaving IN (0, 1));
