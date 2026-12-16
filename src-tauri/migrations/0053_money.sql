-- Money in the household's currency (author, 2026-11-30 and 2026-12-01). The household's currency is a
-- setting (household_setting 'currency', US dollars until chosen); an entry paid in another currency
-- carries its ISO 4217 code here. NULL means the household's currency. Amounts stay in cents (minor units).
ALTER TABLE lot ADD COLUMN currency TEXT;
ALTER TABLE shopping_trip ADD COLUMN currency TEXT;
ALTER TABLE task_run ADD COLUMN currency TEXT;
ALTER TABLE gift ADD COLUMN currency TEXT;
-- Repairs gain a cost (parts bought, a repairman's bill), optional like every cost box.
ALTER TABLE repair ADD COLUMN cost_cents INTEGER CHECK (cost_cents >= 0);
ALTER TABLE repair ADD COLUMN currency TEXT;
