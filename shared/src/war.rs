use crate::{Campaign, NewCampaign, Player};
use serde::{Deserialize, Serialize};

/// The level above campaigns. Each campaign belongs to exactly one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

/// Makes a user a player in a War. Only they can join its campaigns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarPlayer {
    pub war_id: String,
    pub user_id: String,
    pub joined_at: i64,
}

/// What a player decides when starting a War. It never is without a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWar {
    /// As long as that of a campaign at most.
    pub name: String,
    pub campaign: NewCampaign,
}

/// What `PATCH /api/wars/<id>` changes about a War.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarEdit {
    pub name: String,
}

/// A War with its players and its campaigns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarDetails {
    pub war: War,
    pub players: Vec<Player>,
    /// The latest first.
    pub campaigns: Vec<WarCampaign>,
}

/// A campaign as the page of its War shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarCampaign {
    pub campaign: Campaign,
    /// The IDs of those players of the War who joined it.
    pub joined: Vec<String>,
}
