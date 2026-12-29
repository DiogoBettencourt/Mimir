-- What a lore entry is about, such as planets, kill teams or other entries, as a JSON list, or nothing
-- if it is about none of them. It is part of the row, so that an entry is edited and undone as a whole.
ALTER TABLE lore_entries ADD COLUMN links TEXT;
