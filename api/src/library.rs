//! The terrain that the group owns, and the missions that players build from it.
//!
//! They belong to no campaign, so every player can see and change them, and they have a change log
//! of their own. Every change goes through [`apply`], which writes it to that log in the same
//! transaction.

use crate::access::Member;
use crate::change::{self, Row};
use crate::error::{Error, Result, conflict, invalid, not_found};
use crate::team::done;
use crate::{now, secret};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    ChangeAction, ChangeKind, LibraryChange, Mission, MissionChoice, MissionEdit, MissionSummary,
    PlayedMission, Terrain, TerrainEdit, User,
};
use std::collections::HashSet;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Method, Request, Response};

/// How many changes a list has at most.
const PAGE: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Terrain,
    Mission,
}

impl Kind {
    /// The name of its table, also in the log.
    fn table(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Mission => "missions",
        }
    }
}

/// A row of either table, which have the same columns.
#[derive(Clone, Serialize, Deserialize)]
struct Item {
    id: String,
    name: String,
    content: String,
    revision: u32,
    created_at: i64,
    updated_at: i64,
}

/// A name and a content that were checked.
struct Said {
    name: String,
    content: String,
    revision: u32,
}

/// Answers requests about one of the lists. The parts are what follows its name in the address.
pub async fn respond(
    request: &mut Request,
    parts: &[&str],
    database: &D1Database,
    user: &User,
    kind: Kind,
) -> Result<Response> {
    match (&request.method(), parts) {
        (Method::Get, []) => list(database, kind).await,
        (Method::Post, []) => {
            let said = said(request, database, kind).await?;
            let now = now();
            let new = Item {
                id: secret::random()?,
                name: said.name,
                content: said.content,
                revision: 1,
                created_at: now,
                updated_at: now,
            };
            apply(database, user, kind, None, Some(&new), None).await?;
            answer(kind, new)
        }
        (Method::Get, ["changes"]) => changes(database, kind).await,
        (Method::Post, ["changes", id, "undo"]) => undo(database, user, kind, id).await,
        (Method::Get, [id]) => answer(kind, find(database, kind, id).await?.ok_or_else(not_found)?),
        (Method::Put, [id]) => {
            let said = said(request, database, kind).await?;
            let old = find(database, kind, id).await?.ok_or_else(not_found)?;
            if old.revision != said.revision {
                return Err(changed_meanwhile());
            }
            if old.name == said.name && old.content == said.content {
                return answer(kind, old);
            }
            let new = Item {
                name: said.name,
                content: said.content,
                revision: old.revision + 1,
                updated_at: now(),
                ..old.clone()
            };
            apply(database, user, kind, Some(&old), Some(&new), None).await?;
            answer(kind, new)
        }
        (Method::Delete, [id]) => {
            let old = find(database, kind, id).await?.ok_or_else(not_found)?;
            apply(database, user, kind, Some(&old), None, None).await?;
            done()
        }
        _ => Err(not_found()),
    }
}

fn changed_meanwhile() -> Error {
    conflict("Someone else changed this in the meantime. Look at it again before you change it.")
}

fn parse<T: DeserializeOwned>(item: &Item) -> Result<T> {
    let value = serde_json::to_value(item).map_err(worker::Error::from)?;
    Ok(serde_json::from_value(value).map_err(worker::Error::from)?)
}

fn text(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(value).map_err(worker::Error::from)?)
}

/// Gives something as its record in `shared` has it.
fn answer(kind: Kind, item: Item) -> Result<Response> {
    Ok(match kind {
        Kind::Terrain => Response::from_json(&parse::<Terrain>(&item)?)?,
        Kind::Mission => Response::from_json(&parse::<Mission>(&item)?)?,
    })
}

