-- The stats and rules of kinds of kill teams, which players fill in themselves. A sheet belongs to
-- a player instead of a campaign, so that teams in every campaign can use it.
CREATE TABLE sheets (
    id TEXT NOT NULL PRIMARY KEY,
    -- The player who filled it in.
    owner_id TEXT NOT NULL REFERENCES users (id),
    name TEXT NOT NULL,
    -- Its operatives and rules, as JSON. They are saved and brought back as a whole.
    content TEXT NOT NULL,
    -- Counts the changes, so that nobody saves over a change that they have not seen.
    revision INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    -- When its owner removed it. The change log of a campaign does not have sheets, so the row
    -- stays, and the owner can bring it back.
    removed_at INTEGER
) STRICT;

CREATE INDEX sheets_by_owner ON sheets (owner_id);

-- Sheets as they were before their latest changes, so that players can go back.
CREATE TABLE sheet_versions (
    sheet_id TEXT NOT NULL REFERENCES sheets (id),
    revision INTEGER NOT NULL,
    name TEXT NOT NULL,
    content TEXT NOT NULL,
    -- When it was saved like this.
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (sheet_id, revision)
) STRICT;

ALTER TABLE teams ADD COLUMN sheet_id TEXT REFERENCES sheets (id);
CREATE INDEX teams_by_sheet ON teams (sheet_id);

-- The entry with the stats of the operative. It is inside the content of the sheet, so this cannot
-- be a foreign key, and the entry can be gone.
ALTER TABLE operatives ADD COLUMN profile_id TEXT;
