-- The kind of ships that a kill team comes with, which the map shows over the planet of its game.
ALTER TABLE teams ADD COLUMN ships TEXT NOT NULL DEFAULT 'cathedral';
