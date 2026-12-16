-- Work agreed at the Table becomes a Task for the household it is done for (author, 2026-11-30);
-- the task knows which line of the exchange it came from, so finishing it marks the work received.
-- (Goals already have source_key.)
ALTER TABLE task_template ADD COLUMN source_key TEXT;
