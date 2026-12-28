-- Lets the key below include `campaign_id`.
CREATE UNIQUE INDEX planets_by_campaign ON planets (campaign_id, id);

-- The Kill Team game that a campaign plays next, if it is planned. The game itself happens on the
-- tabletop, so this only says where, and who fights.
CREATE TABLE next_games (
    id TEXT NOT NULL PRIMARY KEY,
    -- One at a time.
    campaign_id TEXT NOT NULL UNIQUE REFERENCES campaigns (id),
    planet_id TEXT NOT NULL,
    side_a_id TEXT NOT NULL,
    side_b_id TEXT NOT NULL,
    FOREIGN KEY (campaign_id, planet_id) REFERENCES planets (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_b_id) REFERENCES factions (campaign_id, id),
    CHECK (side_a_id <> side_b_id)
) STRICT;
