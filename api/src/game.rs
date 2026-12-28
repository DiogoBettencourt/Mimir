//! The Kill Team game that a campaign plays next, and the reports of those that were played.

use crate::access::Member;
use crate::change::{self, Row, Step};
use crate::error::{Result, conflict, invalid, not_found};
use crate::team::OPERATIVES;
use crate::{now, secret};
use serde_json::Value;
use shared::{
    Battle, BattleReport, ChangeKind, Deeds, Fighter, GamePlan, NextGame, Operative, Planet, Team,
};
use worker::{D1Database, Request, Response, ResponseBuilder};

/// Finds the next game of the campaign `?1`.
pub const NEXT_GAME: &str = "SELECT * FROM next_games WHERE campaign_id = ?1";

/// Finds the reported games of the campaign `?1`, the latest first.
pub const BATTLES: &str =
    "SELECT * FROM battles WHERE campaign_id = ?1 ORDER BY reported_at DESC, rowid DESC";

async fn next(database: &D1Database, member: &Member) -> Result<Option<NextGame>> {
    Ok(member.query(database, NEXT_GAME)?.first(None).await?)
}

/// The factions of two different kill teams of the campaign, or nothing if they are not that.
async fn factions(
    database: &D1Database,
    member: &Member,
    one: &str,
    other: &str,
) -> Result<Option<[String; 2]>> {
    let teams: Vec<Team> = database
        .prepare("SELECT * FROM teams WHERE campaign_id = ? AND id IN (?, ?)")
        .bind(&[member.campaign_id().into(), one.into(), other.into()])?
        .all()
        .await?
        .results()?;
    let faction = |id: &str| {
        let team = teams.iter().find(|team| team.id == id)?;
        Some(team.faction_id.clone())
    };
    // The same team twice is found once.
    Ok(match (teams.len(), faction(one), faction(other)) {
        (2, Some(one), Some(other)) => Some([one, other]),
        _ => None,
    })
}

/// The columns that say who fights.
fn sides([one, other]: [String; 2], team_a: &str, team_b: &str) -> Row {
    let mut fields = Row::new();
    fields.insert("side_a_id".to_owned(), one.into());
    fields.insert("side_b_id".to_owned(), other.into());
    fields.insert("team_a_id".to_owned(), team_a.into());
    fields.insert("team_b_id".to_owned(), team_b.into());
    fields
}

/// Plans the next game, or changes the plan.
pub async fn plan(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let unusable =
        || invalid("A game needs a planet and two different kill teams of this campaign.");
    let plan: GamePlan = request.json().await.map_err(|_| unusable())?;
    change::row(database, member, ChangeKind::Planet, &plan.planet_id)
        .await?
        .ok_or_else(unusable)?;
    let factions = factions(database, member, &plan.team_a_id, &plan.team_b_id).await?;
    let factions = factions.ok_or_else(unusable)?;

    let mut fields = sides(factions, &plan.team_a_id, &plan.team_b_id);
    fields.insert("planet_id".to_owned(), plan.planet_id.into());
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

/// Reads a report from a request, and turns it into the columns that a player decides about. A
/// correction comes with the fighters that the report has so far.
async fn reported(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    before: &[Fighter],
) -> Result<(BattleReport, Row)> {
    let unusable =
        || invalid("A result needs a planet, two kill teams of this campaign and a winner.");
    let report: BattleReport = request.json().await.map_err(|_| unusable())?;
    if let Some(problem) = report.problem() {
        return Err(invalid(problem));
    }
    let factions = factions(database, member, &report.team_a_id, &report.team_b_id).await?;
    let factions = factions.ok_or_else(unusable)?;
    let planet = change::row(database, member, ChangeKind::Planet, &report.planet_id).await?;
    let planet: Planet = record(planet.ok_or_else(unusable)?)?;

    let new_holder = report.new_holder(planet.holding_team_id.as_deref());
    let new_holder = new_holder.map(|team| match team == report.team_a_id {
        true => factions[0].clone(),
        false => factions[1].clone(),
    });
    let fighters = checked_fighters(database, member, &report, before).await?;
    let mut fields = sides(factions, &report.team_a_id, &report.team_b_id);
    let mut set = |name: &str, value: Value| fields.insert(name.to_owned(), value);
    set("planet_id", report.planet_id.clone().into());
    let outcome = serde_json::to_value(report.outcome).map_err(worker::Error::from)?;
    set("outcome", outcome);
    set("new_holder_id", new_holder.into());
    set("story", report.story.trim().into());
    set("fighters", fighters);
    set("reported_by_id", member.user_id().into());
    Ok((report, fields))
}

/// The operatives in a report, as their column keeps them. They must belong to its teams, and those
/// who fell in a game that counts are not added to another.
async fn checked_fighters(
    database: &D1Database,
    member: &Member,
    report: &BattleReport,
    before: &[Fighter],
) -> Result<Value> {
    if report.fighters.is_empty() {
        return Ok(Value::Null);
    }
    let mut fighters = report.fighters.clone();
    for one in &mut fighters {
        one.scar = one.scar.trim().to_owned();
    }
    let found = database
        .batch(vec![
            member.query(database, OPERATIVES)?,
            member.query(database, BATTLES)?,
        ])
        .await?;
    let operatives: Vec<Operative> = found[0].results()?;
    let battles: Vec<Battle> = found[1].results()?;
    for one in &fighters {
        let mut operatives = operatives.iter();
        let operative = operatives.find(|operative| operative.id == one.operative_id);
        let operative = operative
            .filter(|one| [&report.team_a_id, &report.team_b_id].contains(&&one.team_id))
            .ok_or_else(|| invalid("Only operatives of the two kill teams can fight."))?;
        let is_new = before
            .iter()
            .all(|other| other.operative_id != operative.id);
        if is_new && Deeds::of(&operative.id, &battles).fell.is_some() {
            return Err(invalid(&format!(
                "{} fell in another game.",
                operative.name
            )));
        }
    }
    let text = serde_json::to_string(&fighters).map_err(worker::Error::from)?;
    Ok(text.into())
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
    let (report, mut fields) = reported(request, database, member, &[]).await?;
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
    let (_, fields) = reported(request, database, member, &battle.fighters).await?;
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
    if let Some(holder) = &battle.new_holder_id {
        let planet = change::row(database, member, ChangeKind::Planet, &battle.planet_id).await?;
        let planet = planet.ok_or_else(not_found)?;
        let mut fields = Row::new();
        fields.insert("controller_id".to_owned(), holder.as_str().into());
        fields.insert("holding_team_id".to_owned(), battle.winning_team().into());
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