/// Reads what a player says about a piece or a mission.
async fn said(request: &mut Request, database: &D1Database, kind: Kind) -> Result<Said> {
    let unreadable = |_| invalid("Something is missing or cannot be read.");
    match kind {
        Kind::Terrain => {
            let edit: TerrainEdit = request.json().await.map_err(unreadable)?;
            let edit = edit.checked().map_err(invalid)?;
            Ok(Said {
                name: edit.name,
                content: text(&edit.content)?,
                revision: edit.revision,
            })
        }
        Kind::Mission => {
            let edit: MissionEdit = request.json().await.map_err(unreadable)?;
            let edit = edit.checked().map_err(invalid)?;
            let sized: Vec<Terrain> = all(database, Kind::Terrain).await?;
            let sized: HashSet<_> = sized
                .into_iter()
                .filter(|one| one.content.size.is_some())
                .map(|one| one.id)
                .collect();
            let mut pieces = edit.content.layout.pieces.iter();
            if !pieces.all(|piece| sized.contains(&piece.terrain_id)) {
                return Err(invalid(
                    "A piece on the board is no longer in the list of terrain, or has no size there.",
                ));
            }
            Ok(Said {
                name: edit.name,
                content: text(&edit.content)?,
                revision: edit.revision,
            })
        }
    }
}

async fn find(database: &D1Database, kind: Kind, id: &str) -> Result<Option<Item>> {
    let sql = format!("SELECT * FROM {} WHERE id = ?", kind.table());
    Ok(database
        .prepare(sql)
        .bind(&[id.into()])?
        .first(None)
        .await?)
}

async fn all<T: DeserializeOwned>(database: &D1Database, kind: Kind) -> Result<Vec<T>> {
    let sql = format!(
        "SELECT * FROM {} ORDER BY content ->> '$.origin' COLLATE NOCASE, created_at, rowid",
        kind.table()
    );
    Ok(database.prepare(sql).all().await?.results()?)
}

async fn list(database: &D1Database, kind: Kind) -> Result<Response> {
    match kind {
        Kind::Terrain => Ok(Response::from_json(&all::<Terrain>(database, kind).await?)?),
        Kind::Mission => {
            let missions: Vec<MissionSummary> = database
                .prepare(
                    "SELECT id, name, content ->> '$.kind' AS kind,
                         json_array_length(content, '$.layout.pieces') AS pieces
                     FROM missions ORDER BY name COLLATE NOCASE, created_at, id",
                )
                .all()
                .await?
                .results()?;
            Ok(Response::from_json(&missions)?)
        }
    }
}

/// Finds the missions that have the piece `?` on their board.
const MISSIONS_WITH: &str =
    "SELECT missions.name FROM missions, json_each(missions.content, '$.layout.pieces') AS piece
     WHERE piece.value ->> 'terrain_id' = ?";

