//! The Kill Team games that players play next, and the reports of those that were played.

use crate::access::Member;
use crate::change::{self, Row, Step};
use crate::error::{Result, conflict, invalid, not_found};
use crate::team::{OPERATIVES, done};
use crate::{galaxy, library, now, secret};
use ::galaxy::place::Place;
use ::galaxy::war::{Deed, Side};
use serde_json::Value;
use shared::{
    Battle, BattleReport, ChangeKind, Deeds, Fighter, GamePlan, NextGame, Operative, Outcome,
    PlayedMission, Team,
};
use worker::{D1Database, Request, Response};

/// Finds the next games of the campaign `?1`, the one that was planned first comes first.
pub const NEXT_GAMES: &str = "SELECT * FROM next_games WHERE campaign_id = ?1 ORDER BY rowid";

/// Finds the reported games of the campaign `?1`, the latest first.
pub const BATTLES: &str =
    "SELECT * FROM battles WHERE campaign_id = ?1 ORDER BY reported_at DESC, rowid DESC";

/// Finds the reported games of all campaigns of the War `?1`, the latest first.
const BATTLES_OF_WAR: &str =
    "SELECT * FROM battles WHERE war_id = ?1 ORDER BY reported_at DESC, rowid DESC";

/// The next game of two players, if they planned one.
async fn next(
    database: &D1Database,
    member: &Member,
    players: [&str; 2],
) -> Result<Option<NextGame>> {
    let games = member.query(database, NEXT_GAMES)?.all().await?;
    let games: Vec<NextGame> = games.results()?;
    let mut games = games.into_iter();
    Ok(games.find(|game| players.iter().all(|player| game.has_player(player))))
}

/// The players who lead two different kill teams, or nothing if they are not that. The teams are
/// those of the War, but only players of the campaign fight in it.
async fn sides(
    database: &D1Database,
    member: &Member,
    one: &str,
    other: &str,
) -> Result<Option<[Side; 2]>> {
    let teams: Vec<Team> = database
        .prepare(
            "SELECT teams.* FROM teams
             JOIN memberships ON memberships.user_id = teams.owner_id
             WHERE teams.war_id = ? AND memberships.campaign_id = ? AND teams.id IN (?, ?)",
        )
        .bind(&[
            member.war_id().into(),
            member.campaign_id().into(),
            one.into(),
            other.into(),
        ])?
        .all()
        .await?
        .results()?;
    let side = |id: &str| {
        let team = teams.iter().find(|team| team.id == id)?;
        Some(Side {
            player: team.owner_id.clone(),
            team: team.id.clone(),
        })
    };
    // The same team twice is found once.
    Ok(match (teams.len(), side(one), side(other)) {
        (2, Some(one), Some(other)) => Some([one, other]),
        _ => None,
    })
}

fn players(sides: &[Side; 2]) -> [&str; 2] {
    sides.each_ref().map(|side| side.player.as_str())
}

/// The columns that say where a game is and who fights.
fn columns(place: Place, [one, other]: [Side; 2]) -> Row {
    let mut fields = Row::new();
    fields.insert("place".to_owned(), place.to_string().into());
    fields.insert("player_a_id".to_owned(), one.player.into());
    fields.insert("team_a_id".to_owned(), one.team.into());
    fields.insert("player_b_id".to_owned(), other.player.into());
    fields.insert("team_b_id".to_owned(), other.team.into());
    fields
}

