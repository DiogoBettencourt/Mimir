-- A code leads into a War. Those that still work lead into the War of their campaign, whose
-- campaigns the player then joins without a code.
ALTER TABLE invites ADD COLUMN war_id TEXT REFERENCES wars (id);

UPDATE invites SET war_id = (SELECT war_id FROM campaigns WHERE id = invites.campaign_id);

DROP INDEX invites_by_campaign;
ALTER TABLE invites DROP COLUMN campaign_id;

-- The codes that still work, for the page of a War.
CREATE INDEX invites_by_war ON invites (war_id);

-- Only players of a War join its campaigns. This is not a key, because the games refer to
-- memberships, and SQLite would have to rebuild all of these tables for it.
CREATE TRIGGER members_play_in_the_war BEFORE INSERT ON memberships
WHEN EXISTS (SELECT 1 FROM campaigns WHERE id = NEW.campaign_id) AND NOT EXISTS (
    SELECT 1 FROM campaigns JOIN war_players ON war_players.war_id = campaigns.war_id
    WHERE campaigns.id = NEW.campaign_id AND war_players.user_id = NEW.user_id
)
BEGIN
    SELECT RAISE(ABORT, 'only players of a War can join its campaigns');
END;
