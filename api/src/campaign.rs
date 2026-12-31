//! Campaigns and what is in them.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Error, Result, invalid, not_found};
use crate::game::{BATTLES, NEXT_GAMES};
use crate::now;
use crate::team::{OPERATIVES, TEAMS};
use shared::{CampaignDetails, CampaignEdit, ChangeKind, NewCampaign};
use worker::{D1Database, Request, Response, ResponseBuilder};

/// A campaign with its players and those of its War, the kill teams of its War, its next games and those that were
/// played.
pub async fn details(database: &D1Database, member: &Member) -> Result<Response> {
    let own = [
        "SELECT * FROM campaigns WHERE id = ?1",
        "SELECT users.id, users.name FROM memberships JOIN users ON users.id = memberships.user_id
         WHERE memberships.campaign_id = ?1 ORDER BY users.name, users.id",
        NEXT_GAMES,
        BATTLES,
    ];
    let shared = [
        TEAMS,
        OPERATIVES,
        "SELECT * FROM factions WHERE war_id = ?1 ORDER BY rowid",
        "SELECT users.id, users.name FROM war_players JOIN users ON users.id = war_players.user_id
         WHERE war_players.war_id = ?1 ORDER BY users.name, users.id",
    ];
    let own = own.map(|sql| member.query(database, sql));
    let shared = shared.map(|sql| member.shared_query(database, sql));
    let statements = own.into_iter().chain(shared);
    let statements = statements.collect::<worker::Result<_>>()?;
    let found = database.batch(statements).await?;
    let campaign = found[0].results()?.pop().ok_or_else(not_found)?;
    let players = found[1].results()?;
    let next_games = found[2].results()?;
    let battles = found[3].results()?;
    let teams = found[4].results()?;
    let operatives = found[5].results()?;
    let factions = found[6].results()?;
    let war_players = found[7].results()?;
    Ok(Response::from_json(&CampaignDetails {
        campaign,
        players,
        war_players,
        factions,
        teams,
        operatives,
        next_games,
        battles,
    })?)
}

/// Has a player of the War take part in the campaign. Once more has no effect.
pub async fn join(database: &D1Database, member: &Member) -> Result<Response> {
    database
        .prepare(
            "INSERT INTO memberships (campaign_id, user_id, joined_at) VALUES (?, ?, ?)
             ON CONFLICT DO NOTHING",
        )
        .bind(&[
            member.campaign_id().into(),
            member.user_id().into(),
            (now() as f64).into(),
        ])?
        .run()
        .await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}

pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let edit: CampaignEdit = request.json().await.map_err(|_| unreadable())?;
    let mut fields = Row::new();
    if let Some(name) = edit.name {
        fields.insert("name".to_owned(), checked_name(&name)?.into());
    }
    if let Some(description) = edit.description {
        let description = checked_description(&description)?;
        fields.insert("description".to_owned(), description.into());
    }
    change::edit(
        database,
        member,
        ChangeKind::Campaign,
        member.campaign_id(),
        fields,
    )
    .await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}

fn unreadable() -> Error {
    invalid("The campaign needs a name.")
}

pub fn checked_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NewCampaign::LONGEST_NAME {
        return Err(invalid("The name needs 1 to 100 letters."));
    }
    Ok(name.to_owned())
}

pub fn checked_description(description: &str) -> Result<String> {
    let description = description.trim();
    if description.chars().count() > NewCampaign::LONGEST_DESCRIPTION {
        return Err(invalid("The description can have at most 1000 letters."));
    }
    Ok(description.to_owned())
}