/// Plans the next game of two players, or changes their plan.
pub async fn plan(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let unusable =
        || invalid("A game needs a planet and two different kill teams of this campaign.");
    let plan: GamePlan = request.json().await.map_err(|_| unusable())?;
    let place: Place = plan.place.parse().map_err(|_| unusable())?;
    let sides = sides(database, member, &plan.team_a_id, &plan.team_b_id).await?;
    let mut sides = sides.ok_or_else(unusable)?;
    let war = galaxy::war(database, member).await?;
    war.can_plan(member.user_id(), place, players(&sides))
        .map_err(invalid)?;
    let before = next(database, member, players(&sides)).await?;

    sides.sort_by(|one, other| one.player.cmp(&other.player));
    let mut fields = columns(place, sides);
    match before {
        Some(game) => {
            change::edit(database, member, ChangeKind::NextGame, &game.id, fields).await?;
        }
        None => {
            let id = secret::random()?;
            fields.insert("id".to_owned(), id.clone().into());
            fields.insert("war_id".to_owned(), member.war_id().into());
            fields.insert("campaign_id".to_owned(), member.campaign_id().into());
            let step = Step::add(ChangeKind::NextGame, &id, fields);
            change::apply(database, member, vec![step]).await?;
        }
    }
    done()
}

/// Calls a next game off. Any player can, as with everything else that they see.
pub async fn call_off(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    change::remove(database, member, ChangeKind::NextGame, id).await?;
    done()
}

/// The columns of a game that keep its mission, or that it had none.
fn kept(mission: Option<&PlayedMission>) -> Result<Row> {
    let (name, mission) = match mission {
        Some(played) => {
            let text = serde_json::to_string(played).map_err(worker::Error::from)?;
            (played.mission.name.clone().into(), text.into())
        }
        None => (Value::Null, Value::Null),
    };
    let mut fields = Row::new();
    fields.insert("mission_name".to_owned(), name);
    fields.insert("mission".to_owned(), mission);
    Ok(fields)
}

/// Reads a report from a request, and turns it into the columns that a player decides about, with
/// whether its mission stays with it. A correction comes with the report as it is.
async fn reported(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    before: Option<&Battle>,
) -> Result<([Side; 2], Row, bool)> {
    let unusable =
        || invalid("A result needs a planet, two kill teams of this campaign and a winner.");
    let report: BattleReport = request.json().await.map_err(|_| unusable())?;
    if let Some(problem) = report.problem() {
        return Err(invalid(problem));
    }
    let place: Place = report.place.parse().map_err(|_| unusable())?;
    let sides = sides(database, member, &report.team_a_id, &report.team_b_id).await?;
    let sides = sides.ok_or_else(unusable)?;
    // Players may have travelled on since they reported their game, so a correction only needs to
    // be right about what it corrects.
    let same = before.is_some_and(|before| {
        before.place == report.place
            && [&before.player_a_id, &before.player_b_id] == sides.each_ref().map(|one| &one.player)
    });
    if !same {
        let war = galaxy::war(database, member).await?;
        war.can_fight(place, players(&sides)).map_err(invalid)?;
    }
    let fighters = before.map_or(&[][..], |before| &before.fighters);
    let fighters = checked_fighters(database, member, &report, fighters).await?;
    let mut fields = columns(place, sides.clone());
    let mut set = |name: &str, value: Value| fields.insert(name.to_owned(), value);
    let outcome = serde_json::to_value(report.outcome).map_err(worker::Error::from)?;
    set("outcome", outcome);
    set("story", report.story.trim().into());
    set("fighters", fighters);
    set("reported_by_id", member.user_id().into());
    Ok((sides, fields, report.has_mission))
}

/// The operatives in a report, as their column keeps them. They must belong to its teams, and those
/// who fell in a game that counts, in any campaign of the War, are not added to another.
async fn checked_fighters(
    database: &D1Database,
    member: &Member,
    report: &BattleReport,
    before: &[Fighter],
) -> Result<Value> {
    if report.fighters.is_empty() {
        return Ok(Value::Null);
    }
    let mut fighters = report.fighters.clone();
    for one in &mut fighters {
        one.scar = one.scar.trim().to_owned();
    }
    let found = database
        .batch(vec![
            member.shared_query(database, OPERATIVES)?,
            member.shared_query(database, BATTLES_OF_WAR)?,
        ])
        .await?;
    let operatives: Vec<Operative> = found[0].results()?;
    let battles: Vec<Battle> = found[1].results()?;
    for one in &fighters {
        let mut operatives = operatives.iter();
        let operative = operatives.find(|operative| operative.id == one.operative_id);
        let operative = operative
            .filter(|one| [&report.team_a_id, &report.team_b_id].contains(&&one.team_id))
            .ok_or_else(|| invalid("Only operatives of the two kill teams can fight."))?;
        let is_new = before
            .iter()
            .all(|other| other.operative_id != operative.id);
        if is_new && Deeds::of(&operative.id, &battles).fell.is_some() {
            return Err(invalid(&format!(
                "{} fell in another game.",
                operative.name
            )));
        }
    }
    let text = serde_json::to_string(&fighters).map_err(worker::Error::from)?;
    Ok(text.into())
}

