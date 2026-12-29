-- The terrain that the group owns and the missions that are built from it. They belong to no
-- campaign, so that every campaign has the same ones.
CREATE TABLE terrain (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    -- How many there are, where they came from, their shape and their size, as JSON.
    content TEXT NOT NULL,
    -- Counts the changes, so that nobody saves over a change that they have not seen.
    revision INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE missions (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    -- Its board and what the players agree on, as JSON. The pieces on the board name rows of
    -- `terrain`, which the API checks.
    content TEXT NOT NULL,
    revision INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

-- Every change to these two tables, so that players can undo it. The API writes it in the same
-- transaction as the change itself. Rows are never changed.
CREATE TABLE library_changes (
    number INTEGER NOT NULL PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    user_id TEXT NOT NULL REFERENCES users (id),
    made_at INTEGER NOT NULL,
    -- The table, and the ID of the row in it. The row may be gone.
    kind TEXT NOT NULL,
    thing_id TEXT NOT NULL,
    -- The whole row before and after, as JSON. Something added has no row before, and something
    -- removed has none after.
    old TEXT,
    new TEXT,
    -- The change that this one undid, if any.
    undoes_id TEXT REFERENCES library_changes (id),
    CHECK (old IS NOT NULL OR new IS NOT NULL)
) STRICT;

CREATE INDEX library_changes_by_kind ON library_changes (kind, number);

ALTER TABLE next_games ADD COLUMN mission_id TEXT REFERENCES missions (id);
CREATE INDEX next_games_by_mission ON next_games (mission_id);

-- What the group owns. The counts are those of the boxes. No source gives the sizes, so these only
-- hold their place until someone measures the pieces, and say so.
INSERT INTO terrain (id, name, content, revision, created_at, updated_at) VALUES
    ('bunker', 'Bunker', '{"origin":"Kill Team: Armageddon","count":2,"shape":{"kind":"rectangle"},"size":{"width":600,"depth":400,"height":300},"is_measured":false}', 1, 0, 0),
    ('large-ruin', 'Large ruin', '{"origin":"Kill Team: Armageddon","count":1,"shape":{"kind":"l_shape","wall":100},"size":{"width":800,"depth":600,"height":500},"is_measured":false}', 1, 0, 0),
    ('small-ruin', 'Small ruin', '{"origin":"Kill Team: Armageddon","count":2,"shape":{"kind":"l_shape","wall":100},"size":{"width":400,"depth":400,"height":300},"is_measured":false}', 1, 0, 0),
    ('heavy-wreck', 'Heavy wreck', '{"origin":"Kill Team: Armageddon","count":3,"shape":{"kind":"rectangle"},"size":{"width":400,"depth":200,"height":200},"is_measured":false}', 1, 0, 0),
    ('light-wreck', 'Light wreck', '{"origin":"Kill Team: Armageddon","count":3,"shape":{"kind":"rectangle"},"size":{"width":300,"depth":200,"height":100},"is_measured":false}', 1, 0, 0),
    ('light-debris', 'Light debris', '{"origin":"Kill Team: Armageddon","count":4,"shape":{"kind":"circle"},"size":{"width":200,"depth":200,"height":100},"is_measured":false}', 1, 0, 0),
    ('hab-bunker', 'STC Hab-Bunker', '{"origin":"Ultimate Starter Set, 2023","count":1,"shape":{"kind":"rectangle"},"size":{"width":600,"depth":500,"height":400},"is_measured":false}', 1, 0, 0),
    ('stockade', 'Stockade', '{"origin":"Ultimate Starter Set, 2023","count":8,"shape":{"kind":"rectangle"},"size":{"width":500,"depth":100,"height":200},"is_measured":false}', 1, 0, 0);
