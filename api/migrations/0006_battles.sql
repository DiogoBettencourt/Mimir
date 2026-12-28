-- The Kill Team games that were played. Another player confirms each report before it counts.
CREATE TABLE battles (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    planet_id TEXT NOT NULL,
    -- Factions, until kill teams exist. Those can get columns of their own next to these, and two
    -- teams may belong to the same faction, so nothing here stops the sides from being the same.
    side_a_id TEXT NOT NULL,
    side_b_id TEXT NOT NULL,
    -- Which side won, not who, so that it stays true when a side is a kill team.
    outcome TEXT NOT NULL,
    -- The faction that took the planet with this game, if one did.
    new_holder_id TEXT,
    story TEXT NOT NULL,
    reported_by_id TEXT NOT NULL REFERENCES users (id),
    reported_at INTEGER NOT NULL,
    confirmed_by_id TEXT REFERENCES users (id),
    confirmed_at INTEGER,
    FOREIGN KEY (campaign_id, planet_id) REFERENCES planets (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_b_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, new_holder_id) REFERENCES factions (campaign_id, id),
    CHECK (new_holder_id IS NULL OR outcome <> 'draw'),
    CHECK ((confirmed_by_id IS NULL) = (confirmed_at IS NULL)),
    CHECK (confirmed_by_id <> reported_by_id)
) STRICT;

CREATE INDEX battles_by_campaign ON battles (campaign_id, reported_at);

-- Changes that were made as one, such as a confirmed result and the new holder of its planet, have
-- the same text here. They are undone as one too.
ALTER TABLE changes ADD COLUMN together_id TEXT;

CREATE INDEX changes_by_together ON changes (together_id) WHERE together_id IS NOT NULL;
