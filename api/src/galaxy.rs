//! What players do in the galaxy. The rules are in the `galaxy` crate, and count the same here and
//! in the app.

use ::galaxy::war::{Deed, Entry, NewEntry, Side, War, can_take_back};
use serde::Deserialize;
use worker::{D1Database, Request, Response};

use crate::access::Member;
use crate::error::{Result, conflict, invalid, not_found};
use crate::now;
use crate::team::done;

/// More than anyone sends: a system of twelve planets with long names.
const LONGEST_DEED: usize = 12_000;

#[derive(Deserialize)]
struct Row {
    number: u32,
    player_id: String,
    made_at: i64,
    deed: String,
}

async fn entries(database: &D1Database, member: &Member) -> Result<Vec<Entry>> {
    let sql = "SELECT number, player_id, made_at, deed FROM galaxy_entries
         WHERE campaign_id = ?1 ORDER BY number";
    let rows: Vec<Row> = member.query(database, sql)?.all().await?.results()?;
    let entries = rows.into_iter().map(|row| {
        Ok(Entry {
            number: row.number,
            player: row.player_id,
            at: row.made_at,
            deed: serde_json::from_str(&row.deed)?,
        })
    });
    let entries: std::result::Result<Vec<_>, serde_json::Error> = entries.collect();
    Ok(entries.map_err(worker::Error::from)?)
}

pub async fn list(database: &D1Database, member: &Member) -> Result<Response> {
    Ok(Response::from_json(&entries(database, member).await?)?)
}

/// Whether both sides are kill teams of this campaign with the right players.
async fn check_sides(database: &D1Database, member: &Member, sides: &[Side; 2]) -> Result<()> {
    let [one, other] = sides;
    let values = [
        member.campaign_id().into(),
        (&one.team).into(),
        (&one.player).into(),
        (&other.team).into(),
        (&other.player).into(),
    ];
    let found: Option<u32> = database
        .prepare(
            "SELECT count(*) AS found FROM teams WHERE campaign_id = ?1
             AND ((id = ?2 AND owner_id = ?3) OR (id = ?4 AND owner_id = ?5))",
        )
        .bind(&values)?
        .first(Some("found"))
        .await?;
    match found {
        Some(2) => Ok(()),
        _ => Err(invalid("Choose a kill team for each of the two players.")),
    }
}

pub async fn add(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let sent: NewEntry = request
        .json()
        .await
        .map_err(|_| invalid("This cannot be done in the galaxy."))?;
    let war = War::of(&entries(database, member).await?);
    let changed =
        || conflict("Someone else did something in the galaxy just now. Look again first.");
    if sent.known != war.entries {
        return Err(changed());
    }
    let deed = war.checked(member.user_id(), sent.deed).map_err(invalid)?;
    if let Deed::Plan { sides, .. } | Deed::Fight { sides, .. } = &deed {
        check_sides(database, member, sides).await?;
    }
    let entry = Entry {
        number: war.entries + 1,
        player: member.user_id().to_owned(),
        at: now(),
        deed,
    };
    let text = serde_json::to_string(&entry.deed).map_err(worker::Error::from)?;
    if text.len() > LONGEST_DEED {
        return Err(invalid("That is too long."));
    }
    // Nothing is added if someone else was faster.
    let added = database
        .prepare(
            "INSERT INTO galaxy_entries (campaign_id, number, player_id, made_at, deed)
             VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING RETURNING number",
        )
        .bind(&[
            member.campaign_id().into(),
            entry.number.into(),
            member.user_id().into(),
            (entry.at as f64).into(),
            text.into(),
        ])?
        .first::<u32>(Some("number"))
        .await?;
    match added {
        Some(_) => Ok(Response::from_json(&entry)?),
        None => Err(changed()),
    }
}

/// Takes back the last entry.
pub async fn take_back(database: &D1Database, member: &Member, number: &str) -> Result<Response> {
    let entries = entries(database, member).await?;
    let last = entries.last().ok_or_else(not_found)?;
    if number != last.number.to_string() {
        return Err(conflict(
            "Something else happened after this. Only the last thing can be taken back.",
        ));
    }
    if !can_take_back(last, member.user_id()) {
        return Err(invalid("Only those who did this can take it back."));
    }
    // Not if something came after it in the meantime.
    database
        .prepare(
            "DELETE FROM galaxy_entries WHERE campaign_id = ?1 AND number = ?2
             AND NOT EXISTS (SELECT 1 FROM galaxy_entries WHERE campaign_id = ?1 AND number > ?2)",
        )
        .bind(&[member.campaign_id().into(), last.number.into()])?
        .run()
        .await?;
    done()
}
