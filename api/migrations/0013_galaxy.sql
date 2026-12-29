-- What the players of a campaign did in the galaxy, in order. Who holds what is worked out from it by
-- the `galaxy` crate, and everything that nobody touched comes from the seed of the galaxy.
CREATE TABLE galaxy_entries (
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    -- Counts from 1. Two players who do something at the same moment cannot both get the same one.
    number INTEGER NOT NULL CHECK (number > 0),
    player_id TEXT NOT NULL REFERENCES users (id),
    made_at INTEGER NOT NULL,
    -- A `galaxy::war::Deed` as JSON.
    deed TEXT NOT NULL,
    PRIMARY KEY (campaign_id, number)
) STRICT;
