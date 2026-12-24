use serde::{Deserialize, Serialize};

/// Someone with an account. Times are whole seconds since 1970, here and in the other records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub discord_id: String,
    pub name: String,
    pub created_at: i64,
}

/// The set of rules a campaign starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    Conquest,
    Narrative,
    Nemesis,
    Invasion,
    RelicCrusade,
    Escalation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    pub template: Template,
    pub created_at: i64,
}

/// What `PATCH /api/campaigns/<id>` changes about a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignEdit {
    pub name: String,
}

/// A player as the others in the campaign see them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub name: String,
}

/// A campaign with everyone who plays in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignDetails {
    pub campaign: Campaign,
    pub players: Vec<Player>,
}

/// Makes a user a player in a campaign. There are no roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Membership {
    pub campaign_id: String,
    pub user_id: String,
    pub joined_at: i64,
}