/// Changes a row and logs it, or does neither.
async fn apply(
    database: &D1Database,
    user: &User,
    kind: Kind,
    old: Option<&Item>,
    new: Option<&Item>,
    undoes: Option<&str>,
) -> Result<()> {
    let Some(either) = new.or(old) else {
        return Ok(());
    };
    let table = kind.table();
    // The change only happens if its entry in the log is there, and the entry is only written if
    // the row is as it was read and nothing else stands in the way.
    let mut conditions = Vec::new();
    let mut needed: Vec<JsValue> = Vec::new();
    match old {
        Some(old) => {
            conditions.push(format!(
                "EXISTS (SELECT 1 FROM {table} WHERE id = ? AND revision = ?)"
            ));
            needed.extend([(&old.id).into(), old.revision.into()]);
        }
        None => {
            conditions.push(format!("NOT EXISTS (SELECT 1 FROM {table} WHERE id = ?)"));
            needed.push((&either.id).into());
        }
    }
    if kind == Kind::Terrain && old.is_some() && !has_size(new)? {
        let mission = database
            .prepare(format!("{MISSIONS_WITH} LIMIT 1"))
            .bind(&[(&either.id).into()])?
            .first::<String>(Some("name"))
            .await?;
        if let Some(name) = mission {
            return Err(conflict(&format!(
                "The mission “{name}” uses this piece. Take it off that board first."
            )));
        }
        conditions.push(format!("NOT EXISTS ({MISSIONS_WITH})"));
        needed.push((&either.id).into());
    }
    if let (Kind::Mission, Some(new)) = (kind, new) {
        // Someone may have removed a piece since it was checked, or since the change that is undone.
        conditions.push(
            "NOT EXISTS (
                 SELECT 1 FROM json_each(?, '$.layout.pieces') AS piece WHERE NOT EXISTS (
                     SELECT 1 FROM terrain WHERE id = piece.value ->> 'terrain_id'
                         AND content ->> '$.size' IS NOT NULL
                 )
             )"
            .to_owned(),
        );
        needed.push((&new.content).into());
    }

    let entry = secret::random()?;
    let row = |item: Option<&Item>| -> Result<JsValue> {
        Ok(match item {
            Some(item) => text(item)?.into(),
            None => JsValue::NULL,
        })
    };
    let mut values = vec![
        entry.clone().into(),
        (&user.id).into(),
        (now() as f64).into(),
        table.into(),
        (&either.id).into(),
        row(old)?,
        row(new)?,
        undoes.map_or(JsValue::NULL, JsValue::from),
    ];
    values.extend(needed);
    let log = database
        .prepare(format!(
            "INSERT INTO library_changes (id, user_id, made_at, kind, thing_id, old, new, undoes_id)
             SELECT ?, ?, ?, ?, ?, ?, ?, ? WHERE {} RETURNING id",
            conditions.join(" AND ")
        ))
        .bind(&values)?;

    const LOGGED: &str = "EXISTS (SELECT 1 FROM library_changes WHERE id = ?)";
    let change = match (old, new) {
        (_, None) => database
            .prepare(format!("DELETE FROM {table} WHERE id = ? AND {LOGGED}"))
            .bind(&[(&either.id).into(), entry.into()])?,
        (Some(_), Some(new)) => database
            .prepare(format!(
                "UPDATE {table} SET name = ?, content = ?, revision = ?, updated_at = ?
                 WHERE id = ? AND {LOGGED}"
            ))
            .bind(&[
                (&new.name).into(),
                (&new.content).into(),
                new.revision.into(),
                (new.updated_at as f64).into(),
                (&new.id).into(),
                entry.into(),
            ])?,
        (None, Some(new)) => database
            .prepare(format!(
                "INSERT INTO {table} (id, name, content, revision, created_at, updated_at)
                 SELECT ?, ?, ?, ?, ?, ? WHERE {LOGGED}"
            ))
            .bind(&[
                (&new.id).into(),
                (&new.name).into(),
                (&new.content).into(),
                new.revision.into(),
                (new.created_at as f64).into(),
                (new.updated_at as f64).into(),
                entry.into(),
            ])?,
    };
    let done = match database.batch(vec![log, change]).await {
        Ok(done) => done,
        // Only a next game points to a mission.
        Err(error) if error.to_string().contains("constraint failed") => {
            return Err(conflict(
                "A planned game still uses this mission. It may be in a campaign of friends.",
            ));
        }
        Err(error) => return Err(error.into()),
    };
    match done[0].results::<Row>()?.is_empty() {
        true if undoes.is_some() => Err(conflict(
            "This cannot be undone any more, because a piece that it needs is gone or something was changed at the same time.",
        )),
        true => Err(changed_meanwhile()),
        false => Ok(()),
    }
}

/// Whether a piece can be on a board after a change.
fn has_size(item: Option<&Item>) -> Result<bool> {
    let piece = item.map(parse::<Terrain>).transpose()?;
    Ok(piece.is_some_and(|piece| piece.content.size.is_some()))
}

/// A row of the log.
#[derive(Deserialize)]
struct Entry {
    id: String,
    player: String,
    made_at: i64,
    thing_id: String,
    old: Option<String>,
    new: Option<String>,
    undoes_id: Option<String>,
}

impl Entry {
    fn items(&self) -> Result<[Option<Item>; 2]> {
        let item = |text: &Option<String>| -> Result<Option<Item>> {
            let item = text.as_deref().map(serde_json::from_str).transpose();
            Ok(item.map_err(worker::Error::from)?)
        };
        Ok([item(&self.old)?, item(&self.new)?])
    }
}

