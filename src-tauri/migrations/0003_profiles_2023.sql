-- Household profiles move to the 2023 National Academies energy equations
-- (spec: "Household profiles", Formulas).
--
-- * Activity level takes the report's four categories:
--     sedentary -> inactive, light -> low_active, active -> active, heavy -> very_active
-- * Pregnancy and breastfeeding are recorded as dates, so the figures update
--   on their own as weeks pass:
--     due_date + prepregnancy_weight_kg     -> gestation week, deposition by BMI
--     breastfeeding + breastfeeding_since   -> months postpartum
--
-- SQLite cannot change a CHECK rule in place, so the table is rebuilt and the
-- rows copied across. Nothing else refers to person by foreign key (links use
-- type + id), so the rebuild is safe.

CREATE TABLE person_new (
  id                     TEXT PRIMARY KEY,
  circle_id              TEXT NOT NULL DEFAULT 'c0000000-0000-4000-8000-000000000001' REFERENCES circle(id),
  name                   TEXT NOT NULL,
  birth_date             TEXT,
  sex                    TEXT CHECK (sex IN ('female', 'male')),
  height_cm              REAL CHECK (height_cm > 0),
  weight_kg              REAL CHECK (weight_kg > 0),
  weight_updated_on      TEXT,
  activity_level         TEXT CHECK (activity_level IN ('inactive', 'low_active', 'active', 'very_active')),
  body_fat_pct           REAL CHECK (body_fat_pct BETWEEN 2 AND 70),
  blood_type             TEXT,
  due_date               TEXT,
  prepregnancy_weight_kg REAL CHECK (prepregnancy_weight_kg > 0),
  breastfeeding          TEXT CHECK (breastfeeding IN ('exclusive', 'partial')),
  breastfeeding_since    TEXT,          -- the baby's birth date
  allergies              TEXT,
  diet_restrictions      TEXT,
  medical_history        TEXT,
  skills_hobbies         TEXT,
  notes                  TEXT,
  created_at             TEXT NOT NULL,
  modified_at            TEXT NOT NULL,
  deleted                INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

INSERT INTO person_new (id, circle_id, name, birth_date, sex, height_cm, weight_kg, weight_updated_on, activity_level,
  body_fat_pct, blood_type, allergies, diet_restrictions, medical_history, skills_hobbies, notes, created_at, modified_at, deleted)
SELECT id, circle_id, name, birth_date, sex, height_cm, weight_kg, weight_updated_on,
  CASE activity_level WHEN 'sedentary' THEN 'inactive' WHEN 'light' THEN 'low_active'
                      WHEN 'active' THEN 'active' WHEN 'heavy' THEN 'very_active' END,
  body_fat_pct, blood_type, allergies, diet_restrictions, medical_history, skills_hobbies, notes, created_at, modified_at, deleted
FROM person;

DROP TABLE person;
ALTER TABLE person_new RENAME TO person;
