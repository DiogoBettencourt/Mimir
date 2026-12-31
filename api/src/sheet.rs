//! The stats and rules of kill teams, which players fill in once and use in every campaign.
//!
//! They belong to a player, so the change log of a campaign does not have them. Each sheet keeps
//! its own earlier versions instead. Which sheet a team uses is a change of the campaign.

use crate::access::Member;
use crate::change::{self, Row, Step, columns};
use crate::error::{Result, conflict, invalid, missing, not_found};
use crate::team::done;
use crate::{now, secret};
use serde::Deserialize;
use shared::{
    ChangeKind, NewSheet, Operative, Player, Sheet, SheetChoice, SheetContent, SheetDetails,
    SheetEdit, SheetSummary, SheetUse, SheetVersion, Team, User, VersionSummary,
};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Method, Request, Response};

/// Which sheets the player `?1` may see: their own, and those of players who share a War with
/// them. Every query for sheets uses it, and adds its own conditions after it. Others only see a
/// removed one while a team still uses it.
const VISIBLE: &str = "(sheets.owner_id = ?1 OR (
    EXISTS (
        SELECT 1 FROM war_players AS mine
        JOIN war_players AS theirs ON theirs.war_id = mine.war_id
        WHERE mine.user_id = ?1 AND theirs.user_id = sheets.owner_id
    )
    AND (sheets.removed_at IS NULL OR EXISTS (SELECT 1 FROM teams WHERE teams.sheet_id = sheets.id))
))";

/// Answers requests about sheets. The parts are what follows `sheets` in the address.
pub async fn respond(
    request: &mut Request,
    parts: &[&str],
    database: &D1Database,
    user: &User,
) -> Result<Response> {
    match (&request.method(), parts) {
        (Method::Get, []) => list(database, user).await,
        (Method::Post, []) => create(request, database, user).await,
        (Method::Get, [id]) => details(database, user, id).await,
        (Method::Put, [id]) => edit(request, database, user, id).await,
        (Method::Delete, [id]) => remove(database, user, id).await,
        (Method::Post, [id, "restore"]) => restore(database, user, id).await,
        (Method::Get, [id, "versions"]) => versions(database, user, id).await,
        (Method::Post, [id, "versions", revision, "restore"]) => {
            go_back(database, user, id, revision).await
        }
        _ => Err(not_found()),
    }
}

async fn list(database: &D1Database, user: &User) -> Result<Response> {
    let sheets: Vec<SheetSummary> = database
        .prepare(format!(
            "SELECT sheets.id, sheets.name, sheets.owner_id, users.name AS owner_name,
                 json_array_length(sheets.content, '$.operatives') AS operatives,
                 json_array_length(sheets.content, '$.rules') AS rules, sheets.removed_at
             FROM sheets JOIN users ON users.id = sheets.owner_id
             WHERE {VISIBLE} AND (sheets.removed_at IS NULL OR sheets.owner_id = ?1)
             ORDER BY sheets.name COLLATE NOCASE, sheets.created_at, sheets.id"
        ))
        .bind(&[(&user.id).into()])?
        .all()
        .await?
        .results()?;
    Ok(Response::from_json(&sheets)?)
}

/// A sheet, if the player may see it.
async fn visible(database: &D1Database, user_id: &str, id: &str) -> Result<Sheet> {
    database
        .prepare(format!(
            "SELECT * FROM sheets WHERE {VISIBLE} AND sheets.id = ?2"
        ))
        .bind(&[user_id.into(), id.into()])?
        .first(None)
        .await?
        .ok_or_else(not_found)
}

/// A sheet that the player may change.
async fn changeable(database: &D1Database, user: &User, id: &str) -> Result<Sheet> {
    let sheet = visible(database, &user.id, id).await?;
    match sheet.can_be_changed_by(&user.id) {
        true => Ok(sheet),
        false => Err(invalid(
            "Only the player who filled in this sheet can change it. Copy it to have one of your own.",
        )),
    }
}

