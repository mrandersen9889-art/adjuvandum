-- Library coverage and licensing.
--   families       JSON array: the skill families (data/reference/skills.json) a guide or manual serves,
--                  so the Library can show which skills still lack a manual.
--   commercial_ok  1 when the item may be included in a version of the app that is sold
--                  (public domain, or a license that allows commercial use); 0 when it is free
--                  to share but not to sell (a future "sellable build" leaves these out).
ALTER TABLE guide ADD COLUMN families TEXT NOT NULL DEFAULT '[]';
ALTER TABLE guide ADD COLUMN commercial_ok INTEGER NOT NULL DEFAULT 1 CHECK (commercial_ok IN (0, 1));
