-- The mission that a battle was played with, as it was then: a `shared::PlayedMission` as JSON, with
-- the pieces on its board. It points at nothing, so later changes to missions and terrain leave it
-- alone. Lists only need its name.
ALTER TABLE battles ADD COLUMN mission_name TEXT;
ALTER TABLE battles ADD COLUMN mission TEXT CHECK ((mission IS NULL) = (mission_name IS NULL));