async fn details(database: &D1Database, user: &User, id: &str) -> Result<Response> {
    let sheet = visible(database, &user.id, id).await?;
    let found = database
        .batch(vec![
            database
                .prepare("SELECT id, name FROM users WHERE id = ?")
                .bind(&[(&sheet.owner_id).into()])?,
            database
                .prepare(
                    "SELECT campaigns.id AS campaign_id, campaigns.name AS campaign_name,
                         teams.id AS team_id, teams.name AS team_name
                     FROM teams JOIN campaigns ON campaigns.id = (
                         SELECT latest.id FROM campaigns AS latest
                         LEFT JOIN memberships ON memberships.campaign_id = latest.id
                             AND memberships.user_id = ?2
                         WHERE latest.war_id = teams.war_id
                         ORDER BY memberships.user_id IS NULL, latest.created_at DESC, latest.id
                         LIMIT 1
                     )
                     WHERE teams.sheet_id = ?1 AND EXISTS (
                         SELECT 1 FROM war_players
                         WHERE war_players.war_id = teams.war_id AND war_players.user_id = ?2
                     )
                     ORDER BY campaigns.created_at DESC, teams.created_at, teams.id",
                )
                .bind(&[(&sheet.id).into(), (&user.id).into()])?,
        ])
        .await?;
    let owner = found[0].results::<Player>()?.pop().ok_or_else(not_found)?;
    let teams: Vec<SheetUse> = found[1].results()?;
    Ok(Response::from_json(&SheetDetails {
        sheet,
        owner,
        teams,
    })?)
}

fn started(owner_id: &str, name: String, content: SheetContent) -> Result<Sheet> {
    let now = now();
    Ok(Sheet {
        id: secret::random()?,
        owner_id: owner_id.to_owned(),
        name,
        content,
        revision: 1,
        created_at: now,
        updated_at: now,
        removed_at: None,
    })
}

async fn insert(database: &D1Database, sheet: &Sheet) -> Result<()> {
    database
        .prepare(
            "INSERT INTO sheets (id, owner_id, name, content, revision, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&[
            (&sheet.id).into(),
            (&sheet.owner_id).into(),
            (&sheet.name).into(),
            text(&sheet.content)?,
            sheet.revision.into(),
            (sheet.created_at as f64).into(),
            (sheet.updated_at as f64).into(),
        ])?
        .run()
        .await?;
    Ok(())
}

fn text(content: &SheetContent) -> Result<JsValue> {
    let text = serde_json::to_string(content).map_err(worker::Error::from)?;
    Ok(text.into())
}

/// Adds an empty sheet, or a copy of one that the player may see. A copy keeps the IDs of its
/// entries, so that a team can change from one to the other.
async fn create(request: &mut Request, database: &D1Database, user: &User) -> Result<Response> {
    let new: NewSheet = request.json().await.map_err(|_| unreadable())?;
    let content = match &new.copy_of {
        Some(id) => visible(database, &user.id, id).await?.content,
        None => SheetContent::default(),
    };
    let edit = SheetEdit {
        name: new.name,
        content,
        revision: 0,
    };
    let edit = edit.checked().map_err(invalid)?;
    let sheet = started(&user.id, edit.name, edit.content)?;
    insert(database, &sheet).await?;
    Ok(Response::from_json(&sheet)?)
}

fn unreadable() -> crate::error::Error {
    invalid("The sheet needs a name.")
}

fn changed_meanwhile() -> crate::error::Error {
    conflict("This sheet was changed in the meantime. Open it again before you change it.")
}

async fn edit(
    request: &mut Request,
    database: &D1Database,
    user: &User,
    id: &str,
) -> Result<Response> {
    let edit: SheetEdit = request.json().await.map_err(|_| unreadable())?;
    let edit = edit.checked().map_err(invalid)?;
    let sheet = changeable(database, user, id).await?;
    if sheet.revision != edit.revision {
        return Err(changed_meanwhile());
    }
    let sheet = save(database, sheet, edit.name, edit.content).await?;
    Ok(Response::from_json(&sheet)?)
}

