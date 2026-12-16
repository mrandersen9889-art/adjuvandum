-- Teaching a skill is a skill, not goods (hand-test 2026-11-30: "Teaching a skill" reached the other
-- household's inventory as a thing to put away under Morale and Enrichment).
--
-- A line on the Prepare list now says what kind of thing it is at the Table, so it is laid down
-- as that kind and never guessed from whether it has an amount. NULL = older lines (still guessed).
ALTER TABLE community_visit_item ADD COLUMN table_kind TEXT CHECK (table_kind IN ('good', 'skill', 'service', 'loan', 'info'));

-- Inventory › Just received: "Not something to keep" (a line received by mistake, or not a thing).
ALTER TABLE exchange_line ADD COLUMN dismissed_on TEXT;
