-- The kill teams of the players. Game values stay in KTDash.
CREATE TABLE teams (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL,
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
    UNIQUE (campaign_id, id),
    FOREIGN KEY (campaign_id, faction_id) REFERENCES factions (campaign_id, id),
    FOREIGN KEY (campaign_id, owner_id) REFERENCES memberships (campaign_id, user_id)
) STRICT;

CREATE INDEX teams_by_faction ON teams (campaign_id, faction_id);
CREATE INDEX teams_by_owner ON teams (campaign_id, owner_id);

-- The members of a kill team.
CREATE TABLE operatives (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL,
    team_id TEXT NOT NULL,
    name TEXT NOT NULL,
    -- What the others call them, and what they do in the team. Empty if nobody said.
    nickname TEXT NOT NULL,
    role TEXT NOT NULL,
    story TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (campaign_id, team_id) REFERENCES teams (campaign_id, id)
) STRICT;

CREATE INDEX operatives_by_team ON operatives (campaign_id, team_id);
