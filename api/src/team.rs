//! The kill teams of a campaign, and their operatives. Any player can edit all of them.

use crate::access::Member;
use crate::change::{self, Step, columns};
use crate::error::{Result, conflict, invalid, not_found};
use crate::{now, secret};
use serde_json::Value;
use shared::{ChangeKind, Operative, OperativeEdit, Team, TeamEdit};
use worker::{D1Database, Request, Response, ResponseBuilder};

/// Finds the kill teams of the campaign `?1`, the oldest first.
pub const TEAMS: &str = "SELECT * FROM teams WHERE campaign_id = ?1 ORDER BY created_at, rowid";

/// Finds the operatives of the campaign `?1`, the oldest first.
pub const OPERATIVES: &str =
    "SELECT * FROM operatives WHERE campaign_id = ?1 ORDER BY created_at, rowid";

pub fn done() -> Result<Response> {
    Ok(ResponseBuilder::new().with_status(204).empty())
}

/// Reads what a player decided about a team, and checks that its faction and its owner are in the
/// campaign.
async fn read(request: &mut Request, database: &D1Database, member: &Member) -> Result<TeamEdit> {
    let unusable = || invalid("A kill team needs a name, a faction and a player of this campaign.");
    let edit: TeamEdit = request.json().await.map_err(|_| unusable())?;
    let edit = edit.checked().map_err(invalid)?;
    let known: Option<i32> = database
        .prepare(
            "SELECT (SELECT count(*) FROM factions WHERE campaign_id = ?1 AND id = ?2)
                 + (SELECT count(*) FROM memberships WHERE campaign_id = ?1 AND user_id = ?3) AS known",
        )
        .bind(&[
            member.campaign_id().into(),
            (&edit.faction_id).into(),
            (&edit.owner_id).into(),
        ])?
        .first(Some("known"))
        .await?;
    match known {
        Some(2) => Ok(edit),
        _ => Err(unusable()),
    }
}

pub async fn add(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let edit = read(request, database, member).await?;
    let team = Team {
        id: secret::random()?,
        campaign_id: member.campaign_id().to_owned(),
        faction_id: edit.faction_id,
        owner_id: edit.owner_id,
        name: edit.name,
        kind: edit.kind,
        ktdash: Some(edit.ktdash).filter(|address| !address.is_empty()),
        story: edit.story,
        created_at: now(),
        sheet_id: None,
        ships: edit.ships,
    };
    let step = Step::add(ChangeKind::Team, &team.id, columns(&team)?);
    change::apply(database, member, vec![step]).await?;
    Ok(Response::from_json(&team)?)
}

pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let edit = read(request, database, member).await?;
    let mut fields = columns(&edit)?;
    if edit.ktdash.is_empty() {
        fields.insert("ktdash".to_owned(), Value::Null);
    }
    change::edit(database, member, ChangeKind::Team, id, fields).await?;
    done()
}

/// Removes a team that has no operatives.
pub async fn remove(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let used = database
        .prepare("SELECT id FROM operatives WHERE campaign_id = ? AND team_id = ? LIMIT 1")
        .bind(&[member.campaign_id().into(), id.into()])?
        .first::<String>(Some("id"))
        .await?;
    if used.is_some() {
        return Err(conflict(
            "This kill team still has operatives. Remove them first.",
        ));
    }
    change::remove(database, member, ChangeKind::Team, id).await?;
    done()
}

/// Reads what a player decided about an operative, and checks that the sheet of its team has the
/// entry with its stats.
async fn read_operative(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    team: &str,
) -> Result<OperativeEdit> {
    let edit: OperativeEdit = request
        .json()
        .await
        .map_err(|_| invalid("An operative needs a name."))?;
    let edit = edit.checked().map_err(invalid)?;
    if let Some(profile) = &edit.profile_id {
        let known = database
            .prepare(
                "SELECT teams.id FROM teams JOIN sheets ON sheets.id = teams.sheet_id,
                     json_each(sheets.content, '$.operatives') AS profile
                 WHERE teams.campaign_id = ? AND teams.id = ? AND profile.value ->> 'id' = ?",
            )
            .bind(&[member.campaign_id().into(), team.into(), profile.into()])?
            .first::<String>(Some("id"))
            .await?;
        if known.is_none() {
            return Err(invalid(
                "The sheet of this kill team has no such operative.",
            ));
        }
    }
    Ok(edit)
}

pub async fn add_operative(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    team: &str,
) -> Result<Response> {
    change::row(database, member, ChangeKind::Team, team)
        .await?
        .ok_or_else(not_found)?;
    let edit = read_operative(request, database, member, team).await?;
    let operative = Operative {
        id: secret::random()?,
        campaign_id: member.campaign_id().to_owned(),
        team_id: team.to_owned(),
        name: edit.name,
        nickname: edit.nickname,
        role: edit.role,
        story: edit.story,
        created_at: now(),
        profile_id: edit.profile_id,
    };
    let step = Step::add(ChangeKind::Operative, &operative.id, columns(&operative)?);
    change::apply(database, member, vec![step]).await?;
    Ok(Response::from_json(&operative)?)
}

pub async fn edit_operative(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let old = change::row(database, member, ChangeKind::Operative, id)
        .await?
        .ok_or_else(not_found)?;
    let team = old.get("team_id").and_then(Value::as_str);
    let team = team.unwrap_or_default();
    let fields = columns(&read_operative(request, database, member, team).await?)?;
    change::edit(database, member, ChangeKind::Operative, id, fields).await?;
    done()
}

pub async fn remove_operative(
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    change::remove(database, member, ChangeKind::Operative, id).await?;
    done()
}
