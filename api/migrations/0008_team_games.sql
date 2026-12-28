-- Games are between kill teams, and a team holds a planet for its faction.
--
-- The sides keep their faction, so that a game says for whom a team fought. Games from before there
-- were teams have only that.

-- Lets the keys below include the faction. A team that has a game then keeps its faction.
CREATE UNIQUE INDEX teams_with_faction ON teams (campaign_id, faction_id, id);

-- SQLite cannot add such keys to a table, nor take away the rule that the factions differ: two teams
-- of the same faction can fight each other. Nothing refers to these two tables, so they are made anew.
CREATE TABLE new_next_games (
    id TEXT NOT NULL PRIMARY KEY,
    -- One at a time.
    campaign_id TEXT NOT NULL UNIQUE REFERENCES campaigns (id),
    planet_id TEXT NOT NULL,
    side_a_id TEXT NOT NULL,
    side_b_id TEXT NOT NULL,
    team_a_id TEXT,
    team_b_id TEXT,
    FOREIGN KEY (campaign_id, planet_id) REFERENCES planets (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_b_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id, team_a_id) REFERENCES teams (campaign_id, faction_id, id),
    FOREIGN KEY (campaign_id, side_b_id, team_b_id) REFERENCES teams (campaign_id, faction_id, id),
    CHECK ((team_a_id IS NULL) = (team_b_id IS NULL)),
    CHECK (team_a_id <> team_b_id)
) STRICT;

INSERT INTO new_next_games (id, campaign_id, planet_id, side_a_id, side_b_id)
SELECT id, campaign_id, planet_id, side_a_id, side_b_id FROM next_games ORDER BY rowid;

DROP TABLE next_games;
ALTER TABLE new_next_games RENAME TO next_games;

CREATE TABLE new_battles (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    planet_id TEXT NOT NULL,
    side_a_id TEXT NOT NULL,
    side_b_id TEXT NOT NULL,
    team_a_id TEXT,
    team_b_id TEXT,
    -- Which side won.
    outcome TEXT NOT NULL,
    -- The faction of the winner, if the winner took the planet with this game.
    new_holder_id TEXT,
    story TEXT NOT NULL,
    reported_by_id TEXT NOT NULL REFERENCES users (id),
    reported_at INTEGER NOT NULL,
    confirmed_by_id TEXT REFERENCES users (id),
    confirmed_at INTEGER,
    FOREIGN KEY (campaign_id, planet_id) REFERENCES planets (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_b_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, side_a_id, team_a_id) REFERENCES teams (campaign_id, faction_id, id),
    FOREIGN KEY (campaign_id, side_b_id, team_b_id) REFERENCES teams (campaign_id, faction_id, id),
    FOREIGN KEY (campaign_id, new_holder_id) REFERENCES factions (campaign_id, id),
    CHECK ((team_a_id IS NULL) = (team_b_id IS NULL)),
    CHECK (team_a_id <> team_b_id),
    CHECK (new_holder_id IS NULL OR outcome <> 'draw'),
    CHECK ((confirmed_by_id IS NULL) = (confirmed_at IS NULL)),
    CHECK (confirmed_by_id <> reported_by_id)
) STRICT;

INSERT INTO new_battles (
    id, campaign_id, planet_id, side_a_id, side_b_id, outcome, new_holder_id, story,
    reported_by_id, reported_at, confirmed_by_id, confirmed_at
)
SELECT
    id, campaign_id, planet_id, side_a_id, side_b_id, outcome, new_holder_id, story,
    reported_by_id, reported_at, confirmed_by_id, confirmed_at
FROM battles ORDER BY rowid;

DROP TABLE battles;
ALTER TABLE new_battles RENAME TO battles;

CREATE INDEX battles_by_campaign ON battles (campaign_id, reported_at);
CREATE INDEX battles_by_first_team ON battles (campaign_id, side_a_id, team_a_id);
CREATE INDEX battles_by_second_team ON battles (campaign_id, side_b_id, team_b_id);

-- The kill team that took the planet for the faction in `controller_id`, if one did.
ALTER TABLE planets ADD COLUMN holding_team_id TEXT REFERENCES teams (id);

CREATE INDEX planets_by_team ON planets (holding_team_id);