/// Saves a sheet, and keeps how it was before.
async fn save(
    database: &D1Database,
    old: Sheet,
    name: String,
    content: SheetContent,
) -> Result<Sheet> {
    if old.name == name && old.content == content {
        return Ok(old);
    }
    let new = Sheet {
        name,
        content,
        revision: old.revision + 1,
        updated_at: now(),
        ..old
    };
    // If someone else saved it first, the revision does not fit, and none of these does anything.
    let statements: Vec<D1PreparedStatement> = vec![
        database
            .prepare(
                "INSERT INTO sheet_versions (sheet_id, revision, name, content, updated_at)
                 SELECT id, revision, name, content, updated_at FROM sheets
                 WHERE id = ? AND revision = ?",
            )
            .bind(&[(&new.id).into(), old.revision.into()])?,
        database
            .prepare(
                "UPDATE sheets SET name = ?, content = ?, revision = ?, updated_at = ?
                 WHERE id = ? AND revision = ? RETURNING id",
            )
            .bind(&[
                (&new.name).into(),
                text(&new.content)?,
                new.revision.into(),
                (new.updated_at as f64).into(),
                (&new.id).into(),
                old.revision.into(),
            ])?,
        database
            .prepare("DELETE FROM sheet_versions WHERE sheet_id = ? AND revision < ?")
            .bind(&[
                (&new.id).into(),
                new.revision.saturating_sub(SheetVersion::KEPT).into(),
            ])?,
    ];
    let done = database.batch(statements).await?;
    match done[1].results::<Row>()?.is_empty() {
        true => Err(changed_meanwhile()),
        false => Ok(new),
    }
}

/// Removes a sheet that no team uses. Its owner can bring it back.
async fn remove(database: &D1Database, user: &User, id: &str) -> Result<Response> {
    changeable(database, user, id).await?;
    let removed = database
        .prepare(
            "UPDATE sheets SET removed_at = coalesce(removed_at, ?1)
             WHERE id = ?2 AND NOT EXISTS (SELECT 1 FROM teams WHERE sheet_id = ?2) RETURNING id",
        )
        .bind(&[(now() as f64).into(), id.into()])?
        .first::<String>(Some("id"))
        .await?;
    match removed {
        Some(_) => done(),
        None => Err(conflict(
            "A kill team still uses this sheet. It may be the team of a friend, in a campaign of theirs.",
        )),
    }
}

async fn restore(database: &D1Database, user: &User, id: &str) -> Result<Response> {
    changeable(database, user, id).await?;
    database
        .prepare("UPDATE sheets SET removed_at = NULL WHERE id = ?")
        .bind(&[id.into()])?
        .run()
        .await?;
    done()
}

/// How a sheet was before its latest changes, the latest first.
async fn versions(database: &D1Database, user: &User, id: &str) -> Result<Response> {
    changeable(database, user, id).await?;
    let versions: Vec<VersionSummary> = database
        .prepare(
            "SELECT revision, name, updated_at,
                 json_array_length(content, '$.operatives') AS operatives,
                 json_array_length(content, '$.rules') AS rules
             FROM sheet_versions WHERE sheet_id = ? ORDER BY revision DESC",
        )
        .bind(&[id.into()])?
        .all()
        .await?
        .results()?;
    Ok(Response::from_json(&versions)?)
}

/// Makes a sheet as it was in an earlier version. That is a change too, so it can be taken back.
async fn go_back(database: &D1Database, user: &User, id: &str, revision: &str) -> Result<Response> {
    let sheet = changeable(database, user, id).await?;
    let version: SheetVersion = database
        .prepare("SELECT * FROM sheet_versions WHERE sheet_id = ? AND revision = ?")
        .bind(&[id.into(), revision.parse::<u32>().unwrap_or(0).into()])?
        .first(None)
        .await?
        .ok_or_else(|| missing("This version is no longer kept."))?;
    let sheet = save(database, sheet, version.name, version.content).await?;
    Ok(Response::from_json(&sheet)?)
}

