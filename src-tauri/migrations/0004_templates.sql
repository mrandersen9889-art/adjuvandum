-- Category templates from data/reference/category-templates.json.
--
-- * field_def gains a section (a heading on the entry form) and whether that
--   section starts collapsed (the Micronutrients part, per the spec).
-- * subcategory records where it came from, so a catalog re-import can tidy
--   up its own subcategories without touching the template's or the household's.

ALTER TABLE field_def ADD COLUMN section TEXT;
ALTER TABLE field_def ADD COLUMN collapsed INTEGER NOT NULL DEFAULT 0 CHECK (collapsed IN (0, 1));
ALTER TABLE subcategory ADD COLUMN source TEXT NOT NULL DEFAULT 'catalog' CHECK (source IN ('catalog', 'template', 'household'));
