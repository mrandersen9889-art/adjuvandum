-- Goal check-ins (2026-11-19, user decision): one rhythm for every goal, every
-- two weeks or monthly (household_setting 'goal_checkin_days': 14 or 30),
-- counted from each goal's start date. The last check-in is kept per goal.
ALTER TABLE goal ADD COLUMN last_checkin TEXT;
