use serde::{Deserialize, Serialize};

/// The type of a planet, which decides how its surface is generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanetKind {
    Hive,
    Death,
    Ice,
    Desert,
    Forge,
}

impl PlanetKind {
    pub const ALL: [Self; 5] = [
        Self::Hive,
        Self::Death,
        Self::Ice,
        Self::Desert,
        Self::Forge,
    ];

    /// The name shown to players.
    pub fn label(self) -> &'static str {
        match self {
            Self::Hive => "Hive world",
            Self::Death => "Death world",
            Self::Ice => "Ice world",
            Self::Desert => "Desert world",
            Self::Forge => "Forge world",
        }
    }
}

/// A planet on the map. The same seed and kind always produce the same surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Planet {
    pub id: String,
    pub campaign_id: String,
    pub system_id: String,
    /// The faction that controls it, if any.
    pub controller_id: Option<String>,
    /// The kill team that took it for that faction, if one did.
    pub holding_team_id: Option<String>,
    pub name: String,
    pub kind: PlanetKind,
    pub seed: u32,
    /// Position relative to the star of its system.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_kind_has_its_own_label() {
        let labels: HashSet<_> = PlanetKind::ALL.iter().map(|kind| kind.label()).collect();
        assert_eq!(labels.len(), PlanetKind::ALL.len());
    }
}
