-- What each place is for (author, 2026-12-14: "a location details its function (whether hunkering down or bugging
-- out) and I will allow a location to have more than one purpose - for example the garage of a home could serve
-- both"). Both may be ticked. Kits and vehicles start as bugging out; every other place as hunkering down.
ALTER TABLE location ADD COLUMN for_hunker INTEGER NOT NULL DEFAULT 1 CHECK (for_hunker IN (0, 1));
ALTER TABLE location ADD COLUMN for_bugout INTEGER NOT NULL DEFAULT 0 CHECK (for_bugout IN (0, 1));
UPDATE location SET for_hunker = 0, for_bugout = 1 WHERE kind = 'vehicle' OR id IN (SELECT location_id FROM kit WHERE deleted = 0);
