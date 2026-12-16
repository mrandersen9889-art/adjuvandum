-- A carrot-family plant from the household's own garden (planted, not wild)
-- can be logged as harvested. Wild ones stay sightings only: the rule is
-- against foraging them, not against growing them. Dangerous plants and
-- anything unidentified are still never harvested.
ALTER TABLE forage_find ADD COLUMN garden_grown INTEGER NOT NULL DEFAULT 0 CHECK (garden_grown IN (0, 1));
