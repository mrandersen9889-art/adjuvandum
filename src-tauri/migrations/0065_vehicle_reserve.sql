-- Fuel kept back for leaving (author, 2026-12-08: gasoline "can also be used for driving purposes ... I just want
-- to be sure we have place recorded to hold gasoline for as many purposes as it can serve"). Held back from the
-- stored fuel of the vehicle's kind, so stoves, heaters, lights and the generator draw only on the rest.
--   none:  nothing kept back
--   fill:  enough to fill the tank from its usual fill
--   miles: enough to drive reserve_miles, counting the fuel already in the tank
ALTER TABLE vehicle ADD COLUMN reserve TEXT NOT NULL DEFAULT 'none' CHECK (reserve IN ('none', 'fill', 'miles'));
ALTER TABLE vehicle ADD COLUMN reserve_miles REAL CHECK (reserve_miles IS NULL OR reserve_miles > 0);
