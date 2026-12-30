//! The factions of a campaign. Any player can edit all of them.

use crate::access::Member;
use crate::change::{self, Step, columns};
use crate::error::{Result, conflict, invalid, not_found};
use crate::picture;
use crate::secret;
use crate::team::done;
use serde_json::Value;
use shared::{ChangeKind, Faction, FactionEdit, LinkKind};
use worker::{D1Database, Request, Response};

/// Reads what a player decided about a faction that has the icon `current`.
async fn read(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    current: Option<&str>,
) -> Result<FactionEdit> {
    let edit: FactionEdit = request
        .json()
        .await
        .map_err(|_| invalid("A faction needs a name, a colour and a sign."))?;
    let edit = edit.checked().map_err(invalid)?;
    if let Some(icon) = &edit.icon
        && !picture::can_be_icon(database, member, icon, current).await?
    {
        return Err(invalid("This icon cannot be used. Choose it again."));
    }
    Ok(edit)
}

pub async fn add(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let edit = read(request, database, member, None).await?;
    let faction = Faction {
        id: secret::random()?,
        campaign_id: member.campaign_id().to_owned(),
        name: edit.name,
        colour: edit.colour,
        sign: edit.sign,
        icon: edit.icon,
    };
    let step = Step::add(ChangeKind::Faction, &faction.id, columns(&faction)?);
    change::apply(database, member, vec![step]).await?;
    Ok(Response::from_json(&faction)?)
}

pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let old = change::row(database, member, ChangeKind::Faction, id)
        .await?
        .ok_or_else(not_found)?;
    let current = old.get("icon").and_then(Value::as_str);
    let fields = columns(&read(request, database, member, current).await?)?;
    change::edit(database, member, ChangeKind::Faction, id, fields).await?;
    done()
}

pub async fn remove(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    change::remove(database, member, ChangeKind::Faction, id).await?;
    done()
}

/// Refuses to remove a faction that something in the campaign still refers to, so that nothing
/// that was written or played loses a part. Also when an undo would remove it.
///
/// A story that the player may not see does not count, because the refusal would give it away. It
/// then only loses the link, which comes back if the removal is undone.
pub async fn is_unused(database: &D1Database, member: &Member, id: &str) -> Result<()> {
    let team = database
        .prepare("SELECT name FROM teams WHERE campaign_id = ? AND faction_id = ? LIMIT 1")
        .bind(&[member.campaign_id().into(), id.into()])?
        .first::<String>(Some("name"))
        .await?;
    if let Some(team) = team {
        return Err(conflict(&format!(
            "“{team}” fights for this faction. Choose another one for that kill team first."
        )));
    }
    if let Some(title) = member.lore_about(database, LinkKind::Faction, id).await? {
        return Err(conflict(&format!(
            "The story “{title}” names this faction. Take it out of that story first."
        )));
    }
    let others = member
        .query(
            database,
            "SELECT count(*) AS number FROM factions WHERE campaign_id = ?1",
        )?
        .first::<i32>(Some("number"))
        .await?;
    match others {
        Some(2..) => Ok(()),
        _ => Err(conflict(
            "A campaign needs at least one faction. Add another one first.",
        )),
    }
}
