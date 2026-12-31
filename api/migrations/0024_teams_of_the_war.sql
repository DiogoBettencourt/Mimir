-- Factions, kill teams and operatives belong to the War, so that they carry over to each of its
-- campaigns. The games stay in their campaign. They also say in which War that is, so that the
-- database refuses a game with a kill team of another War.
--
-- The new tables refer to each other by their new names, and SQLite renames that with them.
CREATE TABLE new_factions (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL REFERENCES wars (id),
    name TEXT NOT NULL,
    -- As in CSS: #rrggbb.
    colour TEXT NOT NULL,
    sign TEXT NOT NULL DEFAULT 'flame',
    -- A picture that shows instead of the sign, if it has one. The sign stays, so that it comes back
    -- without the picture.
    icon TEXT,
    UNIQUE (war_id, id)
) STRICT;

CREATE TABLE new_teams (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL,
    -- The faction that it fights for.
    faction_id TEXT NOT NULL,
    -- The player who leads it.
    owner_id TEXT NOT NULL,
    name TEXT NOT NULL,
    -- What it is on the tabletop, in the words of the player. Empty if they did not say.
    kind TEXT NOT NULL,
    -- The address of its roster in KTDash, if it has one.
    ktdash TEXT,
    story TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    sheet_id TEXT REFERENCES sheets (id),
    -- The kind of ships that it comes with, which the map shows over the planet of its game.
    ships TEXT NOT NULL DEFAULT 'cathedral',
    UNIQUE (war_id, id),
    FOREIGN KEY (war_id, faction_id) REFERENCES new_factions (war_id, id),
    FOREIGN KEY (war_id, owner_id) REFERENCES war_players (war_id, user_id)
) STRICT;

CREATE TABLE new_operatives (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL,
    team_id TEXT NOT NULL,
    name TEXT NOT NULL,
    -- What the others call them, and what they do in the team. Empty if nobody said.
    nickname TEXT NOT NULL,
    role TEXT NOT NULL,
    story TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    -- Their entry in the sheet of the team, if a player chose one.
    profile_id TEXT,
    FOREIGN KEY (war_id, team_id) REFERENCES new_teams (war_id, id)
) STRICT;

