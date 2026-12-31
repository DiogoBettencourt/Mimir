//! What players do in the galaxy, which the campaigns of a War share. The rules are in the `galaxy`
//! crate, and count the same here and in the app.

use ::galaxy::war::{Deed, Entry, NewEntry, War, upsets};
use serde_json::Value;
use shared::{Campaign, ChangeKind};
use worker::{D1Database, D1PreparedStatement, Request, Response};

use crate::access::Member;
use crate::change::{self, Row, Step};
use crate::error::{Result, conflict, invalid, not_found};
use crate::team::done;
use crate::{now, secret};

/// More than anyone sends: a setting with many zones and landmarks.
const LONGEST_DEED: usize = 100_000;

/// Finds everything that happened in the galaxy, in all campaigns of a War.
const ENTRIES: &str = "SELECT * FROM galaxy_entries WHERE war_id = ? ORDER BY number";

/// Whether nothing happened in the galaxy since [`state`]. Takes the War and that state.
pub const UNCHANGED: &str = "(SELECT count(*) || '.' || coalesce(max(number), 0)
    FROM galaxy_entries WHERE war_id = ?) = ?";

fn state(entries: &[Entry]) -> String {
    let last = entries.last().map_or(0, |last| last.number);
    format!("{}.{last}", entries.len())
}

fn read(row: &Row) -> Result<Entry> {
    let text = |name: &str| row.get(name).and_then(Value::as_str).unwrap_or_default();
    // The database gives every number as one with a fraction.
    let number = |name: &str| row.get(name).and_then(Value::as_f64).unwrap_or_default();
    Ok(Entry {
        number: number("number") as u32,
        campaign: text("campaign_id").to_owned(),
        player: text("player_id").to_owned(),
        at: number("made_at") as i64,
        deed: serde_json::from_str(text("deed")).map_err(worker::Error::from)?,
    })
}

async fn entries(database: &D1Database, member: &Member) -> Result<Vec<Entry>> {
    let rows = database.prepare(ENTRIES).bind(&[member.war_id().into()])?;
    let rows = rows.all().await?;
    let rows: Vec<Row> = rows.results()?;
    rows.iter().map(read).collect()
}

/// The galaxy as the players of the War made it, for the campaign of the member.
pub async fn war(database: &D1Database, member: &Member) -> Result<War> {
    Ok(War::of(
        member.campaign_id(),
        &entries(database, member).await?,
    ))
}

pub async fn list(database: &D1Database, member: &Member) -> Result<Response> {
    Ok(Response::from_json(&entries(database, member).await?)?)
}

/// Begins a campaign that was just added, in the system where its War starts. It is not in the log of
/// changes, as with the campaign itself.
pub fn begin(
    database: &D1Database,
    campaign: &Campaign,
    user_id: &str,
) -> Result<D1PreparedStatement> {
    let deed = Deed::Begin {
        system: War::default().home(),
    };
    let deed = serde_json::to_string(&deed).map_err(worker::Error::from)?;
    let statement = database.prepare(
        "INSERT INTO galaxy_entries (id, war_id, campaign_id, number, player_id, made_at, deed)
         SELECT ?1, ?2, ?3, coalesce(max(number), 0) + 1, ?4, ?5, ?6
         FROM galaxy_entries WHERE war_id = ?2",
    );
    Ok(statement.bind(&[
        secret::random()?.into(),
        (&campaign.war_id).into(),
        (&campaign.id).into(),
        user_id.into(),
        (campaign.created_at as f64).into(),
        deed.into(),
    ])?)
}

/// The step that adds something after everything else.
pub fn step(member: &Member, war: &War, deed: &Deed) -> Result<Step> {
    let text = serde_json::to_string(deed).map_err(worker::Error::from)?;
    if text.len() > LONGEST_DEED {
        return Err(invalid("That is too long."));
    }
    let id = secret::random()?;
    let mut row = Row::new();
    let mut set = |name: &str, value: Value| row.insert(name.to_owned(), value);
    set("id", id.clone().into());
    set("war_id", member.war_id().into());
    set("campaign_id", member.campaign_id().into());
    set("number", (war.entries + 1).into());
    set("player_id", member.user_id().into());
    set("made_at", now().into());
    set("deed", text.into());
    Ok(Step::add(ChangeKind::Deed, &id, row))
}

/// Checks changes to the entries, each as the row before and after: nothing may pull the ground from
/// under what happened later. Returns the state that this was decided on, for [`UNCHANGED`].
pub async fn check(
    database: &D1Database,
    member: &Member,
    changes: Vec<(Option<&Row>, Option<&Row>)>,
) -> Result<Option<String>> {
    if changes.is_empty() {
        return Ok(None);
    }
    let before = entries(database, member).await?;
    let mut after = before.clone();
    for (old, new) in changes {
        if let Some(old) = old.map(read).transpose()? {
            after.retain(|entry| entry.number != old.number);
        }
        after.extend(new.map(read).transpose()?);
    }
    after.sort_by_key(|entry| entry.number);
    if upsets(&before, &after) {
        return Err(conflict(
            "Something that happened later in the galaxy needs this. Take that back first.",
        ));
    }
    Ok(Some(state(&before)))
}

pub async fn add(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let sent: NewEntry = request
        .json()
        .await
        .map_err(|_| invalid("The galaxy does not know this."))?;
    match sent.deed {
        Deed::Fight { .. } => {
            return Err(invalid("A game counts once its report is confirmed."));
        }
        Deed::Begin { .. } => return Err(invalid("This campaign has begun already.")),
        _ => {}
    }
    let war = war(database, member).await?;
    if sent.known != war.entries {
        return Err(conflict(
            "Something happened in the galaxy in the meantime. Look at it again.",
        ));
    }
    let deed = war.checked(member.user_id(), sent.deed).map_err(invalid)?;
    let step = step(member, &war, &deed)?;
    change::apply(database, member, vec![step]).await?;
    done()
}

/// Takes something back that is no game. A game no longer counts once its confirmation is taken
/// back.
pub async fn take_back(database: &D1Database, member: &Member, number: &str) -> Result<Response> {
    let found = database
        .prepare("SELECT id, deed FROM galaxy_entries WHERE war_id = ? AND number = ?")
        .bind(&[
            member.war_id().into(),
            number.parse::<u32>().map_err(|_| not_found())?.into(),
        ])?
        .first::<Row>(None)
        .await?
        .ok_or_else(not_found)?;
    let text = |name: &str| found.get(name).and_then(Value::as_str).unwrap_or_default();
    let deed: Deed = serde_json::from_str(text("deed")).map_err(worker::Error::from)?;
    match deed {
        Deed::Fight { .. } => {
            return Err(conflict("Take the confirmation of this game back instead."));
        }
        Deed::Begin { .. } => return Err(conflict("A campaign that has begun stays.")),
        _ => {}
    }
    change::remove(database, member, ChangeKind::Deed, text("id")).await?;
    done()
}
