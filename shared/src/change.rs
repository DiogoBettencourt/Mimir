use serde::{Deserialize, Serialize};

/// What a change was made to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Campaign,
    Faction,
    LoreEntry,
    NextGame,
    Battle,
    /// Something in the galaxy, such as a game that counts, a journey or a change to a planet.
    Deed,
    Team,
    Operative,
}

/// An entry of the change log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// The order of the changes, only for the server.
    pub number: i64,
    pub id: String,
    pub campaign_id: String,
    pub user_id: String,
    pub made_at: i64,
    pub kind: ChangeKind,
    /// The ID of what was changed.
    pub thing_id: String,
    /// The whole record before and after, as JSON.
    pub old: Option<String>,
    pub new: Option<String>,
    pub undoes_id: Option<String>,
    /// The same for all changes that were made as one, and are undone as one.
    pub together_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeAction {
    Added,
    Edited,
    Removed,
}

/// A change as players see it in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSummary {
    pub id: String,
    /// The player who made it.
    pub user_id: String,
    pub made_at: i64,
    pub kind: ChangeKind,
    pub thing_id: String,
    /// The name of what was changed. Games and what players do in the galaxy have
    /// none.
    pub name: Option<String>,
    pub action: ChangeAction,
    /// The names of the fields that an edit changed.
    pub fields: Vec<String>,
    pub is_undo: bool,
}
