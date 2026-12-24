-- Every change to a campaign, so that players can undo it and the map can be replayed.
--
-- The API writes it in the same transaction as the change itself. Rows are never changed.
CREATE TABLE changes (
    -- The order of the changes. It never leaves the server, because gaps in it would show that
    -- there are hidden changes.
    number INTEGER NOT NULL PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    -- Who made it.
    user_id TEXT NOT NULL REFERENCES users (id),
    made_at INTEGER NOT NULL,
    -- What was changed. The thing may be gone, so this cannot be a foreign key.
    kind TEXT NOT NULL,
    thing_id TEXT NOT NULL,
    -- The whole row before and after, as JSON. Something added has no row before, and something
    -- removed has none after.
    old TEXT,
    new TEXT,
    -- The change that this one undid, if any.
    undoes_id TEXT REFERENCES changes (id),
    CHECK (old IS NOT NULL OR new IS NOT NULL)
) STRICT;

CREATE INDEX changes_by_campaign ON changes (campaign_id, number);
CREATE INDEX changes_by_thing ON changes (campaign_id, kind, thing_id, number);
