use serde::{Deserialize, Serialize};

/// What a lore entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoreKind {
    Planet,
    Faction,
    Character,
    Relic,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Every player in the campaign can see it.
    Public,
    /// Only the author can see it, and the player it is shared with, if any.
    Private,
}

/// A lore entry in a list, without its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreSummary {
    pub id: String,
    pub author_id: String,
    pub kind: LoreKind,
    pub title: String,
    pub visibility: Visibility,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreEntry {
    pub id: String,
    pub campaign_id: String,
    pub author_id: String,
    pub kind: LoreKind,
    pub title: String,
    pub body: String,
    pub visibility: Visibility,
    /// Only a private entry can have one.
    pub shared_with_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}
