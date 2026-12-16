-- One place for meals (audit E1, author 2026-12-11: Fix): food leaves stock only through Inventory › Meals
-- (and the other agreed reasons), never through a Task. Each "Meal or recipe" task becomes a saved meal with
-- the same name, notes and people, its food lines as the meal's parts (one plate holds the planned amount, in
-- containers). The task goes; a meal task that also used non-food stock (fuel, water) stays as a routine
-- with those lines only.
INSERT INTO meal (id, name, notes, person_ids, created_at, modified_at)
  SELECT t.id, t.name, t.notes, t.person_ids, t.created_at, t.modified_at
  FROM task_template t WHERE t.kind = 'meal' AND t.deleted = 0;

INSERT INTO meal_part (id, meal_id, product_id, amount, unit, position)
  SELECT l.id, l.task_id, l.product_id,
         l.planned / COALESCE(NULLIF(json_extract(p.attributes, '$.units_per_package'), 0), 1), 'container', l.position
  FROM task_line l
  JOIN task_template t ON t.id = l.task_id
  JOIN product p ON p.id = l.product_id
  JOIN category c ON c.id = p.category_id
  LEFT JOIN subcategory s ON s.id = p.subcategory_id
  WHERE t.kind = 'meal' AND t.deleted = 0 AND l.deleted = 0 AND l.mode = 'consume' AND l.planned > 0
    AND c.code = 1 AND COALESCE(s.name, '') NOT IN ('Water', 'Filters');

-- Food lines of every task are retired (they now live in the saved meals above, or go through Meals).
UPDATE task_line SET deleted = 1, modified_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  WHERE deleted = 0 AND mode = 'consume' AND product_id IN (
    SELECT p.id FROM product p JOIN category c ON c.id = p.category_id LEFT JOIN subcategory s ON s.id = p.subcategory_id
    WHERE c.code = 1 AND COALESCE(s.name, '') NOT IN ('Water', 'Filters'));

UPDATE task_template SET kind = 'routine', modified_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  WHERE kind = 'meal' AND deleted = 0 AND EXISTS (SELECT 1 FROM task_line l WHERE l.task_id = task_template.id AND l.deleted = 0);
UPDATE task_template SET deleted = 1, modified_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  WHERE kind = 'meal' AND deleted = 0;
