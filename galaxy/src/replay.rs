//! The war as it was, to play it back game by game.
//!
//! Nothing is kept for this. [`War`](crate::war::War) goes through everything that happened anyway,
//! and notes what each game changed. Adding those changes up to a game gives who held what after
//! it, without counting the campaign again. A result that is corrected or removed is not among the
//! games any more, so the replay cannot disagree with the campaign.

use std::collections::BTreeMap;

use crate::{
    address::Address,
    place::Place,
    war::{Fought, Side},
};

/// Who held what at some point of a campaign.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moment<'a> {
    planets: BTreeMap<Place, &'a Side>,
    systems: BTreeMap<Address, &'a str>,
}

impl<'a> Moment<'a> {
    /// After these games, which are the first ones of a campaign.
    pub fn after(games: &'a [Fought]) -> Self {
        let mut moment = Self::default();
        for game in games {
            if let Some(winner) = game.winner().filter(|_| game.taken) {
                moment.planets.insert(game.place, winner);
            }
            match &game.system {
                Some([_, Some(holder)]) => {
                    moment.systems.insert(game.place.system, holder);
                }
                Some([_, None]) => {
                    moment.systems.remove(&game.place.system);
                }
                None => {}
            }
        }
        moment
    }

    /// The player who held a planet, with the kill team that took it.
    pub fn planet(&self, place: Place) -> Option<&'a Side> {
        self.planets.get(&place).copied()
    }

    /// The player who held a whole system.
    pub fn system(&self, system: Address) -> Option<&'a str> {
        self.systems.get(&system).copied()
    }

    /// How many planets and systems a player held.
    pub fn held(&self, player: &str) -> (usize, usize) {
        let planets = self.planets.values().filter(|side| side.player == player);
        let systems = self.systems.values().filter(|holder| **holder == player);
        (planets.count(), systems.count())
    }
}

/// Every system where one of these games was, in the order of their first games.
pub fn battlefields(games: &[Fought]) -> Vec<Address> {
    let mut systems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for game in games {
        if seen.insert(game.place.system) {
            systems.push(game.place.system);
        }
    }
    systems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exact::mix;
    use crate::war::{Deed, Entry, War};

    const PLAYERS: [&str; 3] = ["ada", "bram", "cleo"];

    /// A campaign that jumps between three systems, with everything that the rules allow.
    fn campaign(seed: u64, games: u32) -> Vec<Entry> {
        let mut dice = seed + 1;
        let mut below = |number: usize| {
            dice = mix(dice);
            (dice >> 33) as usize % number
        };
        let mut war = War::default();
        let systems = [0, 1, 2].map(|index| Address {
            index,
            ..war.home()
        });
        let mut entries: Vec<Entry> = Vec::new();
        while war.games.len() < games as usize {
            let one = below(3);
            let player = PLAYERS[one];
            let system = systems[below(3)];
            let place = Place {
                system,
                planet: Some(below(3) as u8 + 1),
            };
            let deed = match below(8) {
                0 => {
                    let design = war.system(system);
                    let mut orbits = design.orbits();
                    if let Some(orbit) = design.free_orbit(system) {
                        orbits.push(orbit);
                        orbits.push(orbit);
                    }
                    Deed::Build {
                        system,
                        name: design.name,
                        orbits,
                    }
                }
                1 => Deed::Warp { on: below(2) == 0 },
                _ => Deed::Fight {
                    battle: war.entries.to_string(),
                    place,
                    sides: [player, PLAYERS[(one + 1 + below(2)) % 3]].map(|player| Side {
                        player: player.into(),
                        team: format!("team of {player}"),
                    }),
                    winner: [None, Some(0), Some(1), Some(0)][below(4)],
                },
            };
            if let Ok(deed) = war.checked(player, deed) {
                let entry = Entry {
                    number: war.entries + 1,
                    player: player.into(),
                    at: i64::from(war.entries) * 1000,
                    deed,
                };
                war.add(&entry);
                entries.push(entry);
            }
        }
        entries
    }

    /// Compares every moment with a campaign that ended there.
    fn check(entries: &[Entry]) {
        let whole = War::of(entries);
        let mut then = War::default();
        assert_eq!(Moment::after(&[]), Moment::default());
        for entry in entries {
            then.add(entry);
            let moment = Moment::after(&whole.games[..then.games.len()]);
            let claims = then.systems.iter().flat_map(|(system, touched)| {
                touched.claims.iter().map(|(planet, claim)| {
                    let planet = Some(*planet);
                    let system = *system;
                    (Place { system, planet }, &claim.holder)
                })
            });
            assert_eq!(moment.planets, claims.collect());
            for system in then.systems.keys() {
                assert_eq!(moment.system(*system), then.holder(*system));
            }
            for player in PLAYERS {
                let held = (then.planets(player), then.systems(player));
                assert_eq!(moment.held(player), held);
            }
        }
    }

    #[test]
    fn every_moment_is_the_campaign_as_it_was() {
        for seed in 0..12 {
            let entries = campaign(seed, 40);
            check(&entries);
            let war = War::of(&entries);
            assert_eq!(battlefields(&war.games).len(), 3);
            let last = entries
                .iter()
                .rfind(|one| matches!(one.deed, Deed::Fight { .. }));
            assert_eq!(war.games.last().unwrap().at, last.unwrap().at);
        }
    }

    #[test]
    fn a_result_that_is_taken_back_leaves_no_trace() {
        let mut entries = campaign(3, 40);
        // Without what else happened, any game can be taken back.
        entries.retain(|entry| matches!(entry.deed, Deed::Fight { .. }));
        while entries.len() > 1 {
            entries.remove(entries.len() / 3);
            check(&entries);
        }
    }
}