/// Reads a record out of the row that a change will be based on.
fn record<T: for<'de> Deserialize<'de>>(row: &Row) -> Result<T> {
    let value = serde_json::Value::Object(row.clone());
    Ok(serde_json::from_value(value).map_err(worker::Error::from)?)
}

/// Has a kill team use a sheet, or a new one that starts with an entry for each of its operatives.
/// The operatives that are not linked to an entry of it are linked to the ones that fit them.
pub async fn choose(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let choice: SheetChoice = request
        .json()
        .await
        .map_err(|_| invalid("Choose a sheet for the kill team."))?;
    let team_row = change::row(database, member, ChangeKind::Team, id)
        .await?
        .ok_or_else(not_found)?;
    let team: Team = record(&team_row)?;
    let rows: Vec<Row> = database
        .prepare(
            "SELECT * FROM operatives WHERE war_id = ? AND team_id = ?
             ORDER BY created_at, rowid",
        )
        .bind(&[member.war_id().into(), id.into()])?
        .all()
        .await?
        .results()?;
    let operatives: Vec<Operative> = rows.iter().map(record).collect::<Result<_>>()?;

    let is_new = choice.sheet_id.is_none();
    let sheet = match choice.sheet_id {
        Some(sheet) => for_war(database, member, &sheet).await?,
        None => {
            let ids = operatives.iter().map(|_| secret::random());
            let mut ids = ids.collect::<worker::Result<Vec<_>>>()?.into_iter();
            // There is one for each operative, and no more entries than those.
            let content = SheetContent::of(&operatives, || ids.next().unwrap_or_default());
            let name = if team.kind.is_empty() {
                team.name
            } else {
                team.kind
            };
            let sheet = started(member.user_id(), name, content)?;
            insert(database, &sheet).await?;
            sheet
        }
    };

    let link = |name: &str, id: &str| Row::from_iter([(name.to_owned(), id.into())]);
    let mut steps = Vec::new();
    steps.extend(Step::edit(
        ChangeKind::Team,
        id,
        team_row,
        link("sheet_id", &sheet.id),
    ));
    for (operative, row) in operatives.iter().zip(rows) {
        if let Some(profile) = sheet.content.profile_for(operative) {
            let fields = link("profile_id", &profile.id);
            steps.extend(Step::edit(
                ChangeKind::Operative,
                &operative.id,
                row,
                fields,
            ));
        }
    }
    let applied = change::apply(database, member, steps).await;
    if applied.is_err() && is_new {
        // Nobody has seen it yet.
        database
            .prepare("DELETE FROM sheets WHERE id = ?")
            .bind(&[(&sheet.id).into()])?
            .run()
            .await?;
    }
    applied?;
    Ok(Response::from_json(&sheet)?)
}

/// A sheet that teams of the War can use. Everyone in the War will see it, so its owner
/// has to be one of them.
async fn for_war(database: &D1Database, member: &Member, id: &str) -> Result<Sheet> {
    database
        .prepare(
            "SELECT sheets.* FROM sheets
             JOIN war_players ON war_players.user_id = sheets.owner_id
             WHERE sheets.id = ? AND war_players.war_id = ? AND sheets.removed_at IS NULL",
        )
        .bind(&[id.into(), member.war_id().into()])?
        .first(None)
        .await?
        .ok_or_else(|| {
            invalid("Only sheets of players in this campaign can be used here. Copy it first.")
        })
}

/// Has a kill team use no sheet. The sheet itself stays.
pub async fn leave(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let fields = columns(&serde_json::json!({ "sheet_id": null }))?;
    change::edit(database, member, ChangeKind::Team, id, fields).await?;
    done()
}
