//! The planets of a star system: made from its address, or designed by a player.

use serde::{Deserialize, Serialize};
use shared::{CampaignMap, Planet, PlanetKind, System};

use crate::{address::Address, exact::mix, names, sounds::Sound};

/// How many planets a system can have. The seed makes an odd number, so that two players cannot share
/// one evenly. Only famous systems can have an even number. With fewer than three, one game would
/// decide who holds it.
pub const FEWEST: usize = 3;
pub const MOST: usize = 11;
/// How far a planet can be from its star, and how large it can be, in the units of the 3D map.
pub const DISTANCE: (f32, f32) = (3.3, 32.0);
pub const RADIUS: (f32, f32) = (0.6, 1.4);
/// Room between two planets that pass each other.
const GAP: f32 = 0.2;
pub const LONGEST_NAME: usize = 40;

/// What a planet looks like and where it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub name: String,
    pub kind: PlanetKind,
    /// Decides the look and the ground, as for every planet on the 3D map.
    pub seed: u32,
    pub radius: f32,
    /// From the star.
    pub distance: f32,
    /// Around the star, in degrees, where it starts.
    pub angle: f32,
}

/// Where a planet goes around its star.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Orbit {
    pub distance: f32,
    pub angle: f32,
}

/// A star system with its planets, from the star outwards unless a player moved them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StarSystem {
    pub name: String,
    pub planets: Vec<Design>,
}

pub const NUMERALS: [&str; MOST] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI",
];

/// The random numbers of one planet, or of the whole system for number 0.
struct Dice(u64);

impl Dice {
    fn of(address: Address, number: usize) -> Self {
        let system = mix(address.cell.seed() ^ mix(u64::from(address.index) + 11));
        Self(mix(system ^ number as u64))
    }

