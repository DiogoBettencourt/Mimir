//! Who holds what in the galaxy, and the rules by which that changes.
//!
//! A War keeps a list of what the players did in all of its campaigns, and nothing else. [`War`]
//! goes through that list from the start, so the server and every device come to the same result,
//! and what players take back is simply no longer in the list. A game is in it once its result is
//! confirmed. All numbers of the rules are in [`RULES`].

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    address::Address,
    names,
    place::Place,
    planets::{MOST, Orbit, StarSystem},
    search,
    setting::{Landmark, Setting},
    stars,
};
use shared::PlanetKind;

/// The numbers of the game. Another number changes how the whole campaign so far is counted.
pub struct Rules {
    /// Wins that it takes to get a planet that nobody holds.
    pub wins_for_free: u8,
    /// Wins that it takes to get a planet that another player holds. The holder must not win there
    /// in between.
    pub wins_for_held: u8,
    /// Whether players have to travel until someone changes that.
    pub warp: bool,
    /// How far one jump goes, in light years.
    pub jump: f64,
    /// Jumps that a player starts with, and gets for each game, won or lost.
    pub first_jumps: u32,
    pub jumps_per_game: u32,
    /// Where everyone starts if the setting does not say: a star in a spiral arm.
    pub home: &'static str,
}

pub const RULES: Rules = Rules {
    wins_for_free: 1,
    wins_for_held: 2,
    warp: true,
    jump: 10_000.0,
    first_jumps: 2,
    jumps_per_game: 1,
    home: "DBBJ-009P-P00E",
};

/// A player with the kill team that they play a game with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    pub player: String,
    pub team: String,
}

/// Something that a player does in the galaxy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Deed {
    /// A campaign begins in a system, where its players start. Only the server adds this.
    Begin {
        system: Address,
    },
    /// A game counts. Only the server adds this, when a player confirms the report of the game.
    Fight {
        /// The ID of the report.
        battle: String,
        place: Place,
        sides: [Side; 2],
        /// The place of the winner in `sides`, or nothing for a draw.
        winner: Option<u8>,
    },
    /// Changes a planet, which only its holder does.
    Design {
        place: Place,
        name: String,
        kind: PlanetKind,
        seed: u32,
        radius: f32,
    },
    /// Changes a system, which only its holder does: its name, and where its planets are. More
    /// orbits than before bring new planets, and fewer take the last ones away.
    Build {
        system: Address,
        name: String,
        orbits: Vec<Orbit>,
    },
    Travel {
        to: Address,
    },
    /// Turns the rules about travelling on or off for everyone.
    Warp {
        on: bool,
    },
    /// Gives the galaxy another setting, or the usual one again. Systems that players touched stay
    /// as they are.
    Setting {
        setting: Option<Box<Setting>>,
    },
}

/// A deed as the War keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Counts from 1 in each War.
    pub number: u32,
    /// The campaign in which it happened.
    pub campaign: String,
    pub player: String,
    /// In seconds since 1970.
    pub at: i64,
    pub deed: Deed,
}

/// What a player sends: the deed, and how many entries they knew of. If there are more by now, the
/// rules may say something else, so the player has to look again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewEntry {
    pub known: u32,
    pub deed: Deed,
}

/// A planet that a player holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    /// The player, and the kill team that took the planet, which is its garrison.
    pub holder: Side,
    /// The number of the entry that took it.
    pub since: u32,
    /// Who attacks it, and how many games in a row they won here.
    pub siege: Option<(String, u8)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touched {
    /// The system as it is now, from the first game or change on. After that, another setting does
    /// not change it any more.
    pub system: Option<StarSystem>,
    /// Who changed it last, if anyone did.
    pub changed_by: Option<String>,
    /// By the numbers of the planets, which count from 1.
    pub claims: BTreeMap<u8, Claim>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Traveller {
    pub at: Address,
    pub jumps: u32,
}

/// What a game changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Fought {
    /// The ID of its report.
    pub battle: String,
    /// When it counted, in seconds since 1970.
    pub at: i64,
    pub place: Place,
    pub sides: [Side; 2],
    pub winner: Option<u8>,
    /// Who held the planet before.
    pub before: Option<Side>,
    /// Whether the winner took it with this game.
    pub taken: bool,
    /// Who attacks the planet afterwards, and how many games in a row they won there.
    pub siege: Option<(String, u8)>,
    /// Who held the whole system before and after, if that changed.
    pub system: Option<[Option<String>; 2]>,
}

impl Fought {
    pub fn winner(&self) -> Option<&Side> {
        self.sides.get(usize::from(self.winner?))
    }
}

/// The galaxy as the players of all campaigns have made it. Whatever is not in here is as the seed
/// made it.
#[derive(Debug, Clone, PartialEq)]
pub struct War {
    /// The campaign that this is about. Each has a start and travellers of its own, and shares the
    /// rest with the others.
    pub campaign: String,
    pub systems: BTreeMap<Address, Touched>,
    /// The systems that a player has entered. They stay in play, whichever campaign it was in.
    pub in_play: BTreeSet<Address>,
    /// Where each campaign began.
    starts: HashMap<String, Address>,
    /// By the campaign and the player.
    travellers: HashMap<(String, String), Traveller>,
    /// The first one comes first.
    pub games: Vec<Fought>,
    pub warp: bool,
    pub setting: Arc<Setting>,
    /// The number of the last entry.
    pub entries: u32,
}

