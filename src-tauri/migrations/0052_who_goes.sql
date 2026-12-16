-- Readiness › Who goes? (author, 2026-12-01; the volunteer's dilemma, Nordstrom, Introduction to Game
-- Theory, §4.5-4.6). Some errands serve every household on the street: when the lights go out,
-- someone must report it, and each household is tempted to wait for another to go. The household
-- names beforehand who goes, and a backup, so no one waits on a stranger.
CREATE TABLE errand (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  -- Who goes, and the backup: a household member's name or a neighbor's, in words.
  goer        TEXT,
  backup      TEXT,
  notes       TEXT,
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- A starting list. Fixed ids so every device agrees. The household changes or removes any of them.
INSERT INTO errand (id, name, sort, created_at, modified_at) VALUES
  ('e7000000-0000-4000-8000-000000000001', 'Report the outage (power, water or gas) to the utility', 1, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z'),
  ('e7000000-0000-4000-8000-000000000002', 'Check on neighbors who live alone, the elderly and the sick', 2, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z'),
  ('e7000000-0000-4000-8000-000000000003', 'Go to the fire station or shelter for news', 3, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z'),
  ('e7000000-0000-4000-8000-000000000004', 'Carry the news back to the street', 4, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z'),
  ('e7000000-0000-4000-8000-000000000005', 'Gather neighbors to clear the road', 5, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z');
