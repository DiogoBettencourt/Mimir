use crate::Planet;
use serde::{Deserialize, Serialize};

/// The star map of a campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignMap {
    pub factions: Vec<Faction>,
    pub systems: Vec<System>,
    pub planets: Vec<Planet>,
    pub routes: Vec<Route>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    /// As in CSS: `#rrggbb`.
    pub colour: String,
}

/// A star with its planets, placed on the galaxy map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct System {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// A warp route between two systems. It has no direction, so the smaller ID always comes first.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Route {
    pub campaign_id: String,
    pub system_a_id: String,
    pub system_b_id: String,
}

impl Route {
    /// Takes the systems in any order. A system has no route to itself.
    pub fn new(campaign_id: String, one: String, other: String) -> Option<Self> {
        if one == other {
            return None;
        }
        Some(Self {
            campaign_id,
            system_a_id: one.clone().min(other.clone()),
            system_b_id: one.max(other),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_the_same_in_both_directions() {
        let route = |one: &str, other: &str| Route::new("c".into(), one.into(), other.into());
        assert_eq!(route("a", "b"), route("b", "a"));
        assert_eq!(route("b", "a").unwrap().system_a_id, "a");
        assert_eq!(route("a", "a"), None);
    }
}