fn record<T: serde::de::DeserializeOwned>(row: Row) -> Result<T> {
    Ok(serde_json::from_value(Value::Object(row)).map_err(worker::Error::from)?)
}

/// Finds a game with its row, so that a change can be decided on exactly what was read.
async fn find(database: &D1Database, member: &Member, id: &str) -> Result<(Battle, Row)> {
    let row = change::row(database, member, ChangeKind::Battle, id).await?;
    let row = row.ok_or_else(not_found)?;
    Ok((record(row.clone())?, row))
}

fn only_unconfirmed(battle: &Battle) -> Result<()> {
    match battle.is_confirmed() {
        true => Err(conflict(
            "This result is confirmed. Take the confirmation back first.",
        )),
        false => Ok(()),
    }
}

/// Reports a game that was played. It ends what the two players had planned, wherever that was, but
/// changes nothing else until another player confirms it. The mission of the plan stays with the
/// game as it is now.
pub async fn report(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let (sides, mut fields, has_mission) = reported(request, database, member, None).await?;
    let id = secret::random()?;
    fields.insert("id".to_owned(), id.clone().into());
    fields.insert("war_id".to_owned(), member.war_id().into());
    fields.insert("campaign_id".to_owned(), member.campaign_id().into());
    fields.insert("reported_at".to_owned(), now().into());
    fields.insert("confirmed_by_id".to_owned(), Value::Null);
    fields.insert("confirmed_at".to_owned(), Value::Null);
    let plan = next(database, member, players(&sides)).await?;
    let mission = plan.as_ref().and_then(|plan| plan.mission_id.as_deref());
    let mission = match mission.filter(|_| has_mission) {
        Some(id) => library::played(database, id).await?,
        None => None,
    };
    fields.extend(kept(mission.as_ref())?);
    let battle: Battle = record(fields.clone())?;
    let mut steps = vec![Step::add(ChangeKind::Battle, &id, fields)];
    if let Some(plan) = plan
        && let Some(row) = change::row(database, member, ChangeKind::NextGame, &plan.id).await?
    {
        steps.push(Step::remove(ChangeKind::NextGame, &plan.id, row));
    }
    change::apply(database, member, steps).await?;
    Ok(Response::from_json(&battle)?)
}

/// Corrects a report that nobody has confirmed. Any player can do that, and it is then their word,
/// so someone else has to confirm it.
pub async fn correct(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    only_unconfirmed(&battle)?;
    let (_, mut fields, has_mission) = reported(request, database, member, Some(&battle)).await?;
    if !has_mission {
        fields.extend(kept(None)?);
    }
    if let Some(step) = Step::edit(ChangeKind::Battle, id, row, fields) {
        change::apply(database, member, vec![step]).await?;
    }
    done()
}

/// The mission that a game was played with, as it was then.
pub async fn mission(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let (_, row) = find(database, member, id).await?;
    let mission = row.get("mission").and_then(Value::as_str);
    let mission: PlayedMission =
        serde_json::from_str(mission.ok_or_else(not_found)?).map_err(worker::Error::from)?;
    Ok(Response::from_json(&mission)?)
}

