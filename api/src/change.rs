//! Changes to campaigns, the log of them, and undoing them.
//!
//! Every change goes through [`apply`], also those of [`edit`], [`remove`] and [`undo`]. It writes
//! them to the log in the same transaction. Never change a campaign's tables in another way.

use crate::access::Member;
use crate::error::{self, Result};
use crate::{faction, galaxy, library, picture};
use crate::{now, secret};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use shared::{ChangeAction, ChangeKind, ChangeSummary};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Url};

/// How many changes a list has at most.
const PAGE: usize = 50;

/// When a record was last changed. It changes along with everything else, so it does not count as
/// a change of its own.
const UPDATED_AT: &str = "updated_at";

/// A row of a table, by column.
pub type Row = Map<String, Value>;

/// The columns of a record.
pub fn columns(record: &impl Serialize) -> Result<Row> {
    match serde_json::to_value(record).map_err(worker::Error::from)? {
        Value::Object(row) => Ok(row),
        other => Err(worker::Error::RustError(format!("{other} is not a record")).into()),
    }
}

/// Which changes the player `?2` may see in the campaign `?1`.
///
/// The War has the galaxy, the factions and the kill teams, so what was done with them in its other
/// campaigns is among them. Not if it was made together with a change to such a campaign, as when a
/// battle counts: it is undone as one, and only from there.
///
/// For lore, the player must be allowed to see the entry before the change, after it, and as it
/// is now or was last. Otherwise the log would show what an entry said before it was published, or
/// what it said before it became private.
const VISIBLE_CHANGES: &str = "(changes.campaign_id = ?1 OR (
    changes.kind IN ('deed', 'faction', 'team', 'operative') AND changes.campaign_id IN (
        SELECT id FROM campaigns WHERE war_id = (SELECT war_id FROM campaigns WHERE id = ?1)
    ) AND NOT EXISTS (
        SELECT 1 FROM changes AS other WHERE other.together_id = changes.together_id
            AND other.kind NOT IN ('deed', 'faction', 'team', 'operative')
    )
)) AND (
    changes.kind <> 'lore_entry' OR (
        (changes.old IS NULL OR changes.old ->> 'visibility' = 'public'
            OR changes.old ->> 'author_id' = ?2 OR changes.old ->> 'shared_with_id' = ?2)
        AND (changes.new IS NULL OR changes.new ->> 'visibility' = 'public'
            OR changes.new ->> 'author_id' = ?2 OR changes.new ->> 'shared_with_id' = ?2)
        AND (
            SELECT last.state ->> 'visibility' = 'public'
                OR last.state ->> 'author_id' = ?2 OR last.state ->> 'shared_with_id' = ?2
            FROM (
                SELECT coalesce(later.new, later.old) AS state FROM changes AS later
                WHERE later.campaign_id = ?1 AND later.kind = changes.kind
                    AND later.thing_id = changes.thing_id
                ORDER BY later.number DESC LIMIT 1
            ) AS last
        )
    )
)";

fn table(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Campaign => "campaigns",
        ChangeKind::Faction => "factions",
        ChangeKind::LoreEntry => "lore_entries",
        ChangeKind::NextGame => "next_games",
        ChangeKind::Battle => "battles",
        ChangeKind::Deed => "galaxy_entries",
        ChangeKind::Team => "teams",
        ChangeKind::Operative => "operatives",
    }
}

/// One change of a record. Changes that only make sense together are made as one.
pub struct Step {
    kind: ChangeKind,
    id: String,
    /// The row that the change was decided on. Nothing happens if it is no longer like this.
    old: Option<Row>,
    new: Option<Row>,
    /// The change that this one undoes, if any.
    undoes: Option<String>,
}

impl Step {
    /// Adds a record. Its fields are the columns of its table.
    pub fn add(kind: ChangeKind, id: &str, record: Row) -> Self {
        Self::new(kind, id, None, Some(record))
    }

