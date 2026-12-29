-- The galaxy is the map of every campaign, and players hold its planets.
--
-- Nobody has played on the maps from before that, so their planets go, with the games on them. The
-- log goes too, because its entries would bring such planets and games back.

UPDATE lore_entries SET links = (
    SELECT json_group_array(json(link.value)) FROM json_each(lore_entries.links) AS link
    WHERE link.value ->> 'kind' <> 'planet'
) WHERE links IS NOT NULL;

DELETE FROM changes;
DROP TABLE next_games;
DROP TABLE battles;
DROP TABLE planets;
DROP TABLE routes;
DROP TABLE systems;
DROP TABLE galaxy_entries;
-- A team that has games no longer has to keep its faction.
DROP INDEX teams_with_faction;

-- The games that players want to play next. The games themselves happen on the tabletop, so this
-- only says where, and who fights.
CREATE TABLE next_games (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    -- The address of a planet in the galaxy.
    place TEXT NOT NULL,
    -- The order means nothing. The smaller ID comes first, so each two players have one at a time.
    player_a_id TEXT NOT NULL,
    team_a_id TEXT NOT NULL,
    player_b_id TEXT NOT NULL,
    team_b_id TEXT NOT NULL,
    UNIQUE (campaign_id, player_a_id, player_b_id),
    FOREIGN KEY (campaign_id, player_a_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, player_b_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, team_a_id) REFERENCES teams (campaign_id, id),
    FOREIGN KEY (campaign_id, team_b_id) REFERENCES teams (campaign_id, id),
    CHECK (player_a_id < player_b_id)
) STRICT;

CREATE INDEX next_games_by_first_team ON next_games (campaign_id, team_a_id);
CREATE INDEX next_games_by_second_team ON next_games (campaign_id, team_b_id);

-- The Kill Team games that were played. Another player confirms each report before it counts.
CREATE TABLE battles (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    place TEXT NOT NULL,
    -- Who led the two teams then. A team can get another player later.
    player_a_id TEXT NOT NULL,
    team_a_id TEXT NOT NULL,
    player_b_id TEXT NOT NULL,
    team_b_id TEXT NOT NULL,
    -- Which side won.
    outcome TEXT NOT NULL,
    story TEXT NOT NULL,
    -- The operatives who fought and what became of each, as a JSON list, or nothing if nobody wrote
    -- it down.
    fighters TEXT,
    reported_by_id TEXT NOT NULL REFERENCES users (id),
    reported_at INTEGER NOT NULL,
    confirmed_by_id TEXT REFERENCES users (id),
    confirmed_at INTEGER,
    FOREIGN KEY (campaign_id, player_a_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, player_b_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, team_a_id) REFERENCES teams (campaign_id, id),
    FOREIGN KEY (campaign_id, team_b_id) REFERENCES teams (campaign_id, id),
    CHECK (player_a_id <> player_b_id),
    CHECK ((confirmed_by_id IS NULL) = (confirmed_at IS NULL)),
    CHECK (confirmed_by_id <> reported_by_id)
) STRICT;

CREATE INDEX battles_by_campaign ON battles (campaign_id, reported_at);
CREATE INDEX battles_by_first_team ON battles (campaign_id, team_a_id);
CREATE INDEX battles_by_second_team ON battles (campaign_id, team_b_id);

-- What the players of a campaign did in the galaxy, in order, with the games that count. Who holds
-- what is worked out from it by the `galaxy` crate, and everything that nobody touched comes from
-- the seed of the galaxy.
CREATE TABLE galaxy_entries (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    -- Two players who do something at the same moment cannot both get the same one.
    number INTEGER NOT NULL CHECK (number > 0),
    player_id TEXT NOT NULL REFERENCES users (id),
    made_at INTEGER NOT NULL,
    -- A `galaxy::war::Deed` as JSON.
    deed TEXT NOT NULL,
    UNIQUE (campaign_id, number)
) STRICT;
