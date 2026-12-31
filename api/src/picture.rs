//! The pictures of lore entries and the icons of factions. Their files are in a bucket that only
//! this server can read. A player gets one through an entry that has it and that they may see, or
//! through a faction of their War.

use crate::access::Member;
use crate::change::Row;
use crate::error::{self, Result, invalid};
use crate::jpeg::Jpeg;
use crate::{now, secret};
use serde_json::Value;
use shared::{ICON_SIDE, LARGEST_PICTURE, PICTURE_SIDE, Picture};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Env, Request, Response, ResponseBuilder};

/// The name of the bucket in `wrangler.toml`.
const BUCKET: &str = "IMAGES";

const DAY: i64 = 24 * 60 * 60;
/// How long a picture stays after nothing has it any more, so that an undo can bring it back.
const KEPT: i64 = 30 * DAY;
/// How many pictures a player can add in a day. It keeps the storage from filling up.
const MOST_A_DAY: i32 = 100;

/// Which pictures an entry or a faction has, of those in the table `pictures`.
const USED: &str = "(pictures.id IN (
    SELECT one.value ->> 'id' FROM lore_entries, json_each(lore_entries.pictures) AS one
) OR pictures.id IN (SELECT icon FROM factions WHERE icon IS NOT NULL))";

/// Keeps a picture that an entry or a faction can have from now on.
pub async fn add(
    request: &mut Request,
    env: &Env,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let too_large = || invalid("This picture is too large.");
    // Before reading it, because it could be larger than the memory of the server.
    let length = request.headers().get("Content-Length")?;
    let length = length.and_then(|length| length.parse::<usize>().ok());
    if length.is_none_or(|length| length > LARGEST_PICTURE) {
        return Err(too_large());
    }
    let file = Jpeg::read(&request.bytes().await?)
        .ok_or_else(|| invalid("This is not a picture that Mimir can show."))?;
    if file.width.max(file.height) > PICTURE_SIDE {
        return Err(too_large());
    }
    let picture = Picture {
        id: secret::random()?,
        about: String::new(),
        width: file.width,
        height: file.height,
    };
    let now = now();
    let added = database
        .prepare(
            "INSERT INTO pictures (id, campaign_id, added_by_id, added_at, width, height)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6 WHERE ?7 > (
                 SELECT count(*) FROM pictures WHERE added_by_id = ?3 AND added_at > ?8
             ) RETURNING id",
        )
        .bind(&[
            (&picture.id).into(),
            member.campaign_id().into(),
            member.user_id().into(),
            (now as f64).into(),
            picture.width.into(),
            picture.height.into(),
            MOST_A_DAY.into(),
            ((now - DAY) as f64).into(),
        ])?
        .first::<String>(Some("id"))
        .await?;
    if added.is_none() {
        return Err(invalid(
            "You added many pictures today. Add this one tomorrow.",
        ));
    }
    let bucket = env.bucket(BUCKET)?;
    bucket.put(&picture.id, file.bytes).execute().await?;
    Ok(Response::from_json(&picture)?)
}

/// The file of a picture, if the player may see an entry that has it.
pub async fn show(
    request: &Request,
    env: &Env,
    database: &D1Database,
    member: &Member,
    entry: &str,
    id: &str,
) -> Result<Response> {
    if !member.sees_picture(database, entry, id).await? {
        return Err(error::not_found());
    }
    file(request, env, id).await
}

/// The file of an icon, if a faction of the player's War has it.
pub async fn show_icon(
    request: &Request,
    env: &Env,
    database: &D1Database,
    member: &Member,
    faction: &str,
    id: &str,
) -> Result<Response> {
    let found = database
        .prepare("SELECT id FROM factions WHERE war_id = ? AND id = ? AND icon = ?")
        .bind(&[member.war_id().into(), faction.into(), id.into()])?
        .first::<String>(Some("id"))
        .await?;
    match found {
        Some(_) => file(request, env, id).await,
        None => Err(error::not_found()),
    }
}

/// Answers with a file. Check first that the player may see it.
async fn file(request: &Request, env: &Env, id: &str) -> Result<Response> {
    // A browser may keep it, but has to ask each time whether its player may still see it. The file
    // of a picture never changes, so its ID is enough to compare.
    let tag = format!("\"{id}\"");
    let response = ResponseBuilder::new()
        .with_header("Cache-Control", "private, no-cache")?
        .with_header("ETag", &tag)?;
    let known = request.headers().get("If-None-Match")?;
    if known.is_some_and(|known| known.contains(&tag)) {
        return Ok(response.with_status(304).empty());
    }
    let file = env.bucket(BUCKET)?.get(id).execute().await?;
    let file = file.ok_or_else(error::not_found)?;
    let body = file.body().ok_or_else(error::not_found)?;
    Ok(response
        .with_header("Content-Type", "image/jpeg")?
        .with_header("X-Content-Type-Options", "nosniff")?
        .with_header("Cross-Origin-Resource-Policy", "same-origin")?
        .body(body.response_body()?))
}

