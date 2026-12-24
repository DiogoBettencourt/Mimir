-- What players write about their campaign.
ALTER TABLE campaigns ADD COLUMN description TEXT NOT NULL DEFAULT '';

-- The campaign that a code leads into, if any. Such a code also admits a new account.
ALTER TABLE invites ADD COLUMN campaign_id TEXT REFERENCES campaigns (id);

CREATE INDEX invites_by_campaign ON invites (campaign_id);
