-- What players keep track of while they play the next game: wounds, the turn, the score and the
-- mission. It is not part of the campaign's history, so the change log leaves it out, and it goes
-- together with the plan for the game. What should be remembered is in the report.
CREATE TABLE live_games (
    game_id TEXT NOT NULL PRIMARY KEY REFERENCES next_games (id) ON DELETE CASCADE,
    -- As JSON, so that a change from one phone can be merged into it in one step.
    state TEXT NOT NULL CHECK (length(state) <= 50000)
) STRICT;
