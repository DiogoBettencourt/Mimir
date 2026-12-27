//! The ready-made map that a Conquest campaign starts from.
//!
//! One star system. Nobody holds the four planets closest to its star. Each of the four factions
//! holds two of those further out, and all four start equally far from the star.

use crate::{CampaignMap, Faction, Planet, PlanetKind, System};
use PlanetKind::{Death, Desert, Forge, Hive, Ice};

/// Names and colours.
const FACTIONS: [(&str, &str); 4] = [
    ("Ashen Concord", "#ffb040"),
    ("Lantern Host", "#5ab4ff"),
    ("Rust Synod", "#ff5a4f"),
    ("Thornborn", "#7ed957"),
];

const SYSTEM: &str = "The Crownless";

/// From the star outwards: name, kind, seed, radius, and the place in `FACTIONS` of the holder.
const PLANETS: [(&str, PlanetKind, u32, f32, Option<usize>); 12] = [
    ("Anvil Mourn", Forge, 918, 1.3, None),
    ("Nine Spires", Hive, 917, 1.45, None),
    ("Kingswaste", Desert, 919, 1.35, None),
    ("Glasswater", Death, 510, 1.5, None),
    ("Cindermaw", Forge, 11, 1.4, Some(0)),
    ("Vesper Hold", Hive, 27, 1.6, Some(1)),
    ("Saltgrave", Desert, 611, 1.4, Some(2)),
    ("Mirefast", Death, 407, 1.6, Some(3)),
    ("Hoarfall", Ice, 5, 1.7, Some(3)),
    ("Lowstack", Hive, 306, 1.5, Some(2)),
    ("Greenshroud", Death, 713, 1.7, Some(1)),
    ("Last Rime", Ice, 714, 1.55, Some(0)),
];

/// Distance of the first planet from the star, and from each orbit to the next.
const FIRST_ORBIT: f32 = 4.8;
const NEXT_ORBIT: f32 = 1.3;
/// Degrees from each planet to the next. This angle spreads any number of them evenly.
const TURN: f32 = 137.5;

/// The map for a new campaign. Everything gets an ID from `new_id`.
pub fn starter_map<E>(
    campaign_id: &str,
    mut new_id: impl FnMut() -> Result<String, E>,
) -> Result<CampaignMap, E> {
    let mut map = CampaignMap {
        factions: Vec::new(),
        systems: Vec::new(),
        planets: Vec::new(),
        routes: Vec::new(),
    };
    for (name, colour) in FACTIONS {
        map.factions.push(Faction {
            id: new_id()?,
            campaign_id: campaign_id.to_owned(),
            name: name.to_owned(),
            colour: colour.to_owned(),
        });
    }
    let system_id = new_id()?;
    let places = PLANETS.iter().zip(0_u8..);
    for (&(name, kind, seed, radius, holder), place) in places {
        let place = f32::from(place);
        let distance = FIRST_ORBIT + place * NEXT_ORBIT;
        let (sin, cos) = (place * TURN).to_radians().sin_cos();
        map.planets.push(Planet {
            id: new_id()?,
            campaign_id: campaign_id.to_owned(),
            system_id: system_id.clone(),
            controller_id: holder.map(|faction| map.factions[faction].id.clone()),
            name: name.to_owned(),
            kind,
            seed,
            x: distance * cos,
            y: 0.0,
            z: distance * sin,
            radius,
        });
    }
    map.systems.push(System {
        id: system_id,
        campaign_id: campaign_id.to_owned(),
        name: SYSTEM.to_owned(),
        x: 0.0,
        y: 0.0,
        z: 0.0,
    });
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::convert::Infallible;

    fn map() -> CampaignMap {
        let mut count = 0;
        let Ok(map) = starter_map("campaign", || {
            count += 1;
            Ok::<_, Infallible>(format!("id-{count}"))
        });
        map
    }

    #[test]
    fn everything_has_its_own_id_and_name() {
        let map = map();
        let factions = map.factions.iter().map(|one| (&one.id, &one.name));
        let systems = map.systems.iter().map(|one| (&one.id, &one.name));
        let planets = map.planets.iter().map(|one| (&one.id, &one.name));
        let all: Vec<_> = factions.chain(systems).chain(planets).collect();
        let ids: HashSet<_> = all.iter().map(|(id, _)| id).collect();
        let names: HashSet<_> = all.iter().map(|(_, name)| name).collect();
        assert_eq!((ids.len(), names.len()), (all.len(), all.len()));
        let seeds: HashSet<_> = map.planets.iter().map(|planet| planet.seed).collect();
        assert_eq!(seeds.len(), map.planets.len());
    }

    #[test]
    fn the_factions_start_equal() {
        let map = map();
        for faction in &map.factions {
            let held = map
                .planets
                .iter()
                .filter(|planet| planet.controller_id.as_ref() == Some(&faction.id));
            let distances: Vec<_> = held.map(|planet| planet.x.hypot(planet.z)).collect();
            assert_eq!(distances.len(), 2);
            let all = 2.0 * FIRST_ORBIT + 15.0 * NEXT_ORBIT;
            assert!((distances.iter().sum::<f32>() - all).abs() < 0.01);
        }
    }

    #[test]
    fn planets_and_the_star_do_not_touch() {
        let map = map();
        assert_eq!((map.systems.len(), map.routes.len()), (1, 0));
        for (index, planet) in map.planets.iter().enumerate() {
            // The star has a radius of about 1.
            assert!(planet.x.hypot(planet.z) - planet.radius > 1.5);
            for other in &map.planets[..index] {
                let distance = (planet.x - other.x).hypot(planet.z - other.z);
                let space = distance - planet.radius - other.radius;
                assert!(space > 1.0, "{} and {}", planet.name, other.name);
            }
        }
    }

    #[test]
    fn every_kind_of_planet_appears() {
        let kinds: HashSet<_> = map().planets.iter().map(|planet| planet.kind).collect();
        assert_eq!(kinds.len(), PlanetKind::ALL.len());
    }
}