CREATE TABLE new_next_games (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL,
    campaign_id TEXT NOT NULL,
    -- The address of a planet in the galaxy.
    place TEXT NOT NULL,
    -- The order means nothing. The smaller ID comes first, so each two players have one at a time.
    player_a_id TEXT NOT NULL,
    team_a_id TEXT NOT NULL,
    player_b_id TEXT NOT NULL,
    team_b_id TEXT NOT NULL,
    mission_id TEXT REFERENCES missions (id),
    UNIQUE (campaign_id, player_a_id, player_b_id),
    FOREIGN KEY (war_id, campaign_id) REFERENCES campaigns (war_id, id),
    FOREIGN KEY (campaign_id, player_a_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, player_b_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (war_id, team_a_id) REFERENCES new_teams (war_id, id),
    FOREIGN KEY (war_id, team_b_id) REFERENCES new_teams (war_id, id),
    CHECK (player_a_id < player_b_id)
) STRICT;

CREATE TABLE new_battles (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL,
    campaign_id TEXT NOT NULL,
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
    -- The mission that it was played with, as it was then: a `shared::PlayedMission` as JSON. Lists
    -- only need its name.
    mission_name TEXT,
    mission TEXT,
    FOREIGN KEY (war_id, campaign_id) REFERENCES campaigns (war_id, id),
    FOREIGN KEY (campaign_id, player_a_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (campaign_id, player_b_id) REFERENCES memberships (campaign_id, user_id),
    FOREIGN KEY (war_id, team_a_id) REFERENCES new_teams (war_id, id),
    FOREIGN KEY (war_id, team_b_id) REFERENCES new_teams (war_id, id),
    CHECK (player_a_id <> player_b_id),
    CHECK ((confirmed_by_id IS NULL) = (confirmed_at IS NULL)),
    CHECK (confirmed_by_id <> reported_by_id),
    CHECK ((mission IS NULL) = (mission_name IS NULL))
) STRICT;

INSERT INTO new_factions (id, war_id, name, colour, sign, icon)
SELECT one.id, campaigns.war_id, one.name, one.colour, one.sign, one.icon
FROM factions AS one JOIN campaigns ON campaigns.id = one.campaign_id ORDER BY one.rowid;

INSERT INTO new_teams (
    id, war_id, faction_id, owner_id, name, kind, ktdash, story, created_at, sheet_id, ships
)
SELECT
    one.id, campaigns.war_id, one.faction_id, one.owner_id, one.name, one.kind, one.ktdash,
    one.story, one.created_at, one.sheet_id, one.ships
FROM teams AS one JOIN campaigns ON campaigns.id = one.campaign_id ORDER BY one.rowid;

INSERT INTO new_operatives (
    id, war_id, team_id, name, nickname, role, story, created_at, profile_id
)
SELECT
    one.id, campaigns.war_id, one.team_id, one.name, one.nickname, one.role, one.story,
    one.created_at, one.profile_id
FROM operatives AS one JOIN campaigns ON campaigns.id = one.campaign_id ORDER BY one.rowid;

INSERT INTO new_next_games (
    id, war_id, campaign_id, place, player_a_id, team_a_id, player_b_id, team_b_id, mission_id
)
SELECT
    one.id, campaigns.war_id, one.campaign_id, one.place, one.player_a_id, one.team_a_id,
    one.player_b_id, one.team_b_id, one.mission_id
FROM next_games AS one JOIN campaigns ON campaigns.id = one.campaign_id ORDER BY one.rowid;

INSERT INTO new_battles (
    id, war_id, campaign_id, place, player_a_id, team_a_id, player_b_id, team_b_id, outcome, story,
    fighters, reported_by_id, reported_at, confirmed_by_id, confirmed_at, mission_name, mission
)
SELECT
    one.id, campaigns.war_id, one.campaign_id, one.place, one.player_a_id, one.team_a_id,
    one.player_b_id, one.team_b_id, one.outcome, one.story, one.fighters, one.reported_by_id,
    one.reported_at, one.confirmed_by_id, one.confirmed_at, one.mission_name, one.mission
FROM battles AS one JOIN campaigns ON campaigns.id = one.campaign_id ORDER BY one.rowid;

-- What refers to another table goes before it.
DROP TABLE battles;
DROP TABLE next_games;
DROP TABLE operatives;
DROP TABLE teams;
DROP TABLE factions;

ALTER TABLE new_factions RENAME TO factions;
ALTER TABLE new_teams RENAME TO teams;
ALTER TABLE new_operatives RENAME TO operatives;
ALTER TABLE new_next_games RENAME TO next_games;
ALTER TABLE new_battles RENAME TO battles;

CREATE INDEX teams_by_faction ON teams (war_id, faction_id);
CREATE INDEX teams_by_owner ON teams (war_id, owner_id);
CREATE INDEX teams_by_sheet ON teams (sheet_id);
CREATE INDEX operatives_by_team ON operatives (war_id, team_id);
CREATE INDEX next_games_by_first_team ON next_games (war_id, team_a_id);
CREATE INDEX next_games_by_second_team ON next_games (war_id, team_b_id);
CREATE INDEX next_games_by_mission ON next_games (mission_id);
CREATE INDEX battles_by_campaign ON battles (campaign_id, reported_at);
CREATE INDEX battles_by_first_team ON battles (war_id, team_a_id);
CREATE INDEX battles_by_second_team ON battles (war_id, team_b_id);

-- The log has whole rows, which have to match the tables for an undo.
UPDATE changes SET
    old = json_remove(json_set(old, '$.war_id',
        (SELECT war_id FROM campaigns WHERE id = changes.campaign_id)), '$.campaign_id'),
    new = json_remove(json_set(new, '$.war_id',
        (SELECT war_id FROM campaigns WHERE id = changes.campaign_id)), '$.campaign_id')
WHERE kind IN ('faction', 'team', 'operative');

UPDATE changes SET
    old = json_set(old, '$.war_id', (SELECT war_id FROM campaigns WHERE id = changes.campaign_id)),
    new = json_set(new, '$.war_id', (SELECT war_id FROM campaigns WHERE id = changes.campaign_id))
WHERE kind IN ('next_game', 'battle');
