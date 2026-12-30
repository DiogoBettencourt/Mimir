-- The sign of a faction. It used to follow from the place in the list, which would change once
-- players remove factions. So each one keeps the sign that it has had until now.
ALTER TABLE factions ADD COLUMN sign TEXT NOT NULL DEFAULT 'flame';

UPDATE factions SET sign = (
    SELECT CASE count(*) % 4 WHEN 0 THEN 'flame' WHEN 1 THEN 'lantern' WHEN 2 THEN 'cog' ELSE 'thorns' END
    FROM factions AS earlier
    WHERE earlier.campaign_id = factions.campaign_id AND earlier.rowid < factions.rowid
);
