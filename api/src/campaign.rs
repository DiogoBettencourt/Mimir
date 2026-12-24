//! Campaigns and what is in them.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Result, invalid, not_found};
use shared::{Campaign, CampaignDetails, CampaignEdit, CampaignMap, ChangeKind, User};
use worker::{D1Database, Request, Response, ResponseBuilder};

const LONGEST_NAME: usize = 100;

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

/// A campaign with its players.
pub async fn details(database: &D1Database, member: &Member) -> Result<Response> {
    let queries = [
        "SELECT * FROM campaigns WHERE id = ?1",
        "SELECT users.id, users.name FROM memberships JOIN users ON users.id = memberships.user_id
         WHERE memberships.campaign_id = ?1 ORDER BY users.name, users.id",
    ];
    let statements = queries.map(|sql| member.query(database, sql));
    let statements = statements.into_iter().collect::<worker::Result<_>>()?;
    let found = database.batch(statements).await?;
    let campaign = found[0].results()?.pop().ok_or_else(not_found)?;
    let players = found[1].results()?;
    Ok(Response::from_json(&CampaignDetails { campaign, players })?)
}

pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let edit: CampaignEdit = request
        .json()
        .await
        .map_err(|_| invalid("The campaign needs a name."))?;
    let name = edit.name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(invalid("The name needs 1 to 100 letters."));
    }
    let fields = Row::from_iter([("name".to_owned(), name.into())]);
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

/// The star map. Every member may see all of it.
pub async fn map(database: &D1Database, member: &Member) -> Result<Response> {
    let queries = ["factions", "systems", "planets", "routes"]
        .map(|table| format!("SELECT * FROM {table} WHERE campaign_id = ?1"));
    let statements = queries.map(|sql| member.query(database, &sql));
    let statements = statements.into_iter().collect::<worker::Result<_>>()?;
    let found = database.batch(statements).await?;
    let map = CampaignMap {
        factions: found[0].results()?,
        systems: found[1].results()?,
        planets: found[2].results()?,
        routes: found[3].results()?,
    };
    Ok(Response::from_json(&map)?)
}
