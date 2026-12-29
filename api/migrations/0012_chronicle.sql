-- Where a lore entry stands in the chronicle: right after everything that was reported until this
-- time, which is 0 for before the first game. Nothing if it is only in the codex.
ALTER TABLE lore_entries ADD COLUMN chronicle_at INTEGER;
-- Who held a relic and since when, as a JSON list, or nothing if nobody wrote it down.
ALTER TABLE lore_entries ADD COLUMN holders TEXT;
