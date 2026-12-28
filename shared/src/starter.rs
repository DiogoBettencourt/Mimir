//! The ready-made map that a Conquest campaign starts from.
//!
//! One star system. Nobody holds the four planets closest to its star. Each of the four factions
//! holds two of those further out, and all four start about equally far from the star.

use crate::{CampaignMap, Faction, Planet, PlanetKind, System};
use PlanetKind::{Death, Desert, Forge, Hive, Ice};

/// Names and colours.
const FACTIONS: [(&str, &str); 4] = [
    ("Ashen Concord", "#ffa42e"),
    ("Lantern Host", "#58b2ff"),
    ("Rust Synod", "#ff5f50"),
    ("Thornborn", "#83da5c"),
];

const SYSTEM: &str = "The Crownless";

/// Name, kind, seed, place, radius, and the number in `FACTIONS` of the holder.
type StarterPlanet = (&'static str, PlanetKind, u32, [f32; 3], f32, Option<usize>);

/// From the star outwards. A place is the distance from the star, and in degrees, the angle around
/// it and how far the planet lies above or below the others. On the 3D map, planets start there and
/// follow their orbits, which are far enough apart that no planet touches another. The seed also decides which of
/// the looks of its kind a planet has on the 3D map.
#[rustfmt::skip]
const PLANETS: [StarterPlanet; 12] = [
    ("Anvil Mourn", Forge, 2031, [3.3, 52.0, 2.0], 0.73, None),
    ("Nine Spires", Hive, 117, [5.3, 196.0, -3.0], 0.86, None),
    ("Kingswaste", Desert, 234, [7.9, 322.0, 3.0], 0.83, None),
    ("Glasswater", Death, 319, [9.0, 128.0, -2.0], 1.00, None),
    ("Cindermaw", Forge, 472, [12.1, 256.0, 3.0], 0.92, Some(0)),
    ("Vesper Hold", Hive, 2586, [13.8, 50.0, -2.0], 1.19, Some(1)),
    ("Saltgrave", Desert, 2638, [15.9, 168.0, 2.0], 0.96, Some(2)),
    ("Mirefast", Death, 2775, [20.0, 288.0, -3.0], 1.12, Some(3)),
    ("Hoarfall", Ice, 841, [20.4, 98.0, 2.0], 1.35, Some(3)),
    ("Lowstack", Hive, 4913, [25.0, 222.0, -2.0], 1.08, Some(2)),
    ("Greenshroud", Death, 5027, [27.0, 12.0, 2.0], 1.23, Some(1)),
    ("Last Rime", Ice, 3136, [29.5, 142.0, -2.0], 1.12, Some(0)),
];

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
    for (name, kind, seed, [distance, angle, tilt], radius, holder) in PLANETS {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (rise, flat) = tilt.to_radians().sin_cos();
        map.planets.push(Planet {
            id: new_id()?,
            campaign_id: campaign_id.to_owned(),
            system_id: system_id.clone(),
            controller_id: holder.map(|faction| map.factions[faction].id.clone()),
            holding_team_id: None,
            name: name.to_owned(),
            kind,
            seed,
            x: distance * cos,
            y: distance * rise,
            z: distance * sin * flat,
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
            let distances: Vec<_> = held.map(from_the_star).collect();
            assert_eq!(distances.len(), 2);
            let average = distances.iter().sum::<f32>() / 2.0;
            assert!((average - 20.5).abs() < 0.5, "{}: {average}", faction.name);
        }
    }

    fn from_the_star(planet: &Planet) -> f32 {
        planet.x.hypot(planet.y).hypot(planet.z)
    }

    #[test]
    fn planets_and_the_star_do_not_touch() {
        let map = map();
        assert_eq!((map.systems.len(), map.routes.len()), (1, 0));
        for (index, planet) in map.planets.iter().enumerate() {
            // The star has a radius of 1.5.
            assert!(from_the_star(planet) - planet.radius > 2.0);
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
