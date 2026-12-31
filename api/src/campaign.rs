//! Campaigns and what is in them.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Error, Result, invalid, not_found};
use crate::game::{BATTLES, NEXT_GAMES};
use crate::team::{OPERATIVES, TEAMS};
use crate::{galaxy, now, secret};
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

/// A campaign with its players, the kill teams of its War, its next games and those that were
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
/// member. It begins in the galaxy too, which puts the system where it starts in play.
pub async fn create(request: &mut Request, database: &D1Database, user: &User) -> Result<Response> {
    let new: NewCampaign = request.json().await.map_err(|_| unreadable())?;
    let name = checked_name(&new.name)?;
    let now = now();
    let war = War {
        id: secret::random()?,
        name: name.clone(),
        created_at: now,
    };
    let campaign = Campaign {
        id: secret::random()?,
        war_id: war.id.clone(),
        name,
        template: Template::Conquest,
        description: checked_description(&new.description)?,
        created_at: now,
    };
    let factions = starter_factions(&war.id, secret::random)?;
    // One statement for each table, because the database limits how many a request can use. The
    // values travel as JSON. They run as one transaction, so there is never half a campaign.
    let batch = vec![
        insert(database, "wars", "id, name, created_at", &[&war])?,
        database
            .prepare("INSERT INTO war_players (war_id, user_id, joined_at) VALUES (?, ?, ?)")
            .bind(&[(&war.id).into(), (&user.id).into(), (now as f64).into()])?,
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
                (now as f64).into(),
            ])?,
        insert(
            database,
            "factions",
            "id, war_id, name, colour, sign",
            &factions,
        )?,
        galaxy::begin(database, &campaign, &user.id)?,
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
