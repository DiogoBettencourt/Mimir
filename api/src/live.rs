//! What players keep track of while they play the next game, on several phones at once.
//!
//! It is not in the change log, because every tap would bury everything else there. The database
//! deletes it together with the plan, so when the game is reported or called off.

use crate::access::Member;
use crate::error::{Error, Result, invalid, missing};
use shared::{Live, LiveGame};
use worker::{D1Database, Request, Response};

/// How the game stands. The game has to be the planned one, so that a phone that was away does not
/// show or change another one.
pub async fn read(database: &D1Database, member: &Member, game: &str) -> Result<Response> {
    let found: Option<LiveGame> = database
        .prepare(
            "SELECT next_games.id AS game_id, coalesce(live_games.state, '{}') AS state
             FROM next_games LEFT JOIN live_games ON live_games.game_id = next_games.id
             WHERE next_games.id = ?1 AND next_games.campaign_id = ?2",
        )
        .bind(&[game.into(), member.campaign_id().into()])?
        .first(None)
        .await?;
    Ok(Response::from_json(&found.ok_or_else(over)?.state)?)
}

/// Adds a change, and gives how the game stands then. One statement does both, so that changes from
/// two phones at the same time are both kept.
pub async fn change(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    game: &str,
) -> Result<Response> {
    let change: Live = request
        .json()
        .await
        .map_err(|_| invalid("This change cannot be read."))?;
    if let Some(problem) = change.problem() {
        return Err(invalid(problem));
    }
    let change = serde_json::to_string(&change).map_err(worker::Error::from)?;
    let found: Option<LiveGame> = database
        .prepare(
            "INSERT INTO live_games (game_id, state)
             SELECT id, ?3 FROM next_games WHERE id = ?1 AND campaign_id = ?2
             ON CONFLICT (game_id) DO UPDATE SET state = json_patch(state, excluded.state)
             RETURNING game_id, state",
        )
        .bind(&[game.into(), member.campaign_id().into(), change.into()])?
        .first(None)
        .await?;
    Ok(Response::from_json(&found.ok_or_else(over)?.state)?)
}

fn over() -> Error {
    missing("This game is not planned any more. Someone reported it or called it off.")
}
