-- The pictures of a lore entry with what they show, as a JSON list, or nothing if it has none. They
-- are part of the row, so that an entry is edited and undone as a whole.
ALTER TABLE lore_entries ADD COLUMN pictures TEXT;

-- What is in the bucket for pictures, where each file has the ID of its row as its name. The row is
-- added before the file and removed after it, so that no file is ever forgotten there.
CREATE TABLE pictures (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    added_by_id TEXT NOT NULL REFERENCES users (id),
    added_at INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    -- When the server noticed that no entry has it. It is removed some time after that.
    unused_since INTEGER
) STRICT;

CREATE INDEX pictures_by_player ON pictures (added_by_id, added_at);
