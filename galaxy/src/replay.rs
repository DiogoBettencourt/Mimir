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
    war::{Fought, Side, War},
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

    /// Every planet that someone held, and who.
    pub fn planets(&self) -> impl Iterator<Item = (Place, &'a Side)> {
        self.planets.iter().map(|(place, side)| (*place, *side))
    }

    /// The player who held every one of the planets of a system.
    pub fn whole(&self, system: Address, planets: usize) -> Option<&'a str> {
        let mut holders = (1..=planets as u8).map(|number| {
            let planet = Some(number);
            self.planet(Place { system, planet })
        });
        let first = &holders.next()??.player;
        let one = holders.all(|side| side.is_some_and(|side| side.player == *first));
        one.then_some(first)
    }

    /// How many planets and systems a player held.
    pub fn held(&self, player: &str) -> (usize, usize) {
        let planets = self.planets.values().filter(|side| side.player == player);
        let systems = self.systems.values().filter(|holder| **holder == player);
        (planets.count(), systems.count())
    }
}

/// Why a game was a turning point of the war.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// The first planet that anyone took.
    First,
    /// The winner holds every planet of the system now, not only most of them.
    Falls,
    /// This player held every planet of the system until now.
    Breaks(String),
    /// The winner has more planets than anyone else now, and somebody else had before.
    Lead,
    /// The winner has as many planets as the player who has led until now.
    Level,
    /// This player lost their last planet.
    Out(String),
    /// The winner took a planet back that they had lost.
    Back,
    /// Nothing of this, but it was the last game so far.
    Latest,
}

/// With fewer planets than this, it means little to have as many as someone else.
const LEVEL: usize = 3;

/// For each game, whether it was a turning point.
fn turns(war: &War) -> Vec<Option<Turn>> {
    let mut past = Past::default();
    for system in battlefields(&war.games) {
        let planets = war.system(system).planets.len();
        past.sizes.insert(system, planets);
    }
    let mut turns: Vec<_> = war.games.iter().map(|game| past.turn(game)).collect();
    if let [_, .., last] = &mut turns[..] {
        last.get_or_insert(Turn::Latest);
    }
    turns
}

/// What the games so far say about the next one.
#[derive(Default)]
struct Past<'a> {
    /// How many planets each player holds.
    held: BTreeMap<&'a str, usize>,
    /// How many planets each system has, and how many of them each player holds.
    sizes: BTreeMap<Address, usize>,
    shares: BTreeMap<(Address, &'a str), usize>,
    /// Everyone who took a planet so far.
    rulers: BTreeMap<Place, Vec<&'a str>>,
    /// The last player who had more planets than anyone else.
    leader: Option<&'a str>,
}

impl<'a> Past<'a> {
    fn turn(&mut self, game: &'a Fought) -> Option<Turn> {
        let held = &mut self.held;
        let winner = game.winner().filter(|_| game.taken)?.player.as_str();
        let first = held.is_empty();
        *held.entry(winner).or_default() += 1;
        let mut out = None;
        if let Some(loser) = &game.before {
            let left = held.entry(&loser.player).or_default();
            *left = left.saturating_sub(1);
            out = (*left == 0).then(|| Turn::Out(loser.player.clone()));
        }
        let system = game.place.system;
        let size = self.sizes.get(&system).copied();
        let mut broken = None;
        if let Some(loser) = &game.before {
            let share = self.shares.entry((system, &loser.player)).or_default();
            broken = (Some(*share) == size).then(|| Turn::Breaks(loser.player.clone()));
            *share = share.saturating_sub(1);
        }
        let share = self.shares.entry((system, winner)).or_default();
        *share += 1;
        let falls = (Some(*share) == size).then_some(Turn::Falls);
        let most = held.values().copied().max().unwrap_or_default();
        let mut leaders = held.iter().filter(|(_, planets)| **planets == most);
        let alone = leaders.next().filter(|_| leaders.next().is_none());
        let old = self.leader;
        self.leader = alone.map(|(player, _)| *player).or(old);
        let leads = old.is_some() && old != self.leader;
        let level = alone.is_none() && held.get(winner) == Some(&most) && most >= LEVEL;
        let level = level && old != Some(winner);
        let rulers = self.rulers.entry(game.place).or_default();
        let back = rulers.contains(&winner);
        rulers.push(winner);
        let first = first.then_some(Turn::First);
        let lead = leads.then_some(Turn::Lead);
        falls
            .or(broken)
            .or(first)
            .or(out)
            .or(lead)
            .or_else(|| level.then_some(Turn::Level))
            .or_else(|| back.then_some(Turn::Back))
    }
}

/// How the replay shows a game.
#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    pub turn: Option<Turn>,
    /// Seconds from its start until both sides meet, while the view flies to the planet.
    pub meets: f64,
    /// Seconds until the next game.
    pub lasts: f64,
}

/// How long the replay may take, in seconds. A longer war plays faster, down to this part of the
/// time.
const WHOLE: f64 = 100.0;
const FASTEST: f64 = 0.6;

