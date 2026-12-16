-- How a logged meal was cooked (author, 2026-12-14: "Modify this meal"): the stove, the minutes on the flame and,
-- when ticked, the fuel container it burned from, as JSON. Kept so the meal can be reopened and changed as it was.
ALTER TABLE meal_log ADD COLUMN cooking TEXT;
