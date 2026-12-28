//! The Kill Team game that a campaign plays next, and the reports of those that were played.

use crate::access::Member;
use crate::change::{self, Row, Step};
use crate::error::{Result, conflict, invalid, not_found};
use crate::{now, secret};
use serde_json::Value;
use shared::{Battle, BattleReport, ChangeKind, GamePlan, NextGame, Planet};
use worker::{D1Database, Request, Response, ResponseBuilder};

/// Finds the next game of the campaign `?1`.
pub const NEXT_GAME: &str = "SELECT * FROM next_games WHERE campaign_id = ?1";

/// Finds the reported games of the campaign `?1`, the latest first.
pub const BATTLES: &str =
    "SELECT * FROM battles WHERE campaign_id = ?1 ORDER BY reported_at DESC, rowid DESC";

async fn next(database: &D1Database, member: &Member) -> Result<Option<NextGame>> {
    Ok(member.query(database, NEXT_GAME)?.first(None).await?)
}

/// Whether the campaign has this planet and these two factions, and they are not the same.
async fn are_known(
    database: &D1Database,
    member: &Member,
    [planet, one, other]: [&String; 3],
) -> Result<bool> {
    let known: Option<i32> = database
        .prepare(
            "SELECT (SELECT count(*) FROM planets WHERE campaign_id = ?1 AND id = ?2)
                 + (SELECT count(*) FROM factions WHERE campaign_id = ?1 AND id IN (?3, ?4)) AS known",
        )
        .bind(&[
            member.campaign_id().into(),
            planet.into(),
            one.into(),
            other.into(),
        ])?
        .first(Some("known"))
        .await?;
    // The same faction twice counts once.
    Ok(known == Some(3))
}

