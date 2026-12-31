-- The level above campaigns. The campaigns of a War will share its galaxy and its kill teams.
CREATE TABLE wars (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

-- Who plays in a War. Everyone in one of its campaigns does.
CREATE TABLE war_players (
    war_id TEXT NOT NULL REFERENCES wars (id),
    user_id TEXT NOT NULL REFERENCES users (id),
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (war_id, user_id)
) STRICT;

CREATE INDEX war_players_by_user ON war_players (user_id);

-- Each campaign from before gets a War of its own, because two of them can disagree about who holds
-- a planet. The War takes the ID of its campaign, which is random too.
INSERT INTO wars (id, name, created_at) SELECT id, name, created_at FROM campaigns ORDER BY rowid;

INSERT INTO war_players (war_id, user_id, joined_at)
SELECT campaign_id, user_id, joined_at FROM memberships ORDER BY rowid;

-- Every campaign has one. SQLite can only demand that of a new column by rebuilding the table, which
-- almost every other table refers to, so the API sees to it.
ALTER TABLE campaigns ADD COLUMN war_id TEXT REFERENCES wars (id);

UPDATE campaigns SET war_id = id;

-- Also lets keys of other tables include `war_id`.
CREATE UNIQUE INDEX campaigns_by_war ON campaigns (war_id, id);
