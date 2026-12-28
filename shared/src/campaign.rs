use crate::{Battle, NextGame, Operative, Team};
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
    pub description: String,
    pub created_at: i64,
}

/// What a player decides when starting a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewCampaign {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

impl NewCampaign {
    /// How many letters they can have.
    pub const LONGEST_NAME: usize = 100;
    pub const LONGEST_DESCRIPTION: usize = 1000;
}

/// What `PATCH /api/campaigns/<id>` changes about a campaign. What is missing stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignEdit {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// A player as the others in the campaign see them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub name: String,
}

/// A campaign with everyone who plays in it, their kill teams, what they play next, and what they
/// played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignDetails {
    pub campaign: Campaign,
    pub players: Vec<Player>,
    /// The oldest first, and so are their operatives.
    pub teams: Vec<Team>,
    pub operatives: Vec<Operative>,
    pub next_game: Option<NextGame>,
    /// Every reported game, the latest first. Those that nobody confirmed do not count yet.
    pub battles: Vec<Battle>,
}

/// Makes a user a player in a campaign. There are no roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Membership {
    pub campaign_id: String,
    pub user_id: String,
    pub joined_at: i64,
}
