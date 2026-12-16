-- Stale ties count as unsure (user decision 2026-11-24, docs/feedback-2026-11-22.md):
--
--   person.trust_confirmed_on   the last day the household confirmed "would they show up?" by
--                               talking with them. Saving a rating on a contact the household
--                               entered directly counts; someone known only through another
--                               (met_through) needs an explicit "Reconfirmed".
--
-- A "yes" or "likely" with neither a confirmation nor help exchanged in 365 days counts as
-- "unsure" everywhere (people/trust.rs). Existing direct ratings were entered days ago, so
-- they start confirmed on the day they were last saved.
ALTER TABLE person ADD COLUMN trust_confirmed_on TEXT;
UPDATE person SET trust_confirmed_on = substr(modified_at, 1, 10)
 WHERE trust IS NOT NULL AND met_through IS NULL AND deleted = 0;
