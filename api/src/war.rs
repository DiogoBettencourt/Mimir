//! Wars, their players and their campaigns.

use crate::access::WarMember;
use crate::campaign::{checked_description, checked_name};
use crate::error::{Error, Result, invalid, not_found};
use crate::{galaxy, now, secret};
use serde::{Deserialize, Serialize};
use shared::{
    Campaign, NewWar, Player, Template, User, War, WarCampaign, WarDetails, WarEdit,
    starter_factions,
};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Request, Response, ResponseBuilder};

/// The Wars that the player is in, the latest first.
pub async fn list(database: &D1Database, user: &User) -> Result<Response> {
    Ok(Response::from_json(&find(database, &user.id, None).await?)?)
}

pub async fn details(database: &D1Database, member: &WarMember) -> Result<Response> {
    let found = find(database, member.user_id(), Some(member.war_id())).await?;
    let war = found.into_iter().next().ok_or_else(not_found)?;
    Ok(Response::from_json(&war)?)
}

/// The Wars of a player, or one of them, with everyone in them and all of their campaigns.
async fn find(
    database: &D1Database,
    user_id: &str,
    war_id: Option<&str>,
) -> Result<Vec<WarDetails>> {
    #[derive(Deserialize)]
    struct Someone {
        war_id: String,
        #[serde(flatten)]
        player: Player,
    }
    #[derive(Deserialize)]
    struct Joined {
        campaign_id: String,
        user_id: String,
    }
    const MINE: &str =
        "SELECT war_id FROM war_players WHERE user_id = ?1 AND (?2 IS NULL OR war_id = ?2)";
    let queries = [
        format!("SELECT * FROM wars WHERE id IN ({MINE}) ORDER BY created_at DESC, id"),
        format!(
            "SELECT war_players.war_id, users.id, users.name FROM war_players
             JOIN users ON users.id = war_players.user_id
             WHERE war_players.war_id IN ({MINE}) ORDER BY users.name, users.id"
        ),
        format!("SELECT * FROM campaigns WHERE war_id IN ({MINE}) ORDER BY created_at DESC, id"),
        format!(
            "SELECT memberships.campaign_id, memberships.user_id FROM memberships
             JOIN campaigns ON campaigns.id = memberships.campaign_id
             WHERE campaigns.war_id IN ({MINE})
             ORDER BY memberships.joined_at, memberships.user_id"
        ),
    ];
    let values = [user_id.into(), war_id.map_or(JsValue::NULL, JsValue::from)];
    let statements = queries.map(|sql| database.prepare(sql).bind(&values));
    let statements = statements.into_iter().collect::<worker::Result<_>>()?;
    let found = database.batch(statements).await?;
    let wars: Vec<War> = found[0].results()?;
    let players: Vec<Someone> = found[1].results()?;
    let campaigns: Vec<Campaign> = found[2].results()?;
    let joined: Vec<Joined> = found[3].results()?;

    let of_campaign = |campaign: &Campaign| WarCampaign {
        campaign: campaign.clone(),
        joined: joined
            .iter()
            .filter(|one| one.campaign_id == campaign.id)
            .map(|one| one.user_id.clone())
            .collect(),
    };
    let of_war = |war: War| WarDetails {
        players: players
            .iter()
            .filter(|one| one.war_id == war.id)
            .map(|one| one.player.clone())
            .collect(),
        campaigns: campaigns
            .iter()
            .filter(|one| one.war_id == war.id)
            .map(of_campaign)
            .collect(),
        war,
    };
    Ok(wars.into_iter().map(of_war).collect())
}

/// Starts a War with its first campaign, with the ready-made factions and the player as the first in
/// both. The campaign begins in the galaxy too, which puts the system where it starts in play.
pub async fn create(request: &mut Request, database: &D1Database, user: &User) -> Result<Response> {
    let new: NewWar = request.json().await.map_err(|_| unreadable())?;
    let now = now();
    let war = War {
        id: secret::random()?,
        name: checked_name(&new.name)?,
        created_at: now,
    };
    let campaign = Campaign {
        id: secret::random()?,
        war_id: war.id.clone(),
        name: checked_name(&new.campaign.name)?,
        template: Template::Conquest,
        description: checked_description(&new.campaign.description)?,
        created_at: now,
    };
    let factions = starter_factions(&war.id, secret::random)?;
    // One statement for each table, because the database limits how many a request can use. The
    // values travel as JSON. They run as one transaction, so there is never half a War.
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

/// Changes the name. This is not in the log of changes, which belongs to a campaign.
pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &WarMember,
) -> Result<Response> {
    let edit: WarEdit = request.json().await.map_err(|_| unreadable())?;
    database
        .prepare("UPDATE wars SET name = ? WHERE id = ?")
        .bind(&[checked_name(&edit.name)?.into(), member.war_id().into()])?
        .run()
        .await?;
    Ok(ResponseBuilder::new().with_status(204).empty())
}

fn unreadable() -> Error {
    invalid("The War needs a name, and so does its first campaign.")
}
