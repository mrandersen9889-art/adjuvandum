-- Phase 10, kids' mode (author, 2026-12-02): a task can be someone's chore.
-- JSON array of household member ids, like goal.person_ids. Empty = nobody's in particular.
ALTER TABLE task_template ADD COLUMN person_ids TEXT NOT NULL DEFAULT '[]';
