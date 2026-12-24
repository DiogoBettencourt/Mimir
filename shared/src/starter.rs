//! The ready-made map that a Conquest campaign starts from.
//!
//! Four factions each hold a system at the edge. From there, two routes lead to the systems next
//! to it, which nobody holds, and from those one leads to the middle. So all four have the same
//! distances.

use crate::{CampaignMap, Faction, Planet, PlanetKind, Route, System};
use PlanetKind::{Death, Desert, Forge, Hive, Ice};

/// Names and colours.
const FACTIONS: [(&str, &str); 4] = [
    ("Ashen Concord", "#ffb040"),
    ("Lantern Host", "#5ab4ff"),
    ("Rust Synod", "#ff5a4f"),
    ("Thornborn", "#7ed957"),
];

struct StarterSystem {
    name: &'static str,
    position: [f32; 3],
    /// The place in `FACTIONS` of who holds all its planets at the start.
    holder: Option<usize>,
    planets: &'static [StarterPlanet],
}

/// Name, kind, seed, distance from the star, angle around it in degrees, and radius.
type StarterPlanet = (&'static str, PlanetKind, u32, f32, f32, f32);

const SYSTEMS: [StarterSystem; 9] = [
    StarterSystem {
        name: "Embergate",
        position: [0.0, 0.5, -9.0],
        holder: Some(0),
        planets: &[
            ("Cindermaw", Forge, 11, 3.9, 58.0, 1.15),
            ("Tallow Reach", Desert, 102, 7.2, 205.0, 1.3),
        ],
    },
    StarterSystem {
        name: "Hollow Lantern",
        position: [9.0, -0.4, 0.0],
        holder: Some(1),
        planets: &[
            ("Vesper Hold", Hive, 27, 4.2, 130.0, 1.4),
            ("Palewick", Ice, 204, 7.6, 310.0, 1.1),
        ],
    },
    StarterSystem {
        name: "Slagmere",
        position: [0.0, 0.3, 9.0],
        holder: Some(2),
        planets: &[
            ("Grindhollow", Forge, 305, 4.0, 250.0, 1.35),
            ("Lowstack", Hive, 306, 7.4, 80.0, 1.2),
        ],
    },
    StarterSystem {
        name: "Briarveil",
        position: [-9.0, -0.6, 0.0],
        holder: Some(3),
        planets: &[
            ("Mirefast", Death, 407, 4.1, 340.0, 1.4),
            ("Dunwake", Desert, 408, 7.3, 165.0, 1.15),
        ],
    },
    StarterSystem {
        name: "Quiet Shoals",
        position: [6.0, 0.8, -6.0],
        holder: None,
        planets: &[
            ("Hoarfall", Ice, 5, 4.3, 101.0, 1.3),
            ("Glasswater", Death, 510, 7.5, 290.0, 1.2),
        ],
    },
    StarterSystem {
        name: "Widow's Arc",
        position: [6.0, -0.9, 6.0],
        holder: None,
        planets: &[
            ("Saltgrave", Desert, 611, 3.9, 20.0, 1.25),
            ("Old Bellows", Forge, 612, 7.1, 190.0, 1.3),
        ],
    },
    StarterSystem {
        name: "Kestrel Deep",
        position: [-6.0, 0.6, 6.0],
        holder: None,
        planets: &[
            ("Greenshroud", Death, 713, 4.2, 215.0, 1.35),
            ("Last Rime", Ice, 714, 7.6, 45.0, 1.15),
        ],
    },
    StarterSystem {
        name: "Sunder Gap",
        position: [-6.0, -0.7, -6.0],
        holder: None,
        planets: &[
            ("Emberless", Ice, 815, 4.0, 300.0, 1.2),
            ("Tithe's End", Hive, 816, 7.3, 120.0, 1.35),
        ],
    },
    StarterSystem {
        name: "The Crownless",
        position: [0.0, 0.0, 0.0],
        holder: None,
        planets: &[
            ("Nine Spires", Hive, 917, 3.9, 75.0, 1.45),
            ("Anvil Mourn", Forge, 918, 6.9, 200.0, 1.2),
            ("Kingswaste", Desert, 919, 9.9, 330.0, 1.35),
        ],
    },
];

/// Places in `SYSTEMS`.
const ROUTES: [(usize, usize); 12] = [
    (0, 4),
    (0, 7),
    (1, 4),
    (1, 5),
    (2, 5),
    (2, 6),
    (3, 6),
    (3, 7),
    (4, 8),
    (5, 8),
    (6, 8),
    (7, 8),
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
    for system in &SYSTEMS {
        let system_id = new_id()?;
        let [x, y, z] = system.position;
        for &(name, kind, seed, distance, angle, radius) in system.planets {
            let (sin, cos) = angle.to_radians().sin_cos();
            map.planets.push(Planet {
                id: new_id()?,
                campaign_id: campaign_id.to_owned(),
                system_id: system_id.clone(),
                controller_id: system
                    .holder
                    .map(|faction| map.factions[faction].id.clone()),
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
            name: system.name.to_owned(),
            x,
            y,
            z,
        });
    }
    let id = |system: usize| map.systems[system].id.clone();
    map.routes = ROUTES
        .iter()
        .filter_map(|&(one, other)| Route::new(campaign_id.to_owned(), id(one), id(other)))
        .collect();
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
        let middle = &map.systems.last().unwrap().id;
        for faction in &map.factions {
            let held: Vec<_> = map
                .planets
                .iter()
                .filter(|planet| planet.controller_id.as_ref() == Some(&faction.id))
                .collect();
            assert_eq!(held.len(), 2);
            assert_eq!(held[0].system_id, held[1].system_id);
            // The middle is two routes away, over either of two systems.
            let next = neighbours(&map, &held[0].system_id);
            assert_eq!(next.len(), 2);
            assert!(
                next.iter()
                    .all(|system| neighbours(&map, system).contains(middle))
            );
        }
    }

    fn neighbours<'a>(map: &'a CampaignMap, system: &str) -> HashSet<&'a String> {
        map.routes
            .iter()
            .filter_map(|route| match system {
                _ if route.system_a_id == system => Some(&route.system_b_id),
                _ if route.system_b_id == system => Some(&route.system_a_id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn planets_and_the_star_do_not_touch() {
        let map = map();
        for system in &map.systems {
            // The star has a radius of about 1.
            let mut edge = 1.5;
            for planet in map.planets.iter().filter(|one| one.system_id == system.id) {
                let distance = planet.x.hypot(planet.z);
                assert!(distance - planet.radius > edge, "{}", planet.name);
                edge = distance + planet.radius;
            }
        }
    }

    #[test]
    fn every_kind_of_planet_appears() {
        let kinds: HashSet<_> = map().planets.iter().map(|planet| planet.kind).collect();
        assert_eq!(kinds.len(), PlanetKind::ALL.len());
    }
}
