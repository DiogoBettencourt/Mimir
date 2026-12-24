-- Accounts, campaigns, the map and lore. The matching types are in `shared`.
--
-- - IDs are random text. Numbers that count up would reveal how many hidden rows exist.
-- - Times are whole seconds since 1970, in UTC.
-- - Nothing is deleted along with something else, because the change log could not undo that.
--   Deleting a row that is still in use fails instead.
-- - Keys that include `campaign_id` stop rows of different campaigns from being joined.
-- - Lists of allowed words, such as planet kinds, are checked by the types in `shared`. SQLite
--   can only change a CHECK by rebuilding the whole table.

CREATE TABLE users (
    id TEXT NOT NULL PRIMARY KEY,
    -- Text, because Discord's IDs are too large for a number in JavaScript.
    discord_id TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE campaigns (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    template TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE memberships (
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    user_id TEXT NOT NULL REFERENCES users (id),
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (campaign_id, user_id)
) STRICT;

CREATE INDEX memberships_by_user ON memberships (user_id);

CREATE TABLE factions (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    name TEXT NOT NULL,
    -- As in CSS: #rrggbb.
    colour TEXT NOT NULL,
    UNIQUE (campaign_id, id)
) STRICT;

CREATE TABLE systems (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    name TEXT NOT NULL,
    x REAL NOT NULL,
    y REAL NOT NULL,
    z REAL NOT NULL,
    UNIQUE (campaign_id, id)
) STRICT;

CREATE TABLE planets (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL,
    system_id TEXT NOT NULL,
    -- The faction that controls the planet, if any.
    controller_id TEXT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    seed INTEGER NOT NULL CHECK (seed BETWEEN 0 AND 4294967295),
    -- Relative to the star of the system.
    x REAL NOT NULL,
    y REAL NOT NULL,
    z REAL NOT NULL,
    radius REAL NOT NULL CHECK (radius > 0),
    FOREIGN KEY (campaign_id, system_id) REFERENCES systems (campaign_id, id),
    FOREIGN KEY (campaign_id, controller_id) REFERENCES factions (campaign_id, id)
) STRICT;

CREATE INDEX planets_by_system ON planets (campaign_id, system_id);
CREATE INDEX planets_by_controller ON planets (campaign_id, controller_id);

-- Routes have no direction. The smaller ID comes first, so each pair can exist only once.
CREATE TABLE routes (
    campaign_id TEXT NOT NULL,
    system_a_id TEXT NOT NULL,
    system_b_id TEXT NOT NULL,
    PRIMARY KEY (campaign_id, system_a_id, system_b_id),
    FOREIGN KEY (campaign_id, system_a_id) REFERENCES systems (campaign_id, id),
    FOREIGN KEY (campaign_id, system_b_id) REFERENCES systems (campaign_id, id),
    CHECK (system_a_id < system_b_id)
) STRICT;

CREATE INDEX routes_by_second_system ON routes (campaign_id, system_b_id);

CREATE TABLE lore_entries (
    id TEXT NOT NULL PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id),
    author_id TEXT NOT NULL REFERENCES users (id),
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    visibility TEXT NOT NULL,
    -- The one other player who can see a private entry, if any.
    shared_with_id TEXT REFERENCES users (id),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (shared_with_id IS NULL OR (visibility = 'private' AND shared_with_id <> author_id))
) STRICT;

CREATE INDEX lore_entries_by_campaign ON lore_entries (campaign_id);
