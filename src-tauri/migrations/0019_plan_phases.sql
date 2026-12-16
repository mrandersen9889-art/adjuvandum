-- Two phases per plan (2026-11-20, user decision): the plan's "When it hits"
-- steps (steps) and its "Afterward" steps (after_steps), for sudden events
-- whose Test Run lengths count only the aftermath. The starting plans' after
-- steps are filled from data/reference/plans.json once (emergency::ensure_defaults).
ALTER TABLE emergency_plan ADD COLUMN after_steps TEXT NOT NULL DEFAULT '[]';
