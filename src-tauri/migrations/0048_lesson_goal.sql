-- A lesson received at the Table counts toward a goal (author, 2026-11-30): the goal it was added
-- to, either one made for it or an active goal already working toward the same skill (no duplicates).
ALTER TABLE exchange_line ADD COLUMN goal_id TEXT REFERENCES goal(id) ON DELETE SET NULL;
