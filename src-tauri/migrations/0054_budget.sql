-- Budgets in every resource (author, 2026-11-17 and 2026-11-30; stewards-ledger.md §4): a task run can
-- record the hours it took, so the time-and-labor budget has something to set against. Optional.
ALTER TABLE task_run ADD COLUMN hours REAL CHECK (hours >= 0);
