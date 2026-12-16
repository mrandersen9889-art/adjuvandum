-- Batch D (2026-11-22): Goals.
--   why          the open "why" beside the Maslow need tier (purpose).
--   anti_vision  what failure looks like; shown beside a goal that slips or is
--                due a check-in, and in the Goals report.
--   target_amount, target_unit   the Measurable part of SMART.
--   measure      where a stock goal's progress is counted from, live:
--                'product:<id>' (on hand of one item, in its unit) or
--                'target:<name>' (a Readiness stock target, e.g. 'target:Water').
--                NULL: progress is entered by hand as before.
-- Tasks get an anti-vision too. The monthly capacity (money and hours) lives in
-- household_setting as goal_capacity_money and goal_capacity_hours.
ALTER TABLE goal ADD COLUMN why TEXT;
ALTER TABLE goal ADD COLUMN anti_vision TEXT;
ALTER TABLE goal ADD COLUMN target_amount REAL CHECK (target_amount IS NULL OR target_amount >= 0);
ALTER TABLE goal ADD COLUMN target_unit TEXT;
ALTER TABLE goal ADD COLUMN measure TEXT;
ALTER TABLE task_template ADD COLUMN anti_vision TEXT;