    /// Gives some fields of a record new values, or does nothing if they have them already.
    pub fn edit(kind: ChangeKind, id: &str, old: Row, fields: Row) -> Option<Self> {
        let mut new = old.clone();
        new.extend(fields);
        let changed = !differences(&old, &new).is_empty();
        changed.then(|| Self::new(kind, id, Some(old), Some(new)))
    }

    pub fn remove(kind: ChangeKind, id: &str, old: Row) -> Self {
        Self::new(kind, id, Some(old), None)
    }

    fn new(kind: ChangeKind, id: &str, old: Option<Row>, new: Option<Row>) -> Self {
        Self {
            kind,
            id: id.to_owned(),
            old,
            new,
            undoes: None,
        }
    }
}

/// Reads a row of the member's campaign, or of what its War shares, whether or not the member may
/// see it.
pub async fn row(
    database: &D1Database,
    member: &Member,
    kind: ChangeKind,
    id: &str,
) -> Result<Option<Row>> {
    let (condition, owner) = match kind {
        ChangeKind::Campaign => ("id = ? AND id = ?", member.campaign_id()),
        ChangeKind::Deed | ChangeKind::Faction | ChangeKind::Team | ChangeKind::Operative => {
            ("war_id = ? AND id = ?", member.war_id())
        }
        _ => ("campaign_id = ? AND id = ?", member.campaign_id()),
    };
    let values = [owner.into(), id.into()];
    let sql = format!("SELECT * FROM {} WHERE {condition}", table(kind));
    Ok(database
        .prepare(sql)
        .bind(&values)?
        .first::<Row>(None)
        .await?)
}

/// Gives some fields of a record new values. Check first that the member may see the record.
pub async fn edit(
    database: &D1Database,
    member: &Member,
    kind: ChangeKind,
    id: &str,
    fields: Row,
) -> Result<()> {
    let old = row(database, member, kind, id)
        .await?
        .ok_or_else(error::not_found)?;
    match Step::edit(kind, id, old, fields) {
        Some(step) => apply(database, member, vec![step]).await,
        None => Ok(()),
    }
}

/// Removes a record. Check first that the member may see it.
pub async fn remove(
    database: &D1Database,
    member: &Member,
    kind: ChangeKind,
    id: &str,
) -> Result<()> {
    let old = row(database, member, kind, id)
        .await?
        .ok_or_else(error::not_found)?;
    apply(database, member, vec![Step::remove(kind, id, old)]).await
}