/// Plans the next game, or changes the plan.
pub async fn plan(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let unusable = || invalid("A game needs a planet and two different factions of this campaign.");
    let plan: GamePlan = request.json().await.map_err(|_| unusable())?;
    if !are_known(
        database,
        member,
        [&plan.planet_id, &plan.side_a_id, &plan.side_b_id],
    )
    .await?
    {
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
            let step = Step::add(ChangeKind::NextGame, &id, fields);
            change::apply(database, member, vec![step]).await?;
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

/// Reads a report from a request, and turns it into the columns that a player decides about.
async fn reported(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<(BattleReport, Row)> {
    let unusable =
        || invalid("A result needs a planet, two factions of this campaign and a winner.");
    let report: BattleReport = request.json().await.map_err(|_| unusable())?;
    if let Some(problem) = report.problem() {
        return Err(invalid(problem));
    }
    let things = [&report.planet_id, &report.side_a_id, &report.side_b_id];
    if !are_known(database, member, things).await? {
        return Err(unusable());
    }
    let planet = change::row(database, member, ChangeKind::Planet, &report.planet_id).await?;
    let planet: Planet = record(planet.ok_or_else(unusable)?)?;

    let mut fields = Row::new();
    let mut set = |name: &str, value: Value| fields.insert(name.to_owned(), value);
    set("planet_id", report.planet_id.clone().into());
    set("side_a_id", report.side_a_id.clone().into());
    set("side_b_id", report.side_b_id.clone().into());
    let outcome = serde_json::to_value(report.outcome).map_err(worker::Error::from)?;
    set("outcome", outcome);
    let new_holder = report.new_holder(planet.controller_id.as_deref());
    set("new_holder_id", new_holder.into());
    set("story", report.story.trim().into());
    set("reported_by_id", member.user_id().into());
    Ok((report, fields))
}

fn record<T: serde::de::DeserializeOwned>(row: Row) -> Result<T> {
    Ok(serde_json::from_value(Value::Object(row)).map_err(worker::Error::from)?)
}

/// Finds a game with its row, so that a change can be decided on exactly what was read.
async fn find(database: &D1Database, member: &Member, id: &str) -> Result<(Battle, Row)> {
    let row = change::row(database, member, ChangeKind::Battle, id).await?;
    let row = row.ok_or_else(not_found)?;
    Ok((record(row.clone())?, row))
}

fn only_unconfirmed(battle: &Battle) -> Result<()> {
    match battle.is_confirmed() {
        true => Err(conflict(
            "This result is confirmed. Take the confirmation back first.",
        )),
        false => Ok(()),
    }
}

/// Reports a game that was played. It ends the plan for that game, but changes nothing else until
/// another player confirms it.
pub async fn report(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let (report, mut fields) = reported(request, database, member).await?;
    let id = secret::random()?;
    fields.insert("id".to_owned(), id.clone().into());
    fields.insert("campaign_id".to_owned(), member.campaign_id().into());
    fields.insert("reported_at".to_owned(), now().into());
    fields.insert("confirmed_by_id".to_owned(), Value::Null);
    fields.insert("confirmed_at".to_owned(), Value::Null);
    let battle: Battle = record(fields.clone())?;
    let mut steps = vec![Step::add(ChangeKind::Battle, &id, fields)];
    if let Some(plan) = next(database, member).await?
        && report.ends(&plan)
        && let Some(row) = change::row(database, member, ChangeKind::NextGame, &plan.id).await?
    {
        steps.push(Step::remove(ChangeKind::NextGame, &plan.id, row));
    }
    change::apply(database, member, steps).await?;
    Ok(Response::from_json(&battle)?)
}

/// Corrects a report that nobody has confirmed. Any player can do that, and it is then their word,
/// so someone else has to confirm it.
pub async fn correct(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    only_unconfirmed(&battle)?;
    let (_, fields) = reported(request, database, member).await?;
    if let Some(step) = Step::edit(ChangeKind::Battle, id, row, fields) {
        change::apply(database, member, vec![step]).await?;
    }
    Ok(ResponseBuilder::new().with_status(204).empty())
}

/// Removes a report that nobody has confirmed.
pub async fn withdraw(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    only_unconfirmed(&battle)?;
    let step = Step::remove(ChangeKind::Battle, id, row);
    change::apply(database, member, vec![step]).await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}

/// Confirms a report, which gives the planet its new holder. The player sends the report as they
/// saw it, so that nobody confirms something that was corrected in the meantime.
pub async fn confirm(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    let done = || Ok(ResponseBuilder::new().with_status(204).empty());
    if battle.is_confirmed() {
        return done();
    }
    if !battle.can_be_confirmed_by(member.user_id()) {
        return Err(conflict(
            "This is your own report. Another player has to confirm it.",
        ));
    }
    let seen: Option<Battle> = request.json().await.ok();
    if seen.as_ref() != Some(&battle) {
        return Err(conflict(
            "This report was corrected in the meantime. Look at it again.",
        ));
    }

    let mut fields = Row::new();
    fields.insert("confirmed_by_id".to_owned(), member.user_id().into());
    fields.insert("confirmed_at".to_owned(), now().into());
    let mut steps: Vec<_> = Step::edit(ChangeKind::Battle, id, row, fields)
        .into_iter()
        .collect();
    if let Some(holder) = battle.new_holder_id {
        let planet = change::row(database, member, ChangeKind::Planet, &battle.planet_id).await?;
        let planet = planet.ok_or_else(not_found)?;
        let mut fields = Row::new();
        fields.insert("controller_id".to_owned(), holder.into());
        steps.extend(Step::edit(
            ChangeKind::Planet,
            &battle.planet_id,
            planet,
            fields,
        ));
    }
    change::apply(database, member, steps).await?;
    done()
}

/// Takes the confirmation of a result back, which gives the planet back to who held it before.
pub async fn unconfirm(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let (battle, _) = find(database, member, id).await?;
    if !battle.is_confirmed() {
        return Err(conflict("Nobody has confirmed this result."));
    }
    // Nothing else can change a confirmed result, so the latest change is what confirmed it.
    let latest: Option<String> = database
        .prepare(
            "SELECT id FROM changes WHERE campaign_id = ? AND kind = 'battle' AND thing_id = ?
             ORDER BY number DESC LIMIT 1",
        )
        .bind(&[member.campaign_id().into(), id.into()])?
        .first(Some("id"))
        .await?;
    change::undo(database, member, &latest.ok_or_else(not_found)?).await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}
