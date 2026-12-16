-- Library recommendations for Tasks and Goals (approved 2026-11-21): each goal
-- and task carries the skill families (data/reference/skills.json) it draws
-- on, as a JSON array. The same families tag every guide and manual
-- (guide.families, 0012), so a goal or task can list what to read.
ALTER TABLE goal ADD COLUMN families TEXT NOT NULL DEFAULT '[]';
ALTER TABLE task_template ADD COLUMN families TEXT NOT NULL DEFAULT '[]';