impl Default for War {
    fn default() -> Self {
        Self {
            campaign: String::new(),
            systems: BTreeMap::new(),
            in_play: BTreeSet::new(),
            starts: HashMap::new(),
            travellers: HashMap::new(),
            games: Vec::new(),
            warp: RULES.warp,
            setting: Setting::standard(),
            entries: 0,
        }
    }
}

impl War {
    /// The War as one of its campaigns sees it, from everything that happened in all of them.
    pub fn of<'a>(campaign: &str, entries: impl IntoIterator<Item = &'a Entry>) -> Self {
        let mut war = Self {
            campaign: campaign.to_owned(),
            ..Self::default()
        };
        for entry in entries {
            war.add(entry);
        }
        war
    }

    /// Where the players of the campaign start.
    pub fn home(&self) -> Address {
        self.home_of(&self.campaign)
    }

    /// Where a campaign began. If it has not, where the setting says, or else in a spiral arm.
    fn home_of(&self, campaign: &str) -> Address {
        let usual = || RULES.home.parse().expect("a test checks it");
        let begun = self.starts.get(campaign).copied();
        begun.or_else(|| self.setting.home()).unwrap_or_else(usual)
    }

    /// The system as players changed it, or as the seed made it.
    pub fn system(&self, address: Address) -> StarSystem {
        let kept = self
            .systems
            .get(&address)
            .and_then(|one| one.system.as_ref());
        kept.cloned()
            .unwrap_or_else(|| self.setting.system(address))
    }

    pub fn claim(&self, place: Place) -> Option<&Claim> {
        self.systems.get(&place.system)?.claims.get(&place.planet?)
    }

    /// The player who holds most of the planets of a system, and with that the system.
    pub fn holder(&self, system: Address) -> Option<&str> {
        let claims = &self.systems.get(&system)?.claims;
        let planets = self.system(system).planets.len();
        claims.values().find_map(|claim| {
            let player = claim.holder.player.as_str();
            let held = claims.values().filter(|one| one.holder.player == player);
            (held.count() * 2 > planets).then_some(player)
        })
    }

    pub fn planets(&self, player: &str) -> usize {
        let claims = self.systems.values().flat_map(|one| one.claims.values());
        claims.filter(|claim| claim.holder.player == player).count()
    }

    pub fn systems(&self, player: &str) -> usize {
        let held = self.systems.keys();
        held.filter(|one| self.holder(**one) == Some(player))
            .count()
    }

    /// Where a player is in the campaign.
    pub fn traveller(&self, player: &str) -> Traveller {
        self.traveller_in(&self.campaign, player)
    }

    fn traveller_in(&self, campaign: &str, player: &str) -> Traveller {
        let start = || Traveller {
            at: self.home_of(campaign),
            jumps: RULES.first_jumps,
        };
        let key = (campaign.to_owned(), player.to_owned());
        self.travellers.get(&key).cloned().unwrap_or_else(start)
    }

    /// Who of two players says where they fight: the one with fewer planets, so that whoever is
    /// behind can choose a planet that is worth it. Nobody if they have the same number.
    pub fn chooser<'a>(&self, one: &'a str, other: &'a str) -> Option<&'a str> {
        match self.planets(one).cmp(&self.planets(other)) {
            std::cmp::Ordering::Less => Some(one),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(other),
        }
    }

    /// Whether a game between two players at a place can count, and if not, why. Where the players
    /// are does not matter, because they may have travelled on since they played.
    pub fn can_count(&self, place: Place, players: [&str; 2]) -> Result<(), &'static str> {
        let Some(planet) = place.planet else {
            return Err("Choose a planet to fight for.");
        };
        if usize::from(planet) > self.system(place.system).planets.len() {
            return Err("This planet does not exist.");
        }
        if players[0] == players[1] {
            return Err("A game is between two different players.");
        }
        if let Some(claim) = self.claim(place)
            && !players.contains(&claim.holder.player.as_str())
        {
            return Err("Only the player who holds this planet can defend it.");
        }
        Ok(())
    }

    /// Whether two players may fight at a place now, and if not, why.
    pub fn can_fight(&self, place: Place, players: [&str; 2]) -> Result<(), &'static str> {
        self.can_count(place, players)?;
        let here = |player: &str| self.traveller(player).at == place.system;
        // The other one follows for this game, wherever they are. So two players can always meet.
        let there = match self.chooser(players[0], players[1]) {
            Some(chooser) => here(chooser),
            None => players.into_iter().any(here),
        };
        if self.warp && !there {
            return Err(
                "The player who chooses where to fight has to be in this system. Travel there first, or fight where they are.",
            );
        }
        Ok(())
    }

    /// Whether a player may say that two players fight at a place next, and if not, why.
    pub fn can_plan(
        &self,
        player: &str,
        place: Place,
        players: [&str; 2],
    ) -> Result<(), &'static str> {
        if !players.contains(&player) {
            return Err("Only the two players of a game can plan it.");
        }
        self.can_fight(place, players)?;
        match self.chooser(players[0], players[1]) {
            Some(chooser) if chooser != player => {
                Err("The player with fewer planets chooses where you fight next.")
            }
            _ => Ok(()),
        }
    }

    /// What a game would change if it counted now.
    pub fn outlook(&self, place: Place, sides: [Side; 2], winner: Option<u8>) -> Option<Fought> {
        let mut war = self.clone();
        war.add(&Entry {
            number: self.entries + 1,
            campaign: self.campaign.clone(),
            player: String::new(),
            at: 0,
            deed: Deed::Fight {
                battle: String::new(),
                place,
                sides,
                winner,
            },
        });
        war.games.pop()
    }

    /// Jumps from where a player is.
    pub fn jumps(&self, player: &str, to: Address) -> u32 {
        jumps_between(self.traveller(player).at, to)
    }

    /// Whether a player may change a planet, and if not, why. Whoever takes a planet shapes it.
    pub fn can_design(&self, player: &str, place: Place) -> Result<(), &'static str> {
        match self.claim(place) {
            Some(claim) if claim.holder.player == player => Ok(()),
            _ => Err("Only the player who holds this planet can change it."),
        }
    }

    /// Whether a player may change a system as a whole, and if not, why.
    pub fn can_build(&self, player: &str, system: Address) -> Result<(), &'static str> {
        match self.holder(system) {
            Some(holder) if holder == player => Ok(()),
            _ => Err("Only the player who holds this system can change it."),
        }
    }

    /// Whether something outside of a system has a name already: a system or a planet of a player, a
    /// famous one, or one that nobody has touched. Nobody can take the name of a system that was
    /// renamed either, because it still leads there.
    pub fn taken(&self, name: &str, system: Address) -> bool {
        let name = names::plain(name);
        let numbered = search::planet(&name).and_then(|(name, _)| self.setting.find(name));
        let has = |one: &str| names::plain(one) == name;
        let known = self
            .systems
            .iter()
            .map(|(address, one)| (Some(*address), &one.system));
        let mut known = known.filter_map(|(address, one)| Some((address, one.as_ref()?)));
        let mut famous = self.setting.landmarks.iter();
        let elsewhere = |one: Option<Address>| one.is_some_and(|one| one != system);
        elsewhere(self.setting.find(&name))
            || elsewhere(numbered)
            || known.any(|(address, one)| {
                elsewhere(address)
                    && (has(&one.name) || one.planets.iter().any(|planet| has(&planet.name)))
            })
            || famous.any(|one| {
                elsewhere(one.address) && one.planets.iter().any(|planet| has(&planet.name))
            })
    }

    /// Checks the names that a player changed in a system.
    fn has_names_of_its_own(
        &self,
        address: Address,
        system: &StarSystem,
    ) -> Result<(), &'static str> {
        let before = self.system(address);
        let names = |one: &StarSystem| {
            let planets = one.planets.iter().map(|planet| planet.name.clone());
            planets.chain([one.name.clone()]).collect::<Vec<_>>()
        };
        let before = names(&before);
        let planets = || system.planets.iter().map(|one| names::plain(&one.name));
        let same = planets()
            .enumerate()
            .any(|(place, one)| planets().skip(place + 1).any(|other| one == other));
        let mut new = names(system)
            .into_iter()
            .filter(|name| !before.contains(name));
        match same || new.any(|name| self.taken(&name, address)) {
            true => Err("Something else in the galaxy has this name already. Choose another one."),
            false => Ok(()),
        }
    }

    /// Whether a player may do something now. Returns it with tidy text, or says why not.
    pub fn checked(&self, player: &str, deed: Deed) -> Result<Deed, &'static str> {
        match deed {
            Deed::Begin { system } => match self.starts.contains_key(&self.campaign) {
                true => Err("This campaign has begun already."),
                false => Ok(Deed::Begin { system }),
            },
            Deed::Fight {
                battle,
                place,
                sides,
                winner,
            } => {
                self.can_count(place, sides.each_ref().map(|side| side.player.as_str()))?;
                if winner.is_some_and(|winner| winner > 1) {
                    return Err("Choose who won.");
                }
                Ok(Deed::Fight {
                    battle,
                    place,
                    sides,
                    winner,
                })
            }
            Deed::Design {
                place,
                name,
                kind,
                seed,
                radius,
            } => {
                self.can_design(player, place)?;
                let deed = Deed::Design {
                    place,
                    name: name.trim().to_owned(),
                    kind,
                    seed,
                    radius,
                };
                let system = self.designed(&deed).checked()?;
                self.has_names_of_its_own(place.system, &system)?;
                Ok(deed)
            }
            Deed::Build {
                system,
                name,
                orbits,
            } => {
                self.can_build(player, system)?;
                // Before anything is made from them.
                if orbits.len() > MOST {
                    return Err("A system has at most 11 planets.");
                }
                let claims = &self
                    .systems
                    .get(&system)
                    .ok_or("Nobody was here yet.")?
                    .claims;
                // An odd number stays odd, so that two players cannot hold half each.
                if self.system(system).planets.len() % 2 != orbits.len() % 2 {
                    return Err("Planets are added and removed two at a time.");
                }
                if claims
                    .keys()
                    .any(|planet| usize::from(*planet) > orbits.len())
                {
                    return Err("A planet that someone holds stays.");
                }
                let held = claims
                    .values()
                    .filter(|claim| claim.holder.player == player);
                if held.count() * 2 <= orbits.len() {
                    return Err("With that many planets, you would not hold the system any more.");
                }
                let deed = Deed::Build {
                    system,
                    name: name.trim().to_owned(),
                    orbits,
                };
                let design = self.designed(&deed).checked()?;
                self.has_names_of_its_own(system, &design)?;
                Ok(deed)
            }
            Deed::Travel { to } => {
                if !self.warp {
                    return Err("Travelling is turned off. You can fight anywhere.");
                }
                let traveller = self.traveller(player);
                if traveller.at == to {
                    return Err("You are there already.");
                }
                if self.jumps(player, to) > traveller.jumps {
                    return Err(
                        "That is too far for the jumps you have. Every game brings one more.",
                    );
                }
                Ok(Deed::Travel { to })
            }
            Deed::Warp { on } => Ok(Deed::Warp { on }),
            Deed::Setting { setting } => {
                let setting = setting.map(|one| (*one).checked()).transpose()?;
                let mut famous = setting.iter().flat_map(|one| &one.landmarks);
                let taken = |one: &Landmark| {
                    let mut touched = self.systems.iter();
                    touched.any(|(address, touched)| {
                        let system = touched.system.as_ref();
                        one.address != Some(*address)
                            && system.is_some_and(|system| system.name == one.name)
                    })
                };
                if famous.any(taken) {
                    return Err(
                        "A player has named another system like a famous one in this setting.",
                    );
                }
                Ok(Deed::Setting {
                    setting: setting.map(Box::new),
                })
            }
        }
    }

    /// Counts an entry that was checked when it was made. It does not check again, so that a
    /// campaign still opens after the rules have changed.
    pub fn add(&mut self, entry: &Entry) {
        self.entries = entry.number;
        let key = |player: &str| (entry.campaign.clone(), player.to_owned());
        match &entry.deed {
            Deed::Begin { system } => {
                self.starts.insert(entry.campaign.clone(), *system);
                self.in_play.insert(*system);
            }
            Deed::Fight {
                battle,
                place,
                sides,
                winner,
            } => {
                for side in sides {
                    let mut traveller = self.traveller_in(&entry.campaign, &side.player);
                    traveller.jumps += RULES.jumps_per_game;
                    self.travellers.insert(key(&side.player), traveller);
                }
                // Whoever fights there is there, also when they followed or need not travel.
                self.in_play.insert(place.system);
                let holder = |war: &Self| war.holder(place.system).map(str::to_owned);
                let before = (self.claim(*place).cloned(), holder(self));
                let system = self.system(place.system);
                self.systems.entry(place.system).or_default().system = Some(system);
                let taken = self.fight(entry.number, *place, sides, *winner);
                let after = holder(self);
                let siege = self.claim(*place).and_then(|claim| claim.siege.clone());
                self.games.push(Fought {
                    battle: battle.clone(),
                    at: entry.at,
                    place: *place,
                    sides: sides.clone(),
                    winner: *winner,
                    before: before.0.map(|claim| claim.holder),
                    taken,
                    siege,
                    system: (before.1 != after).then_some([before.1, after]),
                });
            }
            Deed::Design { place, .. } => {
                let changed = self.designed(&entry.deed);
                self.change(place.system, &entry.player, changed);
            }
            Deed::Build { system, .. } => {
                let changed = self.designed(&entry.deed);
                self.change(*system, &entry.player, changed);
            }
            Deed::Travel { to } => {
                let before = self.traveller_in(&entry.campaign, &entry.player);
                let traveller = Traveller {
                    at: *to,
                    jumps: before.jumps.saturating_sub(jumps_between(before.at, *to)),
                };
                self.travellers.insert(key(&entry.player), traveller);
                self.in_play.insert(*to);
            }
            Deed::Warp { on } => self.warp = *on,
            Deed::Setting { setting } => {
                self.setting = match setting {
                    Some(setting) => Arc::new((**setting).clone()),
                    None => Setting::standard(),
                };
            }
        }
    }

    /// Returns whether the winner took the planet.
    fn fight(&mut self, number: u32, place: Place, sides: &[Side; 2], winner: Option<u8>) -> bool {
        let winner = winner.and_then(|winner| sides.get(usize::from(winner)));
        let (Some(winner), Some(planet)) = (winner, place.planet) else {
            // A draw changes nothing, also not how often someone won before.
            return false;
        };
        let claims = &mut self.systems.entry(place.system).or_default().claims;
        let claim = claims.get_mut(&planet);
        let (needed, held) = match claim {
            Some(claim) if claim.holder.player == winner.player => {
                claim.siege = None;
                return false;
            }
            Some(claim) => (RULES.wins_for_held, Some(claim)),
            None => (RULES.wins_for_free, None),
        };
        if let Some(claim) = held {
            let wins = match &claim.siege {
                Some((attacker, wins)) if *attacker == winner.player => wins + 1,
                _ => 1,
            };
            if wins < needed {
                claim.siege = Some((winner.player.clone(), wins));
                return false;
            }
        }
        claims.insert(
            planet,
            Claim {
                holder: winner.clone(),
                since: number,
                siege: None,
            },
        );
        true
    }

    /// The system as it is after a deed that changes it.
    fn designed(&self, deed: &Deed) -> StarSystem {
        match deed {
            Deed::Design {
                place,
                name,
                kind,
                seed,
                radius,
            } => {
                let mut system = self.system(place.system);
                let index = usize::from(place.planet.unwrap_or(1)) - 1;
                if let Some(planet) = system.planets.get_mut(index) {
                    planet.name = name.clone();
                    (planet.kind, planet.seed, planet.radius) = (*kind, *seed, *radius);
                }
                system
            }
            Deed::Build {
                system,
                name,
                orbits,
            } => self.system(*system).reshaped(*system, name.clone(), orbits),
            _ => unreachable!("other deeds change no system"),
        }
    }

    fn change(&mut self, system: Address, player: &str, changed: StarSystem) {
        let touched = self.systems.entry(system).or_default();
        touched.system = Some(changed);
        touched.changed_by = Some(player.to_owned());
    }
}

