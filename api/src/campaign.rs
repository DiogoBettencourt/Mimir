//! Campaigns and what is in them.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Error, Result, invalid, not_found};
use crate::game::{BATTLES, NEXT_GAMES};
use crate::team::{OPERATIVES, TEAMS};
use crate::{now, secret};
use serde::Serialize;
use shared::{
    Campaign, CampaignDetails, CampaignEdit, ChangeKind, NewCampaign, Template, User, War,
    starter_factions,
};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Request, Response, ResponseBuilder};

/// The campaigns that the player is in.
pub async fn list(database: &D1Database, user: &User) -> Result<Response> {
    let campaigns: Vec<Campaign> = database
        .prepare(
            "SELECT campaigns.* FROM memberships
             JOIN campaigns ON campaigns.id = memberships.campaign_id
             WHERE memberships.user_id = ? ORDER BY campaigns.created_at DESC, campaigns.id",
        )
        .bind(&[(&user.id).into()])?
        .all()
        .await?
        .results()?;
    Ok(Response::from_json(&campaigns)?)
}

/// A campaign with its players, their kill teams, its next games and those that were played.
pub async fn details(database: &D1Database, member: &Member) -> Result<Response> {
    let queries = [
        "SELECT * FROM campaigns WHERE id = ?1",
        "SELECT users.id, users.name FROM memberships JOIN users ON users.id = memberships.user_id
         WHERE memberships.campaign_id = ?1 ORDER BY users.name, users.id",
        NEXT_GAMES,
        BATTLES,
        TEAMS,
        OPERATIVES,
        "SELECT * FROM factions WHERE campaign_id = ?1 ORDER BY rowid",
    ];
    let statements = queries.map(|sql| member.query(database, sql));
    let statements = statements.into_iter().collect::<worker::Result<_>>()?;
    let found = database.batch(statements).await?;
    let campaign = found[0].results()?.pop().ok_or_else(not_found)?;
    let players = found[1].results()?;
    let next_games = found[2].results()?;
    let battles = found[3].results()?;
    let teams = found[4].results()?;
    let operatives = found[5].results()?;
    let factions = found[6].results()?;
    Ok(Response::from_json(&CampaignDetails {
        campaign,
        players,
        factions,
        teams,
        operatives,
        next_games,
        battles,
    })?)
}

/// Starts a campaign in a War of its own, with the ready-made factions and the player as its first
/// member. The galaxy
/// needs nothing: it is the same for every campaign until someone does something there.
pub async fn create(request: &mut Request, database: &D1Database, user: &User) -> Result<Response> {
    let new: NewCampaign = request.json().await.map_err(|_| unreadable())?;
    let name = checked_name(&new.name)?;
    let war = War {
        id: secret::random()?,
        name: name.clone(),
        created_at: now(),
    };
    let campaign = Campaign {
        id: secret::random()?,
        war_id: war.id.clone(),
        name,
        template: Template::Conquest,
        description: checked_description(&new.description)?,
        created_at: war.created_at,
    };
    let factions = starter_factions(&campaign.id, secret::random)?;
    // One statement for each table, because the database limits how many a request can use. The
    // values travel as JSON. They run as one transaction, so there is never half a campaign.
    let batch = vec![
        insert(database, "wars", "id, name, created_at", &[&war])?,
        database
            .prepare("INSERT INTO war_players (war_id, user_id, joined_at) VALUES (?, ?, ?)")
            .bind(&[
                (&war.id).into(),
                (&user.id).into(),
                (war.created_at as f64).into(),
            ])?,
        insert(
            database,
            "campaigns",
            "id, war_id, name, template, description, created_at",
            &[&campaign],
        )?,
        database
            .prepare("INSERT INTO memberships (campaign_id, user_id, joined_at) VALUES (?, ?, ?)")
            .bind(&[
                (&campaign.id).into(),
                (&user.id).into(),
                (campaign.created_at as f64).into(),
            ])?,
        insert(
            database,
            "factions",
            "id, campaign_id, name, colour, sign",
            &factions,
        )?,
    ];
    database.batch(batch).await?;
    Ok(Response::from_json(&campaign)?)
}

/// Adds records to a table whose columns have the names of their fields.
fn insert<T: Serialize>(
    database: &D1Database,
    table: &str,
    columns: &str,
    records: &[T],
) -> worker::Result<D1PreparedStatement> {
    let values: Vec<String> = columns
        .split(", ")
        .map(|column| format!("value ->> '{column}'"))
        .collect();
    let values = values.join(", ");
    database
        .prepare(format!(
            "INSERT INTO {table} ({columns}) SELECT {values} FROM json_each(?)"
        ))
        .bind(&[JsValue::from(serde_json::to_string(records)?)])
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

fn checked_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NewCampaign::LONGEST_NAME {
        return Err(invalid("The name needs 1 to 100 letters."));
    }
    Ok(name.to_owned())
}

fn checked_description(description: &str) -> Result<String> {
    let description = description.trim();
    if description.chars().count() > NewCampaign::LONGEST_DESCRIPTION {
        return Err(invalid("The description can have at most 1000 letters."));
    }
    Ok(description.to_owned())
}
