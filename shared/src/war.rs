use serde::{Deserialize, Serialize};

/// The level above campaigns. Each campaign belongs to exactly one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

/// Makes a user a player in a War. Everyone in one of its campaigns is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarPlayer {
    pub war_id: String,
    pub user_id: String,
    pub joined_at: i64,
}