/// What the players of a game had planned before its report ended that, unless they planned
/// something else since.
async fn ended_plan(
    database: &D1Database,
    member: &Member,
    battle: &str,
) -> Result<Option<(NextGame, Row)>> {
    let plan: Option<String> = database
        .prepare(
            "SELECT old FROM changes
             WHERE campaign_id = ?1 AND kind = 'next_game' AND new IS NULL AND together_id = (
                 SELECT together_id FROM changes
                 WHERE campaign_id = ?1 AND kind = 'battle' AND thing_id = ?2 AND old IS NULL
                 ORDER BY number DESC LIMIT 1
             )",
        )
        .bind(&[member.campaign_id().into(), battle.into()])?
        .first(Some("old"))
        .await?;
    let Some(plan) = plan else {
        return Ok(None);
    };
    let mut row: Row = serde_json::from_str(&plan).map_err(worker::Error::from)?;
    library::forget_removed(database, &mut row).await?;
    let plan: NextGame = record(row.clone())?;
    let players = [plan.player_a_id.as_str(), &plan.player_b_id];
    let is_free = next(database, member, players).await?.is_none();
    let sides = sides(database, member, &plan.team_a_id, &plan.team_b_id).await?;
    Ok((is_free && sides.is_some()).then_some((plan, row)))
}

/// Removes a report that nobody has confirmed. The plan that it ended comes back, with its mission.
pub async fn withdraw(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    only_unconfirmed(&battle)?;
    let mut steps = vec![Step::remove(ChangeKind::Battle, id, row)];
    if let Some((plan, row)) = ended_plan(database, member, id).await? {
        steps.push(Step::add(ChangeKind::NextGame, &plan.id, row));
    }
    change::apply(database, member, steps).await?;
    done()
}

/// Confirms a report, so that the game counts in the galaxy. The player sends the report as they
/// saw it, so that nobody confirms something that was corrected in the meantime.
pub async fn confirm(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    let (battle, row) = find(database, member, id).await?;
    if battle.is_confirmed() {
        return done();
    }
    if !battle.can_be_confirmed_by(member.user_id()) {
        return Err(conflict(
            "This is your own report. Another player has to confirm it.",
        ));
    }
    let seen: Option<Battle> = request.json().await.ok();
    if seen.as_ref() != Some(&battle) {
        return Err(conflict(
            "This report was corrected in the meantime. Look at it again.",
        ));
    }

    let mut fields = Row::new();
    fields.insert("confirmed_by_id".to_owned(), member.user_id().into());
    fields.insert("confirmed_at".to_owned(), now().into());
    let mut steps: Vec<_> = Step::edit(ChangeKind::Battle, id, row, fields)
        .into_iter()
        .collect();
    let side = |player: &str, team: &str| Side {
        player: player.to_owned(),
        team: team.to_owned(),
    };
    let fight = Deed::Fight {
        battle: battle.id.clone(),
        place: battle.place.parse().map_err(|_| not_found())?,
        sides: [
            side(&battle.player_a_id, &battle.team_a_id),
            side(&battle.player_b_id, &battle.team_b_id),
        ],
        winner: match battle.outcome {
            Outcome::SideA => Some(0),
            Outcome::SideB => Some(1),
            Outcome::Draw => None,
        },
    };
    let war = galaxy::war(database, member).await?;
    // Another game may have given the planet to someone who was not in this one.
    let fight = war.checked(member.user_id(), fight).map_err(conflict)?;
    steps.push(galaxy::step(member, &war, &fight)?);
    change::apply(database, member, steps).await?;
    done()
}

/// Takes the confirmation of a result back. The game no longer counts in the galaxy then, and what
/// came after it is worked out without it.
pub async fn unconfirm(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    let (battle, _) = find(database, member, id).await?;
    if !battle.is_confirmed() {
        return Err(conflict("Nobody has confirmed this result."));
    }
    // Nothing else can change a confirmed result, so the latest change is what confirmed it.
    let latest: Option<String> = database
        .prepare(
            "SELECT id FROM changes WHERE campaign_id = ? AND kind = 'battle' AND thing_id = ?
             ORDER BY number DESC LIMIT 1",
        )
        .bind(&[member.campaign_id().into(), id.into()])?
        .first(Some("id"))
        .await?;
    change::undo(database, member, &latest.ok_or_else(not_found)?).await?;
    done()
}
