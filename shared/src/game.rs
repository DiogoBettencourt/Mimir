use serde::{Deserialize, Serialize};

/// The Kill Team game that a campaign plays next on the tabletop. A campaign has at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextGame {
    pub id: String,
    pub campaign_id: String,
    pub planet_id: String,
    /// The two factions that fight. They are never the same, and their order means nothing.
    pub side_a_id: String,
    pub side_b_id: String,
}

/// What players decide about the next game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePlan {
    pub planet_id: String,
    pub side_a_id: String,
    pub side_b_id: String,
}
// Test.