/// Makes changes as one, in the given order, and logs each of them.
///
/// If any of the rows is no longer as it was read, because someone else was faster, nothing
/// happens and the player gets an error. Several changes are also undone as one, so never put lore
/// that a player may not see together with something that everyone sees.
pub async fn apply(database: &D1Database, member: &Member, mut steps: Vec<Step>) -> Result<()> {
    if steps.is_empty() {
        return Ok(());
    }
    for step in &steps {
        if step.kind == ChangeKind::Operative && step.new.is_none() {
            has_not_fought(database, member, &step.id).await?;
        }
        if step.kind == ChangeKind::Faction && step.new.is_none() {
            faction::is_unused(database, member, &step.id).await?;
        }
    }
    let in_galaxy = steps.iter().filter(|step| step.kind == ChangeKind::Deed);
    let in_galaxy = in_galaxy.map(|step| (step.old.as_ref(), step.new.as_ref()));
    let last_deed = galaxy::check(database, member, in_galaxy.collect()).await?;
    let now = now();
    let together = match steps.len() {
        1 => JsValue::NULL,
        _ => secret::random()?.into(),
    };
    // Comparing every column finds changes that another player made in the meantime.
    let mut conditions = Vec::new();
    let mut all_old_values = Vec::new();
    for Step { kind, old, new, .. } in &mut steps {
        if let Some(time) = new.as_mut().and_then(|new| new.get_mut(UPDATED_AT)) {
            *time = now.into();
        }
        if let Some(old) = old {
            let table = table(*kind);
            // A query can only take 100 values, so a row travels as one where it can. Numbers with
            // a fraction could come out of the text a little different.
            if old.values().any(Value::is_f64) {
                conditions.push(format!(
                    "EXISTS (SELECT 1 FROM {table} WHERE {})",
                    unchanged(old)
                ));
                all_old_values.extend(old.values().map(to_js));
            } else {
                let same = old.keys().map(|name| format!("{name} IS was ->> '{name}'"));
                let same = same.collect::<Vec<_>>().join(" AND ");
                conditions.push(format!(
                    "EXISTS (SELECT 1 FROM {table}, (SELECT ? AS was) WHERE {same})"
                ));
                all_old_values.push(Value::Object(old.clone()).to_string().into());
            }
        }
    }
    if let Some(state) = last_deed {
        conditions.push(galaxy::UNCHANGED.to_owned());
        all_old_values.extend([member.war_id().into(), state.into()]);
    }
    let condition = match conditions.is_empty() {
        true => String::new(),
        false => format!("WHERE {}", conditions.join(" AND ")),
    };

    let text = |row: &Option<Row>| -> JsValue {
        row.as_ref().map_or(JsValue::NULL, |row| {
            Value::Object(row.clone()).to_string().into()
        })
    };
    // The log comes first. It is only written while all rows are as they were, and each change
    // only happens if its entry in the log is there. So either everything happens or nothing.
    let mut logs = Vec::new();
    let mut changes = Vec::new();
    for step in &steps {
        let entry = secret::random()?;
        let mut values: Vec<JsValue> = vec![
            entry.clone().into(),
            member.campaign_id().into(),
            member.user_id().into(),
            (now as f64).into(),
            kind_name(step.kind)?.into(),
            (&step.id).into(),
            text(&step.old),
            text(&step.new),
            step.undoes.as_ref().map_or(JsValue::NULL, JsValue::from),
            together.clone(),
        ];
        values.extend(all_old_values.iter().cloned());
        logs.push(
            database
                .prepare(format!(
                    "INSERT INTO changes
                         (id, campaign_id, user_id, made_at, kind, thing_id, old, new, undoes_id, together_id)
                     SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ? {condition} RETURNING id"
                ))
                .bind(&values)?,
        );
        if let Some((sql, mut values)) = statement(step) {
            values.push(entry.into());
            changes.push(database.prepare(sql).bind(&values)?);
        }
    }
    logs.extend(changes);

    let done = match database.batch(logs).await {
        Ok(done) => done,
        Err(error) if error.to_string().contains("constraint failed") => {
            return Err(error::conflict(
                "Something else still uses this or takes its place, or it needs something that is gone.",
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if done[0].results::<Row>()?.is_empty() {
        return Err(error::conflict(
            "Someone else changed this at the same time. Look at it again.",
        ));
    }
    Ok(())
}

/// Refuses to remove an operative whom a game names. The database cannot do that, because the names
/// are in a list inside the row of the game.
async fn has_not_fought(database: &D1Database, member: &Member, id: &str) -> Result<()> {
    let game = database
        .prepare(
            "SELECT battles.id FROM battles, json_each(battles.fighters) AS fighter
             WHERE battles.war_id = ? AND fighter.value ->> 'operative_id' = ? LIMIT 1",
        )
        .bind(&[member.war_id().into(), id.into()])?
        .first::<String>(Some("id"))
        .await?;
    match game {
        Some(_) => Err(error::conflict(
            "This operative has fought in a game, and is remembered.",
        )),
        None => Ok(()),
    }
}

/// Finds a row while it is as given. Takes the values of all its columns.
fn unchanged(old: &Row) -> String {
    let conditions: Vec<String> = old.keys().map(|name| format!("{name} IS ?")).collect();
    conditions.join(" AND ")
}

/// Changes the row of a step, and the values for that. The last value has to be the ID of its entry
/// in the log.
fn statement(step: &Step) -> Option<(String, Vec<JsValue>)> {
    const LOGGED: &str = "EXISTS (SELECT 1 FROM changes WHERE id = ?)";
    let table = table(step.kind);
    let values = |row: &Row| row.values().map(to_js).collect::<Vec<_>>();
    Some(match (&step.old, &step.new) {
        (Some(old), Some(new)) => {
            let names: Vec<String> = new.keys().map(|name| format!("{name} = ?")).collect();
            (
                format!(
                    "UPDATE {table} SET {} WHERE {} AND {LOGGED}",
                    names.join(", "),
                    unchanged(old)
                ),
                [values(new), values(old)].concat(),
            )
        }
        (Some(old), None) => (
            format!("DELETE FROM {table} WHERE {} AND {LOGGED}", unchanged(old)),
            values(old),
        ),
        (None, Some(new)) => {
            let names: Vec<&str> = new.keys().map(String::as_str).collect();
            let marks = vec!["?"; names.len()].join(", ");
            (
                format!(
                    "INSERT INTO {table} ({}) SELECT {marks} WHERE {LOGGED}",
                    names.join(", ")
                ),
                values(new),
            )
        }
        (None, None) => return None,
    })
}

/// The latest changes that the member may see, or those before the change `?before=<id>`.
pub async fn list(database: &D1Database, member: &Member, url: &Url) -> Result<Vec<ChangeSummary>> {
    let before = url
        .query_pairs()
        .find_map(|(key, value)| (key == "before").then(|| value.into_owned()));
    let entries: Vec<Entry> = database
        .prepare(format!(
            "SELECT id, user_id, made_at, kind, thing_id, old, new, undoes_id FROM changes
             WHERE {VISIBLE_CHANGES} AND (?3 IS NULL OR number < (
                 SELECT number FROM changes WHERE id = ?3
             ))
             ORDER BY number DESC LIMIT {PAGE}"
        ))
        .bind(&[
            member.campaign_id().into(),
            member.user_id().into(),
            before.map_or(JsValue::NULL, JsValue::from),
        ])?
        .all()
        .await?
        .results()?;
    entries.into_iter().map(Entry::summary).collect()
}

/// Undoes a change that the member may see, with everything that was changed together with it. The
/// undo is a change too, which can be undone.
///
/// An edit gives back only the fields that it changed, so later edits of other fields stay. If
/// what it changed was changed again, the later change has to be undone first.
pub async fn undo(database: &D1Database, member: &Member, id: &str) -> Result<()> {
    let entries: Vec<Entry> = database
        .prepare(format!(
            "SELECT id, user_id, made_at, kind, thing_id, old, new, undoes_id FROM changes
             WHERE {VISIBLE_CHANGES} AND (id = ?3 OR together_id = (
                 SELECT together_id FROM changes WHERE id = ?3
             ))
             ORDER BY number DESC"
        ))
        .bind(&[
            member.campaign_id().into(),
            member.user_id().into(),
            id.into(),
        ])?
        .all()
        .await?
        .results()?;
    if !entries.iter().any(|entry| entry.id == id) {
        return Err(error::not_found());
    }
    let mut steps = Vec::new();
    for entry in entries {
        let (old, new) = entry.rows()?;
        let current = row(database, member, entry.kind, &entry.thing_id).await?;
        let mut undone = undone(entry.kind, old, new, current.clone()).ok_or_else(|| {
            error::conflict("This was changed again later. Undo the later change first.")
        })?;
        if entry.kind == ChangeKind::NextGame
            && current.is_none()
            && let Some(game) = &mut undone
        {
            library::forget_removed(database, game).await?;
        }
        if entry.kind == ChangeKind::LoreEntry
            && let Some(lore) = &mut undone
        {
            picture::forget_removed(database, member, current.as_ref(), lore).await?;
        }
        if entry.kind == ChangeKind::Faction
            && let Some(faction) = &mut undone
        {
            picture::forget_removed_icon(database, member, current.as_ref(), faction).await?;
        }
        if entry.kind == ChangeKind::LoreEntry
            && changes_readers(member.user_id(), &current, &undone)
        {
            return Err(error::conflict(
                "Only its author can undo who can read this.",
            ));
        }
        steps.push(Step {
            undoes: Some(entry.id),
            ..Step::new(entry.kind, &entry.thing_id, current, undone)
        });
    }
    apply(database, member, steps).await
}

/// Whether someone other than the author of a lore entry would change who can read it.
fn changes_readers(user_id: &str, current: &Option<Row>, undone: &Option<Row>) -> bool {
    let (Some(current), Some(undone)) = (current, undone) else {
        return false;
    };
    let author = current.get("author_id").and_then(Value::as_str);
    let changes = |name| !same(current.get(name), undone.get(name));
    author != Some(user_id) && (changes("visibility") || changes("shared_with_id"))
}

/// What a row should become to undo the change from `old` to `new`, where no row means that it
/// should be gone. Gives nothing if the row was changed again in a way that stands against it.
fn undone(
    kind: ChangeKind,
    old: Option<Row>,
    new: Option<Row>,
    current: Option<Row>,
) -> Option<Option<Row>> {
    match (old, new, current) {
        // A player confirms a report as a whole. Otherwise an undo could change what it says while
        // it stays confirmed, or confirm what it says now.
        (_, Some(new), Some(current))
            if kind == ChangeKind::Battle && !differences(&new, &current).is_empty() =>
        {
            None
        }
        (Some(old), Some(new), Some(mut current)) => {
            for name in differences(&old, &new) {
                if !same(current.get(&name), new.get(&name)) {
                    return None;
                }
                let value = old.get(&name).cloned().unwrap_or_default();
                current.insert(name, value);
            }
            Some(Some(current))
        }
        (None, Some(new), Some(current)) => differences(&new, &current).is_empty().then_some(None),
        (Some(old), None, None) => Some(Some(old)),
        _ => None,
    }
}

/// The names of the fields that are not the same.
fn differences(one: &Row, other: &Row) -> Vec<String> {
    other
        .keys()
        .filter(|name| *name != UPDATED_AT && !same(one.get(*name), other.get(*name)))
        .cloned()
        .collect()
}

/// Whether two values are the same in the database, where 1 and 1.0 are. A missing value counts
/// as empty, because later versions can add columns.
fn same(one: Option<&Value>, other: Option<&Value>) -> bool {
    let one = one.unwrap_or(&Value::Null);
    let other = other.unwrap_or(&Value::Null);
    match (one.as_f64(), other.as_f64()) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

fn to_js(value: &Value) -> JsValue {
    match value {
        Value::Null => JsValue::NULL,
        Value::Bool(value) => (*value).into(),
        Value::Number(value) => value.as_f64().into(),
        Value::String(value) => value.into(),
        // The tables have no such columns.
        Value::Array(_) | Value::Object(_) => value.to_string().into(),
    }
}

fn kind_name(kind: ChangeKind) -> Result<String> {
    match serde_json::to_value(kind).map_err(worker::Error::from)? {
        Value::String(name) => Ok(name),
        other => Err(worker::Error::RustError(format!("unexpected kind {other}")).into()),
    }
}

/// A row of the log, without what only matters to the database.
#[derive(Deserialize)]
struct Entry {
    id: String,
    user_id: String,
    made_at: i64,
    kind: ChangeKind,
    thing_id: String,
    old: Option<String>,
    new: Option<String>,
    undoes_id: Option<String>,
}

impl Entry {
    fn rows(&self) -> Result<(Option<Row>, Option<Row>)> {
        let parse = |text: &Option<String>| {
            text.as_deref()
                .map(serde_json::from_str)
                .transpose()
                .map_err(worker::Error::from)
        };
        Ok((parse(&self.old)?, parse(&self.new)?))
    }

    fn summary(self) -> Result<ChangeSummary> {
        let (old, new) = self.rows()?;
        let name = new.as_ref().or(old.as_ref()).and_then(|row| {
            let name = row.get("name").or_else(|| row.get("title"))?;
            name.as_str().map(str::to_owned)
        });
        let (action, fields) = match (&old, &new) {
            (Some(old), Some(new)) => {
                let mut fields = differences(old, new);
                // Its links can lead to entries that the player may not know about.
                if self.kind == ChangeKind::LoreEntry {
                    fields.retain(|name| name != "links");
                }
                (ChangeAction::Edited, fields)
            }
            (None, _) => (ChangeAction::Added, Vec::new()),
            (_, None) => (ChangeAction::Removed, Vec::new()),
        };
        Ok(ChangeSummary {
            id: self.id,
            user_id: self.user_id,
            made_at: self.made_at,
            kind: self.kind,
            thing_id: self.thing_id,
            name,
            action,
            fields,
            is_undo: self.undoes_id.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(value: Value) -> Option<Row> {
        value.as_object().cloned()
    }

    #[test]
    fn an_edit_gives_back_only_what_it_changed() {
        let old = row(json!({ "name": "Gate", "x": 1, "updated_at": 1 }));
        let new = row(json!({ "name": "Reach", "x": 1.0, "updated_at": 2 }));
        let current = row(json!({ "name": "Reach", "x": 5, "updated_at": 3 }));
        let expected = row(json!({ "name": "Gate", "x": 5, "updated_at": 3 }));
        assert_eq!(
            undone(ChangeKind::Faction, old.clone(), new.clone(), current),
            Some(expected)
        );

        let again = row(json!({ "name": "Rim", "x": 1, "updated_at": 3 }));
        assert_eq!(
            undone(ChangeKind::Faction, old.clone(), new.clone(), again),
            None
        );
        assert_eq!(undone(ChangeKind::Faction, old, new, None), None);
    }

    #[test]
    fn adding_and_removing_are_undone_only_while_nothing_changed() {
        let thing = row(json!({ "name": "Gate" }));
        let other = row(json!({ "name": "Reach" }));
        assert_eq!(
            undone(ChangeKind::Faction, None, thing.clone(), thing.clone()),
            Some(None)
        );
        assert_eq!(
            undone(ChangeKind::Faction, None, thing.clone(), other.clone()),
            None
        );
        assert_eq!(undone(ChangeKind::Faction, None, thing.clone(), None), None);
        assert_eq!(
            undone(ChangeKind::Faction, thing.clone(), None, None),
            Some(thing.clone())
        );
        assert_eq!(undone(ChangeKind::Faction, thing, None, other), None);
    }

    #[test]
    fn a_report_that_was_changed_again_stays_as_it_is() {
        let one = row(json!({ "story": "One", "confirmed_by_id": null }));
        let other = row(json!({ "story": "Other", "confirmed_by_id": null }));
        let confirmed = row(json!({ "story": "Other", "confirmed_by_id": "bram" }));
        let undo = |old: &Option<Row>, new: &Option<Row>, current: &Option<Row>| {
            undone(
                ChangeKind::Battle,
                old.clone(),
                new.clone(),
                current.clone(),
            )
        };
        // Neither gets another player's word for something that this player did not confirm.
        assert_eq!(undo(&one, &other, &confirmed), None);
        assert_eq!(undo(&confirmed, &other, &one), None);
        assert_eq!(undo(&other, &confirmed, &confirmed), Some(other.clone()));
        assert_eq!(undo(&one, &other, &other), Some(one));
    }
}
