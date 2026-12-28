-- The operatives who fought in a game and what became of each, as a JSON list, or nothing if nobody
-- wrote it down. A result is confirmed, corrected and undone as a whole, so they are part of its row.
ALTER TABLE battles ADD COLUMN fighters TEXT;
