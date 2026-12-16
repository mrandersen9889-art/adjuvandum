-- Phase 5 hand-test (user decisions, 2026-11-19).
--
-- Circles become tiers, closest first: Household (the family), Extended
-- family, Close friends, Friends, Neighbors, and Parish, town and civic.
-- Parish and Town and civic merge into one tier: their people and gifts move
-- to the parish circle, and the town circle is retired (kept, marked deleted,
-- so old ids still resolve).
--
-- New contact roles: doctor and patient, teacher and student, engineer.

INSERT INTO circle (id, parent_id, name, rank, created_at, modified_at) VALUES
  ('c0000000-0000-4000-8000-000000000007', 'c0000000-0000-4000-8000-000000000002', 'Close friends', 3, '2026-11-19T00:00:00Z', '2026-11-19T00:00:00Z');

UPDATE circle SET parent_id = 'c0000000-0000-4000-8000-000000000007', rank = 4, modified_at = '2026-11-19T00:00:00Z'
  WHERE id = 'c0000000-0000-4000-8000-000000000006';
UPDATE circle SET parent_id = 'c0000000-0000-4000-8000-000000000006', rank = 5, modified_at = '2026-11-19T00:00:00Z'
  WHERE id = 'c0000000-0000-4000-8000-000000000003';
UPDATE circle SET parent_id = 'c0000000-0000-4000-8000-000000000003', rank = 6, name = 'Parish, town and civic', modified_at = '2026-11-19T00:00:00Z'
  WHERE id = 'c0000000-0000-4000-8000-000000000004';
UPDATE circle SET deleted = 1, modified_at = '2026-11-19T00:00:00Z'
  WHERE id = 'c0000000-0000-4000-8000-000000000005';

UPDATE person SET circle_id = 'c0000000-0000-4000-8000-000000000004', modified_at = '2026-11-19T00:00:00Z'
  WHERE circle_id = 'c0000000-0000-4000-8000-000000000005';
UPDATE gift SET circle_id = 'c0000000-0000-4000-8000-000000000004'
  WHERE circle_id = 'c0000000-0000-4000-8000-000000000005';

CREATE TABLE person_relation_new (
  id           TEXT PRIMARY KEY,
  person_id    TEXT NOT NULL REFERENCES person(id),
  other_id     TEXT NOT NULL REFERENCES person(id),
  role         TEXT NOT NULL CHECK (role IN (
                 -- household (migration 0008)
                 'husband', 'wife', 'spouse', 'father', 'mother', 'parent', 'son', 'daughter', 'child',
                 'grandparent', 'grandchild', 'sibling', 'sibling_in_law', 'other_relative',
                 'household_member', 'hosts',
                 -- wider family
                 'uncle', 'aunt', 'aunt_uncle', 'nephew', 'niece', 'niece_nephew', 'cousin',
                 'father_in_law', 'mother_in_law', 'parent_in_law', 'son_in_law', 'daughter_in_law', 'child_in_law',
                 'godfather', 'godmother', 'godparent', 'godson', 'goddaughter', 'godchild',
                 -- outside contacts
                 'friend', 'neighbor', 'professional_associate', 'coworker', 'employer', 'employee',
                 'fellow_parishioner', 'priest', 'parishioner', 'mentor', 'mentee', 'provider', 'client', 'acquaintance',
                 'doctor', 'patient', 'teacher', 'student', 'engineer')),
  member_kind  TEXT CHECK (member_kind IN ('renter', 'boarder', 'caregiver', 'prolonged_visitor', 'other')),
  adopted      INTEGER NOT NULL DEFAULT 0 CHECK (adopted IN (0, 1)),
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
  CHECK (person_id != other_id)
);
INSERT INTO person_relation_new SELECT id, person_id, other_id, role, member_kind, adopted, created_at, modified_at, deleted FROM person_relation;
DROP TABLE person_relation;
ALTER TABLE person_relation_new RENAME TO person_relation;
CREATE INDEX person_relation_by_person ON person_relation(person_id);