/// How the replay shows each game.
pub fn beats(war: &War) -> Vec<Beat> {
    let mut before = None;
    let games = war.games.iter().zip(turns(war)).map(|(game, turn)| {
        // Another planet of the same system is close.
        let system = Some(game.place.system);
        let meets = if before == system { 1.15 } else { 1.9 };
        before = system;
        let after = match (&turn, game.taken) {
            (Some(_), _) => 3.1,
            (None, true) => 1.25,
            (None, false) => 0.95,
        };
        Beat {
            turn,
            meets,
            lasts: meets + after,
        }
    });
    let mut beats: Vec<_> = games.collect();
    let whole: f64 = beats.iter().map(|beat| beat.lasts).sum();
    let faster = (WHOLE / whole).clamp(FASTEST, 1.0);
    for beat in &mut beats {
        beat.meets *= faster;
        beat.lasts *= faster;
    }
    beats
}

/// The planet that changed hands the most, and how often, if one did more than once.
pub fn most_taken(games: &[Fought]) -> Option<(Place, usize)> {
    most(
        games
            .iter()
            .filter(|game| game.taken)
            .map(|game| game.place),
    )
    .filter(|one| one.1 > 1)
}

/// The system with the most games, and how many it had.
pub fn most_fought(games: &[Fought]) -> Option<(Address, usize)> {
    most(games.iter().map(|game| game.place.system))
}

/// What comes up the most, and how often.
fn most<T: Ord>(all: impl Iterator<Item = T>) -> Option<(T, usize)> {
    let mut counts = BTreeMap::new();
    for one in all {
        *counts.entry(one).or_insert(0) += 1;
    }
    counts.into_iter().rev().max_by_key(|(_, count)| *count)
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
                    campaign: String::new(),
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
        let whole = War::of("", entries);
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
                let size = then.system(*system).planets.len();
                let holder = moment.whole(*system, size);
                assert!(holder.is_none() || holder == then.holder(*system));
                let held = |player: &&&str| {
                    let claims = then.systems[system].claims.values();
                    claims
                        .filter(|claim| claim.holder.player == **player)
                        .count()
                        == size
                };
                assert_eq!(holder, PLAYERS.iter().find(held).copied());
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
            let war = War::of("", &entries);
            assert_eq!(battlefields(&war.games).len(), 3);
            let last = entries
                .iter()
                .rfind(|one| matches!(one.deed, Deed::Fight { .. }));
            assert_eq!(war.games.last().unwrap().at, last.unwrap().at);
        }
    }

    #[test]
    fn turning_points_are_found() {
        let home = War::default().home();
        let game = |planet, winner, loser| (planet, [winner, loser], Some(0));
        let mut entries = Vec::new();
        let played = [
            game(1, "ada", "bram"),
            (2, ["ada", "bram"], None),
            game(1, "bram", "ada"),
            game(1, "bram", "ada"),
            game(1, "ada", "bram"),
            game(1, "ada", "bram"),
            game(2, "ada", "bram"),
            game(4, "bram", "ada"),
            game(3, "ada", "bram"),
            game(3, "bram", "ada"),
            game(3, "bram", "ada"),
            game(5, "ada", "bram"),
            game(3, "ada", "bram"),
            game(3, "ada", "bram"),
            game(4, "ada", "bram"),
            game(4, "ada", "bram"),
            game(1, "bram", "ada"),
            game(1, "bram", "ada"),
        ];
        for ((planet, sides, winner), number) in played.into_iter().zip(1..) {
            let deed = Deed::Fight {
                battle: number.to_string(),
                place: Place {
                    system: home,
                    planet: Some(planet),
                },
                sides: sides.map(|player| Side {
                    player: player.into(),
                    team: String::new(),
                }),
                winner,
            };
            entries.push(Entry {
                number,
                campaign: String::new(),
                player: String::new(),
                at: 0,
                deed,
            });
        }
        let war = War::of("", &entries);
        assert_eq!(war.system(home).planets.len(), 5);
        let (ada, bram) = ("ada".to_owned(), "bram".to_owned());
        let expected = [
            Some(Turn::First),
            None,
            None,
            Some(Turn::Out(ada.clone())),
            None,
            Some(Turn::Out(bram)),
            None,
            None,
            // Three of five planets are not the whole system.
            None,
            None,
            None,
            None,
            None,
            Some(Turn::Back),
            None,
            Some(Turn::Falls),
            None,
            Some(Turn::Breaks(ada)),
        ];
        assert_eq!(turns(&war), expected);
        let first = Place {
            system: home,
            planet: Some(1),
        };
        assert_eq!(most_taken(&war.games), Some((first, 4)));
        assert_eq!(most_fought(&war.games), Some((home, 18)));
        assert_eq!(turns(&War::of("", &entries[..3]))[2], Some(Turn::Latest));
        assert!(turns(&War::default()).is_empty() && most_fought(&[]).is_none());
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