/// Those of the pictures that an entry can have: the ones that it has already, and others from its
/// War that are not about to be removed. With `by`, only that player can have added these.
/// Otherwise anyone could look at a picture by adding it to an entry of their own.
pub async fn known(
    database: &D1Database,
    member: &Member,
    wanted: &[Picture],
    current: &[Picture],
    by: Option<&str>,
) -> Result<Vec<Picture>> {
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let text = |list| serde_json::to_string(list).map_err(worker::Error::from);
    let found = database
        .prepare(
            "SELECT pictures.id, wanted.value ->> 'about' AS about, pictures.width, pictures.height
             FROM json_each(?2) AS wanted JOIN pictures ON pictures.id = wanted.value ->> 'id'
             WHERE pictures.campaign_id IN (SELECT id FROM campaigns WHERE war_id = ?1) AND (
                 pictures.id IN (SELECT value ->> 'id' FROM json_each(?3))
                 OR ((?4 IS NULL OR pictures.added_by_id = ?4)
                     AND (pictures.unused_since IS NULL OR pictures.unused_since > ?5))
             )
             ORDER BY wanted.key",
        )
        .bind(&[
            member.war_id().into(),
            text(wanted)?.into(),
            text(current)?.into(),
            by.map_or(JsValue::NULL, JsValue::from),
            ((now() - KEPT) as f64).into(),
        ])?
        .all()
        .await?;
    Ok(found.results()?)
}

/// A picture as [`known`] looks for it.
fn wanted(id: &str) -> Picture {
    Picture {
        id: id.to_owned(),
        about: String::new(),
        width: 0,
        height: 0,
    }
}

/// Whether a faction can have a picture as its icon: the one that it has already, or a small square
/// that the player added. The same rule as for entries, so that no icon shows a hidden picture.
pub async fn can_be_icon(
    database: &D1Database,
    member: &Member,
    id: &str,
    current: Option<&str>,
) -> Result<bool> {
    let current: Vec<_> = current.map(wanted).into_iter().collect();
    let by = Some(member.user_id());
    let found = known(database, member, &[wanted(id)], &current, by).await?;
    let fits = |one: &Picture| one.width == one.height && one.width <= ICON_SIDE;
    Ok(found.first().is_some_and(fits))
}

/// Takes an icon that is gone off a faction that an undo changes or brings back.
pub async fn forget_removed_icon(
    database: &D1Database,
    member: &Member,
    current: Option<&Row>,
    faction: &mut Row,
) -> Result<()> {
    const ICON: &str = "icon";
    let read = |row: &Row| row.get(ICON).and_then(Value::as_str).map(wanted);
    if let Some(icon) = read(faction) {
        let current: Vec<_> = current.and_then(read).into_iter().collect();
        if known(database, member, &[icon], &current, None)
            .await?
            .is_empty()
        {
            faction.insert(ICON.to_owned(), Value::Null);
        }
    }
    Ok(())
}

/// Takes pictures that are gone off an entry that an undo changes or brings back.
pub async fn forget_removed(
    database: &D1Database,
    member: &Member,
    current: Option<&Row>,
    entry: &mut Row,
) -> Result<()> {
    const PICTURES: &str = "pictures";
    let read = |row: &Row| -> Result<Vec<Picture>> {
        let text = row.get(PICTURES).and_then(Value::as_str);
        let list = text.map(serde_json::from_str).transpose();
        Ok(list.map_err(worker::Error::from)?.unwrap_or_default())
    };
    let wanted = read(entry)?;
    let current = current.map(read).transpose()?.unwrap_or_default();
    let known = known(database, member, &wanted, &current, None).await?;
    if known.len() < wanted.len() {
        let text = serde_json::to_string(&known).map_err(worker::Error::from)?;
        let text = (!known.is_empty()).then_some(text);
        entry.insert(PICTURES.to_owned(), text.into());
    }
    Ok(())
}

/// Removes the files of pictures that nothing has had for a while. Runs once a day.
pub async fn clean_up(env: &Env) -> Result<()> {
    let database = env.d1("DB")?;
    let now = now();
    let found = database
        .batch(vec![
            database.prepare(format!(
                "UPDATE pictures SET unused_since = NULL WHERE unused_since IS NOT NULL AND {USED}"
            )),
            database
                .prepare(format!(
                    "UPDATE pictures SET unused_since = ? WHERE unused_since IS NULL AND NOT {USED}"
                ))
                .bind(&[(now as f64).into()])?,
            // A day later than an undo could still bring one back, so that it does not lose its
            // file at the same moment. The bucket removes at most 1000 files at once.
            database
                .prepare("SELECT id FROM pictures WHERE unused_since < ? LIMIT 1000")
                .bind(&[((now - KEPT - DAY) as f64).into()])?,
        ])
        .await?;
    let ids: Vec<Row> = found[2].results()?;
    let ids = ids.iter().filter_map(|row| row.get("id")?.as_str());
    let ids: Vec<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(());
    }
    let text = serde_json::to_string(&ids).map_err(worker::Error::from)?;
    env.bucket(BUCKET)?.delete_multiple(ids).await?;
    database
        .prepare("DELETE FROM pictures WHERE id IN (SELECT value FROM json_each(?))")
        .bind(&[text.into()])?
        .run()
        .await?;
    Ok(())
}
