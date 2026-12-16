-- One active goal per aim (user request 2026-11-24: the radio goal was listed twice).
--
--   goal.source_key   where a goal came from, when the app suggested it: "testrun:<action key>"
--                     (Hunker-Down "Create Goals"). A later suggestion with the same key, or an
--                     active goal with the same title, is shown as "Goal underway" instead of
--                     becoming a second goal.
ALTER TABLE goal ADD COLUMN source_key TEXT;
