-- The galaxy belongs to the War, so that everything in it counts in all campaigns. Each entry still
-- says in which campaign it happened.
CREATE TABLE new_galaxy_entries (
    id TEXT NOT NULL PRIMARY KEY,
    war_id TEXT NOT NULL,
    campaign_id TEXT NOT NULL,
    -- Two players who do something at the same moment cannot both get the same one.
    number INTEGER NOT NULL CHECK (number > 0),
    player_id TEXT NOT NULL REFERENCES users (id),
    made_at INTEGER NOT NULL,
    -- A `galaxy::war::Deed` as JSON.
    deed TEXT NOT NULL,
    UNIQUE (war_id, number),
    FOREIGN KEY (war_id, campaign_id) REFERENCES campaigns (war_id, id)
) STRICT;

-- Every campaign now says where it began, before anything else. Until now, that was the home of the
-- setting it has, or else the usual one. Whoever was in the campaign first counts as who began it.
INSERT INTO new_galaxy_entries (id, war_id, campaign_id, number, player_id, made_at, deed)
SELECT lower(hex(randomblob(16))), campaigns.war_id, campaigns.id, 1, (
    SELECT user_id FROM memberships WHERE campaign_id = campaigns.id ORDER BY joined_at, rowid LIMIT 1
), campaigns.created_at, json_object('type', 'begin', 'system', coalesce((
    SELECT landmark.value ->> 'address'
    FROM (
        SELECT entry.deed FROM galaxy_entries AS entry
        WHERE entry.campaign_id = campaigns.id AND entry.deed ->> 'type' = 'setting'
        ORDER BY entry.number DESC LIMIT 1
    ) AS latest, json_each(latest.deed, '$.setting.landmarks') AS landmark
    WHERE landmark.value ->> 'name' = latest.deed ->> '$.setting.home'
    LIMIT 1
), 'DBBJ-009P-P00E'))
FROM campaigns
WHERE EXISTS (SELECT 1 FROM memberships WHERE campaign_id = campaigns.id);

INSERT INTO new_galaxy_entries (id, war_id, campaign_id, number, player_id, made_at, deed)
SELECT entry.id, campaigns.war_id, entry.campaign_id, entry.number + 1, entry.player_id, entry.made_at, entry.deed
FROM galaxy_entries AS entry JOIN campaigns ON campaigns.id = entry.campaign_id
ORDER BY entry.rowid;

DROP TABLE galaxy_entries;

ALTER TABLE new_galaxy_entries RENAME TO galaxy_entries;

-- The log has whole rows, which have to match the table for an undo.
UPDATE changes SET
    old = json_set(old, '$.number', CAST(old ->> 'number' AS INTEGER) + 1,
        '$.war_id', (SELECT war_id FROM campaigns WHERE id = changes.campaign_id)),
    new = json_set(new, '$.number', CAST(new ->> 'number' AS INTEGER) + 1,
        '$.war_id', (SELECT war_id FROM campaigns WHERE id = changes.campaign_id))
WHERE kind = 'deed';

-- Every campaign has a War. The column cannot demand it without rebuilding a table that almost every
-- other one refers to.
CREATE TRIGGER campaigns_start_with_a_war BEFORE INSERT ON campaigns WHEN NEW.war_id IS NULL
BEGIN
    SELECT RAISE(ABORT, 'a campaign needs a War');
END;

CREATE TRIGGER campaigns_keep_a_war BEFORE UPDATE OF war_id ON campaigns WHEN NEW.war_id IS NULL
BEGIN
    SELECT RAISE(ABORT, 'a campaign needs a War');
END;
