-- A goal can belong to several household members (a checklist), not just one
-- person or the whole household. The list rides on the goal row as a JSON
-- array of person ids, so it syncs with the goal; an empty list means the
-- whole household. The old single person_id is copied in and then left unused.

ALTER TABLE goal ADD COLUMN person_ids TEXT NOT NULL DEFAULT '[]';

UPDATE goal SET person_ids = json_array(person_id) WHERE person_id IS NOT NULL;
UPDATE goal SET person_id = NULL;