const ENTRIES: &str = "SELECT library_changes.*, users.name AS player FROM library_changes
     JOIN users ON users.id = library_changes.user_id WHERE library_changes.kind = ?";

/// The latest changes of a list.
async fn changes(database: &D1Database, kind: Kind) -> Result<Response> {
    let entries: Vec<Entry> = database
        .prepare(format!("{ENTRIES} ORDER BY number DESC LIMIT {PAGE}"))
        .bind(&[kind.table().into()])?
        .all()
        .await?
        .results()?;
    let mut changes = Vec::new();
    for entry in entries {
        let [old, new] = entry.items()?;
        let action = match (&old, &new) {
            (None, _) => ChangeAction::Added,
            (_, None) => ChangeAction::Removed,
            _ => ChangeAction::Edited,
        };
        changes.push(LibraryChange {
            id: entry.id,
            player: entry.player,
            made_at: entry.made_at,
            name: new.or(old).map(|item| item.name).unwrap_or_default(),
            action,
            is_undo: entry.undoes_id.is_some(),
        });
    }
    Ok(Response::from_json(&changes)?)
}

/// Makes a row as it was before a change, unless it was changed again since. That is a change too,
/// so it can be undone.
async fn undo(database: &D1Database, user: &User, kind: Kind, id: &str) -> Result<Response> {
    let entry: Entry = database
        .prepare(format!("{ENTRIES} AND library_changes.id = ?"))
        .bind(&[kind.table().into(), id.into()])?
        .first(None)
        .await?
        .ok_or_else(not_found)?;
    let [old, new] = entry.items()?;
    let current = find(database, kind, &entry.thing_id).await?;
    let same = match (&current, &new) {
        (Some(current), Some(new)) => current.name == new.name && current.content == new.content,
        (None, None) => true,
        _ => false,
    };
    if !same {
        return Err(conflict(
            "This was changed again later. Undo the later change first.",
        ));
    }
    let latest = current
        .as_ref()
        .or(old.as_ref())
        .map_or(0, |one| one.revision);
    let undone = old.map(|old| Item {
        revision: latest + 1,
        updated_at: now(),
        ..old
    });
    let undoes = Some(entry.id.as_str());
    apply(
        database,
        user,
        kind,
        current.as_ref(),
        undone.as_ref(),
        undoes,
    )
    .await?;
    done()
}

/// The mission as it is now, with its pieces, for a game that was played with it.
pub async fn played(database: &D1Database, id: &str) -> Result<Option<PlayedMission>> {
    let Some(mission) = find(database, Kind::Mission, id).await? else {
        return Ok(None);
    };
    let terrain = all(database, Kind::Terrain).await?;
    Ok(Some(PlayedMission::new(parse(&mission)?, terrain)))
}

/// Takes the mission off a next game that comes back, if someone removed the mission meanwhile.
/// Otherwise the game could not come back at all.
pub async fn forget_removed(database: &D1Database, game: &mut Row) -> Result<()> {
    const MISSION: &str = "mission_id";
    if let Some(id) = game.get(MISSION).and_then(Value::as_str)
        && find(database, Kind::Mission, id).await?.is_none()
    {
        game.insert(MISSION.to_owned(), Value::Null);
    }
    Ok(())
}

/// Chooses the mission for a next game of a campaign, or takes it off. This is a change of the
/// campaign, so it is in its log.
pub async fn choose(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    game: &str,
) -> Result<Response> {
    let choice: MissionChoice = request
        .json()
        .await
        .map_err(|_| invalid("Choose a mission."))?;
    if let Some(id) = &choice.mission_id {
        find(database, Kind::Mission, id)
            .await?
            .ok_or_else(|| invalid("This mission is gone. Choose another one."))?;
    }
    let row = change::row(database, member, ChangeKind::NextGame, game).await?;
    row.ok_or_else(|| conflict("This game is not planned any more."))?;
    let fields = change::columns(&choice)?;
    change::edit(database, member, ChangeKind::NextGame, game, fields).await?;
    done()
}
