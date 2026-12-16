-- Phase 8, step 5: monthly check-ins (spec, Systems-thinking review, "What
-- matters": "Short monthly check-ins on morale, health, relationships and
-- faith or meaning, kept as notes beside the numbers"). One per month. Each
-- area has a note and an optional 1-5 rating (5 = going well), so a month that
-- slips shows beside the readiness figures.
CREATE TABLE monthly_checkin (
  id                  TEXT PRIMARY KEY,
  month               TEXT NOT NULL UNIQUE,           -- 'YYYY-MM'
  morale              INTEGER CHECK (morale BETWEEN 1 AND 5),
  morale_note         TEXT,
  health              INTEGER CHECK (health BETWEEN 1 AND 5),
  health_note         TEXT,
  relationships       INTEGER CHECK (relationships BETWEEN 1 AND 5),
  relationships_note  TEXT,
  faith               INTEGER CHECK (faith BETWEEN 1 AND 5),
  faith_note          TEXT,
  created_at          TEXT NOT NULL,
  modified_at         TEXT NOT NULL
);
