-- Giving in one action (user decision 2026-11-20): a gift names the person it
-- went to, when they are a contact, so the same step logs the help on their page.
ALTER TABLE gift ADD COLUMN person_id TEXT REFERENCES person(id);