fn jumps_between(from: Address, to: Address) -> u32 {
    let distance = stars::position(from).distance(stars::position(to));
    (distance / RULES.jump).ceil() as u32
}

impl Deed {
    /// The system that it happened in, if it did in one.
    fn system(&self) -> Option<Address> {
        match self {
            Self::Begin { system } | Self::Build { system, .. } => Some(*system),
            Self::Fight { place, .. } | Self::Design { place, .. } => Some(place.system),
            Self::Travel { to } => Some(*to),
            Self::Warp { .. } | Self::Setting { .. } => None,
        }
    }
}

/// Whether a change to the list of entries would pull the ground from under what stays in it: an
/// entry that would break the rules without what was before it, or a system that would look
/// different although nobody changed it. A journey that put a system in play also stays once
/// something else has happened there. What nobody would allow any more either way does not
/// matter, so that new rules do not lock old campaigns.
pub fn upsets(before: &[Entry], after: &[Entry]) -> bool {
    let left_behind = |one: &Entry| {
        matches!(one.deed, Deed::Travel { .. })
            && !after.contains(one)
            && after
                .iter()
                .any(|later| later.number > one.number && later.deed.system() == one.deed.system())
    };
    if before.iter().any(left_behind) {
        return true;
    }
    let mut allowed = HashSet::new();
    let mut old = War::default();
    for entry in before {
        old.campaign.clone_from(&entry.campaign);
        if old.checked(&entry.player, entry.deed.clone()).is_ok() {
            allowed.insert(entry.number);
        }
        old.add(entry);
    }
    let mut new = War::default();
    for entry in after {
        new.campaign.clone_from(&entry.campaign);
        if allowed.contains(&entry.number)
            && new.checked(&entry.player, entry.deed.clone()).is_err()
        {
            return true;
        }
        new.add(entry);
    }
    let all = [(before, after), (after, before)];
    let changed = all.into_iter().flat_map(|(these, those)| {
        let changed = these.iter().filter(|one| !those.contains(one));
        changed.filter_map(|one| match &one.deed {
            Deed::Design { place, .. } => Some(place.system),
            Deed::Build { system, .. } => Some(*system),
            _ => None,
        })
    });
    let changed: Vec<_> = changed.collect();
    old.systems.iter().any(|(address, touched)| {
        let now = new.systems.get(address);
        now.is_some_and(|now| now.system != touched.system) && !changed.contains(address)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::Sound;
    use crate::{shape::Shape, sight};
    use glam::DVec3;

    fn home() -> Address {
        War::default().home()
    }

    fn side(player: &str) -> Side {
        Side {
            player: player.into(),
            team: format!("team of {player}"),
        }
    }

    /// A campaign that keeps its entries, as the server does.
    #[derive(Default)]
    struct Table {
        entries: Vec<Entry>,
        war: War,
    }

    impl Table {
        fn deed(&mut self, player: &str, deed: Deed) -> Result<(), &'static str> {
            let entry = Entry {
                number: self.war.entries + 1,
                campaign: self.war.campaign.clone(),
                player: player.into(),
                at: 0,
                deed: self.war.checked(player, deed)?,
            };
            self.war.add(&entry);
            self.entries.push(entry);
            assert_eq!(War::of(&self.war.campaign, &self.entries), self.war);
            Ok(())
        }

        fn fight(
            &mut self,
            planet: u8,
            players: [&str; 2],
            winner: Option<u8>,
        ) -> Result<(), &str> {
            // Players say so before their game, and it counts once it is confirmed.
            self.war.can_fight(at(planet), players)?;
            self.deed(players[0], fight(planet, players, winner))
        }

        fn holder(&self, planet: u8) -> Option<&str> {
            let claim = self.war.claim(at(planet))?;
            Some(&claim.holder.player)
        }
    }

    fn fight(planet: u8, players: [&str; 2], winner: Option<u8>) -> Deed {
        Deed::Fight {
            battle: format!("game on {planet}"),
            place: at(planet),
            sides: players.map(side),
            winner,
        }
    }

    fn at(planet: u8) -> Place {
        Place {
            system: home(),
            planet: Some(planet),
        }
    }

    #[test]
    fn everyone_starts_at_a_star_that_exists() {
        let shape = Shape::new();
        let near = sight::nearest(&shape, DVec3::new(-19_000.0, 0.0, 14_000.0));
        assert_eq!(near.unwrap().to_string(), RULES.home);
        let war = War {
            setting: Arc::new(Setting::default()),
            ..War::default()
        };
        assert_eq!(war.home().to_string(), RULES.home);
        assert!(stars::find(&shape, home()).is_some());
    }

    #[test]
    fn one_win_takes_a_free_planet_and_two_in_a_row_a_held_one() {
        let mut table = Table::default();
        table.fight(1, ["ada", "bram"], None).unwrap();
        assert_eq!(table.holder(1), None);
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        assert_eq!(table.holder(1), Some("ada"));

        table.fight(1, ["bram", "ada"], Some(0)).unwrap();
        assert_eq!(table.holder(1), Some("ada"));
        // The defence breaks the siege.
        table.fight(1, ["bram", "ada"], Some(1)).unwrap();
        table.fight(1, ["bram", "ada"], Some(0)).unwrap();
        assert_eq!(table.holder(1), Some("ada"));
        // A draw does not.
        table.fight(1, ["bram", "ada"], None).unwrap();
        table.fight(1, ["bram", "ada"], Some(0)).unwrap();
        assert_eq!(table.holder(1), Some("bram"));
        let last = table.war.games.last().unwrap();
        assert!(last.taken);
        assert_eq!(last.before, Some(side("ada")));
    }

    #[test]
    fn most_planets_hold_the_system() {
        let mut table = Table::default();
        let planets = table.war.system(home()).planets.len() as u8;
        let needed = planets / 2 + 1;
        for planet in 1..=needed {
            assert_eq!(table.war.holder(home()), None);
            table.fight(planet, ["ada", "bram"], Some(0)).unwrap();
        }
        assert_eq!(table.war.holder(home()), Some("ada"));
        assert_eq!(
            (table.war.planets("ada"), table.war.systems("ada")),
            (needed.into(), 1)
        );
        let last = table.war.games.last().unwrap();
        assert_eq!(last.system, Some([None, Some("ada".into())]));
    }

    #[test]
    fn only_the_holder_defends_a_planet() {
        let mut table = Table::default();
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        assert!(table.fight(1, ["bram", "cleo"], Some(0)).is_err());
        assert!(table.fight(200, ["bram", "ada"], Some(0)).is_err());
        assert!(table.fight(2, ["ada", "ada"], Some(0)).is_err());
    }

    #[test]
    fn whoever_is_behind_plans_the_next_game() {
        let mut table = Table::default();
        let both = ["ada", "bram"];
        assert_eq!(table.war.can_plan("ada", at(2), both), Ok(()));
        assert_eq!(table.war.can_plan("bram", at(2), both), Ok(()));
        assert!(table.war.can_plan("cleo", at(2), both).is_err());
        table.fight(1, both, Some(0)).unwrap();
        assert_eq!(table.war.chooser("ada", "bram"), Some("bram"));
        assert!(table.war.can_plan("ada", at(2), both).is_err());
        assert_eq!(table.war.can_plan("bram", at(2), both), Ok(()));
    }

    #[test]
    fn a_game_can_be_looked_at_before_it_counts() {
        let mut table = Table::default();
        let sides = || ["ada", "bram"].map(side);
        let taken = |war: &War, winner| war.outlook(at(1), sides(), winner).unwrap().taken;
        assert!(taken(&table.war, Some(1)));
        assert!(!taken(&table.war, None));
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        assert!(!taken(&table.war, Some(1)));
        table.fight(1, ["ada", "bram"], Some(1)).unwrap();
        assert!(taken(&table.war, Some(1)));
        assert_eq!(table.holder(1), Some("ada"));
    }

    #[test]
    fn nothing_is_taken_back_that_something_else_stands_on() {
        let mut table = Table::default();
        let design = Deed::Design {
            place: at(1),
            name: "Lantern Hold".into(),
            kind: PlanetKind::Ice,
            seed: 4012,
            radius: 1.0,
        };
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        table.deed("ada", design).unwrap();
        table.fight(2, ["ada", "bram"], Some(1)).unwrap();
        table.deed("ada", Deed::Setting { setting: None }).unwrap();
        let all = &table.entries;
        let without = |number: usize| {
            let mut left = all.clone();
            left.remove(number - 1);
            upsets(all, &left)
        };
        // Ada changed the planet of the first game, and nobody needs the rest.
        assert_eq!([1, 2, 3, 4].map(without), [true, false, false, false]);
        assert!(upsets(&all[..3], &all[1..]));
        assert!(!upsets(&all[1..], all));
        // Whoever defended a planet had to hold it.
        table.fight(2, ["bram", "ada"], Some(0)).unwrap();
        assert!(!upsets(&table.entries, &table.entries));
    }

    #[test]
    fn a_journey_costs_jumps_and_games_bring_them() {
        let mut table = Table::default();
        let shape = Shape::new();
        let from = stars::position(home());
        let away = |distance: f64| sight::nearest(&shape, from + DVec3::X * distance).unwrap();
        let (near, far) = (away(9_000.0), away(25_000.0));
        assert_eq!(
            (table.war.jumps("ada", near), table.war.jumps("ada", far)),
            (1, 3)
        );
        assert!(table.deed("ada", Deed::Travel { to: far }).is_err());
        table.fight(1, ["ada", "bram"], Some(1)).unwrap();
        table.deed("ada", Deed::Travel { to: far }).unwrap();
        assert_eq!(table.war.traveller("ada"), Traveller { at: far, jumps: 0 });
        assert!(table.deed("ada", Deed::Travel { to: home() }).is_err());

        // It still counts, because they played before the journey.
        let late = fight(2, ["ada", "bram"], None);
        assert!(table.war.checked("ada", late).is_ok());
        // Ada is behind, so they fight where Ada is, and Bram comes along.
        assert!(table.fight(2, ["ada", "bram"], Some(1)).is_err());
        let there = Place {
            system: far,
            planet: Some(1),
        };
        assert_eq!(table.war.can_fight(there, ["ada", "bram"]), Ok(()));
        table.deed("bram", Deed::Warp { on: false }).unwrap();
        table.fight(2, ["ada", "bram"], Some(1)).unwrap();
        assert!(table.deed("ada", Deed::Travel { to: near }).is_err());
    }

    /// The closest system to one that far from where everyone starts.
    fn away(distance: f64) -> Address {
        let from = stars::position(home());
        sight::nearest(&Shape::new(), from + DVec3::X * distance).unwrap()
    }

    #[test]
    fn campaigns_share_planets_but_not_travellers() {
        let mut table = Table::default();
        let (near, start) = (away(9_000.0), away(-9_000.0));
        table.war.campaign = "first".into();
        table.deed("ada", Deed::Begin { system: home() }).unwrap();
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        table.deed("ada", Deed::Travel { to: near }).unwrap();
        assert!(table.deed("ada", Deed::Begin { system: start }).is_err());

        table.war.campaign = "second".into();
        table.deed("bram", Deed::Begin { system: start }).unwrap();
        assert_eq!(table.war.home(), start);
        let fresh = Traveller {
            at: start,
            jumps: RULES.first_jumps,
        };
        assert_eq!(table.war.traveller("ada"), fresh);
        assert_eq!(table.holder(1), Some("ada"));
        assert_eq!(table.war.planets("ada"), 1);
        // A win in one campaign counts for a siege in the other.
        table
            .deed("ada", fight(1, ["bram", "ada"], Some(0)))
            .unwrap();
        table.war.campaign = "first".into();
        table
            .deed("ada", fight(1, ["bram", "ada"], Some(0)))
            .unwrap();
        assert_eq!(table.holder(1), Some("bram"));
        let there = Traveller { at: near, jumps: 3 };
        assert_eq!(table.war.traveller("ada"), there);
        assert_eq!(table.war.home(), home());
    }

    #[test]
    fn a_system_is_in_play_once_someone_was_there() {
        let mut table = Table::default();
        let (near, start) = (away(9_000.0), away(-9_000.0));
        table.deed("ada", Deed::Setting { setting: None }).unwrap();
        assert!(table.war.in_play.is_empty());
        table.deed("ada", Deed::Begin { system: start }).unwrap();
        assert_eq!(table.war.in_play, BTreeSet::from([start]));
        table.deed("ada", Deed::Travel { to: near }).unwrap();
        // Also with a draw, which changes nothing else.
        table.deed("ada", fight(1, ["ada", "bram"], None)).unwrap();
        assert_eq!(table.war.in_play, BTreeSet::from([start, near, home()]));
        // Leaving changes nothing, and neither does another campaign.
        table.war.campaign = "second".into();
        table.deed("ada", Deed::Begin { system: start }).unwrap();
        assert_eq!(table.war.in_play, BTreeSet::from([start, near, home()]));
    }

    #[test]
    fn a_journey_stays_once_something_happened_where_it_went() {
        let mut table = Table::default();
        let near = away(9_000.0);
        table.deed("ada", Deed::Travel { to: near }).unwrap();
        table.fight(1, ["bram", "cleo"], Some(0)).unwrap();
        let without = |entries: &[Entry]| upsets(entries, &entries[1..]);
        // Whatever happens elsewhere does not matter.
        assert!(!without(&table.entries));
        table.war.campaign = "second".into();
        table.deed("cleo", Deed::Travel { to: near }).unwrap();
        assert!(without(&table.entries));
        assert!(!upsets(&table.entries, &table.entries[..2]));
        // Bringing it back is fine.
        assert!(!upsets(&table.entries[1..], &table.entries));
    }

    #[test]
    fn whoever_holds_a_planet_shapes_it() {
        let mut table = Table::default();
        let deed = Deed::Design {
            place: at(1),
            name: " Lantern Hold ".into(),
            kind: PlanetKind::Ice,
            seed: 4012,
            radius: 1.0,
        };
        assert!(table.deed("ada", deed.clone()).is_err());
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        assert!(table.deed("bram", deed.clone()).is_err());
        let before = table.war.system(home());
        table.deed("ada", deed).unwrap();
        let after = table.war.system(home());
        assert_eq!(after.planets[0].name, "Lantern Hold");
        assert_eq!(after.planets[0].kind, PlanetKind::Ice);
        assert_eq!(after.planets[0].distance, before.planets[0].distance);
        assert_eq!(after.planets[1..], before.planets[1..]);
    }

    #[test]
    fn whoever_holds_a_system_builds_it() {
        let mut table = Table::default();
        table.war.warp = false;
        let before = table.war.system(home());
        let count = before.planets.len();
        let build = |orbits: Vec<Orbit>| Deed::Build {
            system: home(),
            name: "Reach".into(),
            orbits,
        };
        table.war = War::default();
        assert!(table.deed("ada", build(before.orbits())).is_err());
        // Ada wins every time, and Bram, who has fewer planets, is at home too.
        for planet in 1..=(count / 2 + 1) as u8 {
            table.fight(planet, ["ada", "bram"], Some(0)).unwrap();
        }
        assert!(table.deed("bram", build(before.orbits())).is_err());
        table.deed("ada", build(before.orbits())).unwrap();
        assert_eq!(table.war.system(home()).name, "Reach");
        // Two more planets than Ada can still hold most of, an even number, and a held one less.
        let mut more = before.clone();
        for _ in 0..2 {
            let mut orbits = more.orbits();
            orbits.push(more.free_orbit(home()).unwrap());
            more = more.reshaped(home(), "Reach".into(), &orbits);
            assert!(table.deed("ada", build(orbits)).is_err());
        }
        assert!(
            table
                .deed("ada", build(before.orbits()[..2].to_vec()))
                .is_err()
        );
        table
            .fight((count / 2 + 2) as u8, ["ada", "bram"], Some(0))
            .unwrap();
        table.deed("ada", build(more.orbits())).unwrap();
        assert_eq!(table.war.system(home()).planets.len(), count + 2);
        assert_eq!(table.war.holder(home()), Some("ada"));
    }

    #[test]
    fn no_name_belongs_to_two_things() {
        let mut table = Table::default();
        for planet in 1..=4 {
            table.fight(planet, ["ada", "bram"], Some(0)).unwrap();
        }
        let other = sight::nearest(&Shape::new(), DVec3::new(3_000.0, 0.0, 9_000.0)).unwrap();
        let (there, here) = (table.war.system(other), table.war.system(home()));
        let famous = &table.war.setting.landmarks;
        let famous = famous
            .iter()
            .find(|one| one.address != Some(home()))
            .unwrap();
        let taken = [&there.name, &there.planets[1].name, &famous.name];
        let mut taken: Vec<_> = taken.into_iter().map(|name| name.to_uppercase()).collect();
        taken.push(here.planets[1].name.clone());
        let design = |name: &str| Deed::Design {
            place: at(1),
            name: name.into(),
            kind: PlanetKind::Ice,
            seed: 1,
            radius: 1.0,
        };
        for name in &taken {
            assert!(table.war.checked("ada", design(name)).is_err(), "{name}");
        }
        table.deed("ada", design(&here.planets[0].name)).unwrap();
        table.deed("ada", design("Lantern Rest")).unwrap();
        let build = |name: &str| Deed::Build {
            system: home(),
            name: name.into(),
            orbits: here.orbits(),
        };
        for name in &taken[..3] {
            assert!(table.war.checked("ada", build(name)).is_err(), "{name}");
        }
        table.deed("ada", build("Ada's Light")).unwrap();
        // It is still a famous name, so nobody else gets it.
        assert!(table.war.taken("Firstlight", other));
        assert!(table.war.taken("lantern rest", other));
        assert!(!table.war.taken("Lantern Rest", home()));

        let mut setting = Setting::clone(&table.war.setting);
        setting.landmarks[1].name = "Ada's Light".into();
        let setting = Some(Box::new(setting));
        assert!(
            table
                .war
                .checked("bram", Deed::Setting { setting })
                .is_err()
        );
    }

    #[test]
    fn another_setting_leaves_touched_systems_alone() {
        let mut table = Table::default();
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        let before = table.war.system(home());
        let other = sight::nearest(&Shape::new(), DVec3::new(3_000.0, 0.0, 9_000.0)).unwrap();
        let name = table.war.system(other).name;
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let setting = Setting {
            name: "Other".into(),
            zones: vec![crate::setting::Zone {
                name: "All".into(),
                colour: "#ffffff".into(),
                outline: corners.map(|one| glam::Vec2::from(one) * 60_000.0).to_vec(),
                label: None,
                kinds: vec![],
                sound: Sound::Harsh,
            }],
            ..Setting::default()
        };
        let deed = Deed::Setting {
            setting: Some(Box::new(setting)),
        };
        table.deed("bram", deed).unwrap();
        assert_eq!(table.war.system(home()), before);
        let found = crate::names::find(&table.war.system(other).name);
        assert_eq!(found, Some((other, Sound::Harsh)));
        table.deed("ada", Deed::Setting { setting: None }).unwrap();
        assert_eq!(table.war.system(other).name, name);
    }

    #[test]
    fn entries_travel_as_json() {
        let mut table = Table::default();
        table.fight(1, ["ada", "bram"], Some(0)).unwrap();
        let last = table.entries.last().unwrap();
        let json = serde_json::to_string(last).unwrap();
        assert_eq!(&serde_json::from_str::<Entry>(&json).unwrap(), last);
    }
}
