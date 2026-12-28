-- Teams have their stats and rules in Mimir now, so they no longer lead to another website.
--
-- The addresses go from the change log too. Undoing a change puts back every column that its entry
-- has, which would fail for one that is gone.
UPDATE changes
SET old = json_remove(old, '$.ktdash'), new = json_remove(new, '$.ktdash')
WHERE kind = 'team';

ALTER TABLE teams DROP COLUMN ktdash;