    /// From 0 to below 1.
    fn roll(&mut self) -> f32 {
        self.0 = mix(self.0);
        (self.0 >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// How many planets there are: 3, 5 or 7, mostly 5. The first thing that is rolled.
    fn count(&mut self) -> usize {
        3 + 2 * ((self.roll() + self.roll()) * 1.5) as usize
    }

    fn between(&mut self, (low, high): (f32, f32)) -> f32 {
        low + (high - low) * self.roll()
    }
}

impl StarSystem {
    /// The system as it is until a player changes it.
    pub fn at(address: Address) -> Self {
        Self::in_zone(address, &names::system(address, Sound::default()), &[])
    }

    /// The same system with another name, and with planets of some kinds, unless there are none.
    pub fn in_zone(address: Address, name: &str, kinds: &[PlanetKind]) -> Self {
        let mut dice = Dice::of(address, 0);
        let count = dice.count();
        let mut distance = dice.between((3.3, 4.6));
        let planets = (0..count).map(|index| {
            let share = index as f32 / count as f32;
            let mut planet = planet(address, name, index, share);
            planet.kind = kind_in(address, index, share, kinds);
            planet.distance = hundredths(distance);
            distance += Dice::of(address, index + 101).between((2.85, 4.2));
            planet
        });
        Self {
            name: name.to_owned(),
            planets: planets.collect(),
        }
    }

    /// Adds planets until there are enough.
    pub fn ensure(&mut self, address: Address, count: usize) {
        while self.planets.len() < count {
            let Some(orbit) = self.free_orbit(address) else {
                return;
            };
            let mut orbits = self.orbits();
            orbits.push(orbit);
            *self = self.reshaped(address, self.name.clone(), &orbits);
        }
        // New planets take the free orbits, which can be further in. The names still count outwards.
        let names: Vec<_> = self.planets.iter().map(|one| one.name.clone()).collect();
        self.planets
            .sort_by(|one, other| one.distance.total_cmp(&other.distance));
        for (planet, name) in self.planets.iter_mut().zip(names) {
            planet.name = name;
        }
    }

    /// The system with another name and other orbits. With more orbits than planets, the rest gets
    /// planets from the seed, and with fewer, the last planets go.
    pub fn reshaped(&self, address: Address, name: String, orbits: &[Orbit]) -> Self {
        let planets = orbits.iter().enumerate().map(|(index, orbit)| {
            let known = self.planets.get(index).cloned();
            let planet = known.unwrap_or_else(|| planet(address, &name, index, 0.5));
            Design {
                distance: orbit.distance,
                angle: orbit.angle,
                ..planet
            }
        });
        let planets = planets.collect();
        Self { name, planets }
    }

    /// The design with tidy names, or what is wrong with it.
    pub fn checked(mut self) -> Result<Self, &'static str> {
        let tidy = |name: &mut String| {
            *name = name.trim().to_owned();
            (1..=LONGEST_NAME).contains(&name.chars().count())
        };
        if !tidy(&mut self.name) {
            return Err("The system needs a name of 1 to 40 letters.");
        }
        if !self.planets.iter_mut().all(|one| tidy(&mut one.name)) {
            return Err("Every planet needs a name of 1 to 40 letters.");
        }
        let count = self.planets.len();
        if !(FEWEST..=MOST).contains(&count) {
            return Err("A system has 3 to 11 planets.");
        }
        let within = |value: f32, (low, high): (f32, f32)| (low..=high).contains(&value);
        let fits = |one: &Design| {
            within(one.distance, DISTANCE)
                && within(one.radius, RADIUS)
                && within(one.angle, (0.0, 360.0))
        };
        if !self.planets.iter().all(fits) {
            return Err("A planet is too large, too small, or too far from its star.");
        }
        if self.touching().is_some() {
            return Err("Two planets are so close that they would touch. Move one of them.");
        }
        Ok(self)
    }

    pub fn orbits(&self) -> Vec<Orbit> {
        let orbit = |one: &Design| Orbit {
            distance: one.distance,
            angle: one.angle,
        };
        self.planets.iter().map(orbit).collect()
    }

    /// Two planets that would touch as they pass each other, by their place in the list.
    pub fn touching(&self) -> Option<(usize, usize)> {
        let planets = || self.planets.iter().enumerate();
        planets().find_map(|(index, one)| {
            let other = planets().skip(index + 1).find(|(_, other)| {
                (one.distance - other.distance).abs() < one.radius + other.radius + GAP
            });
            other.map(|(other, _)| (index, other))
        })
    }

    /// The orbit closest to the star that has room for one more planet, if there is any.
    pub fn free_orbit(&self, address: Address) -> Option<Orbit> {
        let radius = planet(address, "", self.planets.len(), 0.5).radius;
        let fits = |distance: &f32| {
            self.planets
                .iter()
                .all(|one| (one.distance - distance).abs() >= one.radius + radius + GAP)
        };
        let steps = ((DISTANCE.1 - DISTANCE.0) * 10.0) as u32;
        let distance = (0..=steps)
            .map(|step| DISTANCE.0 + step as f32 / 10.0)
            .find(fits)?;
        // The golden angle keeps planets apart.
        let angle = (self.planets.len() as f32 * 137.5 % 360.0).floor();
        Some(Orbit { distance, angle })
    }

    /// As the 3D map takes it. Planets have the places in the list as their IDs.
    pub fn map(&self, address: Address) -> CampaignMap {
        let id = address.to_string();
        let planets = self.planets.iter().enumerate().map(|(index, one)| {
            let (sin, cos) = one.angle.to_radians().sin_cos();
            // Paths that lie a little askew look better, and the lean belongs to the place.
            let lean = (index as f32 * 2.4).sin() * 3.0_f32.to_radians();
            let flat = one.distance * lean.cos();
            Planet {
                id: index.to_string(),
                campaign_id: String::new(),
                system_id: id.clone(),
                controller_id: None,
                holding_team_id: None,
                name: one.name.clone(),
                kind: one.kind,
                seed: one.seed,
                x: flat * cos,
                y: one.distance * lean.sin(),
                z: flat * sin,
                radius: one.radius,
            }
        });
        CampaignMap {
            factions: Vec::new(),
            planets: planets.collect(),
            routes: Vec::new(),
            systems: vec![System {
                id,
                campaign_id: String::new(),
                name: self.name.clone(),
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }],
        }
    }
}

/// Everything about a planet except how far from its star it is. `share` is how far out it is, from
/// 0 to 1.
fn planet(address: Address, system: &str, index: usize, share: f32) -> Design {
    let mut dice = Dice::of(address, index + 1);
    Design {
        name: format!("{system} {}", NUMERALS[index % MOST]),
        kind: kind(share, dice.roll()),
        seed: (dice.roll() * 60_000.0) as u32,
        radius: hundredths(dice.between((0.68, 0.95)) + 0.35 * share * dice.roll()),
        distance: DISTANCE.0,
        angle: (dice.roll() * 360.0).floor(),
    }
}

/// The kind of a planet in a zone with some kinds, or in one without.
fn kind_in(address: Address, index: usize, share: f32, kinds: &[PlanetKind]) -> PlanetKind {
    if kinds.is_empty() {
        return kind(share, Dice::of(address, index + 1).roll());
    }
    let roll = Dice::of(address, index + 201).roll();
    kinds[(roll * kinds.len() as f32) as usize]
}

/// Whether a system that nobody has changed has as many planets, if that matters, and one of a
/// kind. This makes only as much of the system as it takes to know.
pub fn has(
    address: Address,
    kinds: &[PlanetKind],
    count: Option<usize>,
    wanted: Option<PlanetKind>,
) -> bool {
    let planets = Dice::of(address, 0).count();
    let fits = |index: usize, wanted| {
        kind_in(address, index, index as f32 / planets as f32, kinds) == wanted
    };
    count.is_none_or(|count| count == planets)
        && wanted.is_none_or(|wanted| (0..planets).any(|index| fits(index, wanted)))
}

/// Hot and dry near the star, alive in the middle, and frozen outside.
fn kind(share: f32, roll: f32) -> PlanetKind {
    use PlanetKind::{Death, Desert, Forge, Hive, Ice};
    let list = match share {
        ..0.3 => [Desert, Forge, Desert, Forge, Hive],
        ..0.7 => [Hive, Death, Desert, Death, Forge],
        _ => [Ice, Ice, Death, Hive, Ice],
    };
    list[(roll * 5.0) as usize]
}

fn hundredths(number: f32) -> f32 {
    (number * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Cell;

    fn many() -> impl Iterator<Item = StarSystem> {
        (0..3000).map(|index| {
            StarSystem::at(Address {
                cell: Cell::ALL,
                index,
            })
        })
    }

    #[test]
    fn every_system_has_planets_that_a_player_could_have_built() {
        let mut counts = [0; MOST + 1];
        for system in many() {
            counts[system.planets.len()] += 1;
            assert_eq!(system.clone().checked().as_ref(), Ok(&system));
        }
        assert!(
            [3, 5, 7].iter().all(|count| counts[*count] > 300),
            "{counts:?}"
        );
        assert_eq!(counts[3] + counts[5] + counts[7], 3000);
    }

    #[test]
    fn every_kind_of_planet_is_somewhere() {
        for kind in PlanetKind::ALL {
            assert!(many().any(|one| one.planets.iter().any(|one| one.kind == kind)));
        }
    }

    #[test]
    fn a_design_is_checked() {
        let good = many().next().unwrap();
        let wrong = |change: fn(&mut StarSystem)| {
            let mut design = good.clone();
            change(&mut design);
            design.checked().is_err()
        };
        assert!(wrong(|one| one.name = "  ".into()));
        assert!(wrong(|one| one.planets[1].name = "a".repeat(41)));
        assert!(wrong(|one| one.planets.truncate(2)));
        assert!(wrong(|one| one.planets[0].distance = 1.0));
        assert!(wrong(|one| one.planets[0].radius = f32::NAN));
        assert!(wrong(
            |one| one.planets[1].distance = one.planets[0].distance + 1.0
        ));
    }

    #[test]
    fn a_system_can_grow_and_shrink() {
        let address = Address {
            cell: Cell::ALL,
            index: 4,
        };
        let before = StarSystem::at(address);
        let mut orbits = before.orbits();
        let mut system = before.clone();
        while let Some(orbit) = system
            .free_orbit(address)
            .filter(|_| system.planets.len() < MOST)
        {
            orbits.push(orbit);
            system = before.reshaped(address, "Reach".into(), &orbits);
            assert_eq!(system.touching(), None);
        }
        assert!(system.planets.len() >= 9);
        assert_eq!(system.planets[..3], before.planets[..3]);
        orbits.truncate(3);
        let small = system.reshaped(address, "Reach".into(), &orbits);
        assert_eq!(small.checked().unwrap().planets, before.planets[..3]);
    }
}
