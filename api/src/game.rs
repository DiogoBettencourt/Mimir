//! The Kill Team game that a campaign plays next.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Result, invalid, not_found};
use crate::secret;
use shared::{ChangeKind, GamePlan, NextGame};
use worker::{D1Database, Request, Response, ResponseBuilder};

/// Finds the next game of the campaign `?1`.
pub const NEXT_GAME: &str = "SELECT * FROM next_games WHERE campaign_id = ?1";

async fn next(database: &D1Database, member: &Member) -> Result<Option<NextGame>> {
    Ok(member.query(database, NEXT_GAME)?.first(None).await?)
}

/// Plans the next game, or changes the plan.
pub async fn plan(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let unusable = || invalid("A game needs a planet and two different factions of this campaign.");
    let plan: GamePlan = request.json().await.map_err(|_| unusable())?;
    let known: Option<i32> = database
        .prepare(
            "SELECT (SELECT count(*) FROM planets WHERE campaign_id = ?1 AND id = ?2)
                 + (SELECT count(*) FROM factions WHERE campaign_id = ?1 AND id IN (?3, ?4)) AS known",
        )
        .bind(&[
            member.campaign_id().into(),
            (&plan.planet_id).into(),
            (&plan.side_a_id).into(),
            (&plan.side_b_id).into(),
        ])?
        .first(Some("known"))
        .await?;
    // The same faction twice counts once.
    if known != Some(3) {
        return Err(unusable());
    }

    let mut fields = Row::new();
    fields.insert("planet_id".to_owned(), plan.planet_id.into());
    fields.insert("side_a_id".to_owned(), plan.side_a_id.into());
    fields.insert("side_b_id".to_owned(), plan.side_b_id.into());
    match next(database, member).await? {
        Some(game) => {
            change::edit(database, member, ChangeKind::NextGame, &game.id, fields).await?;
        }
        None => {
            let id = secret::random()?;
            fields.insert("id".to_owned(), id.clone().into());
            fields.insert("campaign_id".to_owned(), member.campaign_id().into());
            change::add(database, member, ChangeKind::NextGame, &id, fields).await?;
        }
    }
    Ok(ResponseBuilder::new().with_status(204).empty())
}

/// Calls the next game off.
pub async fn call_off(database: &D1Database, member: &Member) -> Result<Response> {
    let game = next(database, member).await?.ok_or_else(not_found)?;
    change::remove(database, member, ChangeKind::NextGame, &game.id).await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}
// Test.
