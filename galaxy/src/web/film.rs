//! What the replay adds to the galaxy: the land of the players, and the battle that shows.

use glam::{DVec3, Vec3};

use crate::{
    address::Address,
    front::{COLOURS, Ground, Land},
    place::Place,
    setting::colour,
    stars::position,
};

/// Seconds that the ships of both sides fly, and until nothing of a battle moves any more.
pub const APPROACH: f64 = 0.9;
const AFTER: f64 = 3.4;

/// Two sides who meet at a system.
pub struct Battle {
    pub place: DVec3,
    /// Where each side comes from, the winner first, and their colours.
    pub from: [DVec3; 2],
    pub colours: [Vec3; 2],
    /// When they meet, on the clock of the film.
    pub hit: f64,
    /// How much it matters, up to 1.
    pub force: f32,
}

pub struct Film {
    pub systems: Vec<Address>,
    pub ground: Ground,
    places: Vec<DVec3>,
    colours: [Vec3; COLOURS],
    lands: Vec<Land>,
    /// The pictures of the land before and after the battle, until the renderer has taken them,
    /// which has to wait for its programs the first time.
    pub was: Vec<u8>,
    pub now: Vec<u8>,
    pub fresh: bool,
    pub battle: Option<Battle>,
    pub clock: f64,
    /// Where the view is, to leave it alone while that stays the same.
    pub shot: Option<Option<Address>>,
}

impl Film {
    /// For the systems that were fought over, with a colour for each player. Nothing if they are
    /// not at least two.
    pub fn new(systems: &str, colours: &str) -> Option<Self> {
        let systems: Vec<Address> = systems
            .split(' ')
            .filter_map(|one| one.parse().ok())
            .collect();
        let places: Vec<_> = systems.iter().map(|one| position(*one)).collect();
        let ground = Ground::around(&places)?;
        let mut list = [Vec3::ONE; COLOURS];
        for (one, text) in list.iter_mut().zip(colours.split(' ')) {
            *one = Vec3::from_array(colour(text)?.map(|part| f32::from(part) / 255.0));
        }
        let empty = ground.paint(&[], &places, &list);
        Some(Self {
            systems,
            ground,
            places,
            colours: list,
            lands: Vec::new(),
            was: empty.clone(),
            now: empty,
            fresh: true,
            battle: None,
            clock: 0.0,
            shot: None,
        })
    }

    /// Goes on with who holds what now, as a list of planets with the numbers of their holders,
    /// such as `DBBJ-009P-P00E.1=0`, and of whole systems, such as `DBBJ-009P-P00E=0`, and with the battle that led to it: its system, and the
    /// numbers of the winner and the other side.
    pub fn go(&mut self, held: &str, battle: Option<(Address, [usize; 2], f32)>, wait: f64) {
        let mut lands: Vec<Land> = Vec::new();
        for one in held.split(' ') {
            let Some((place, player)) = one.split_once('=') else {
                continue;
            };
            let (Ok(place), Ok(player)) = (place.parse::<Place>(), player.parse()) else {
                continue;
            };
            // The system itself stands for all of it.
            let (whole, count) = (place.planet.is_none(), f32::from(place.planet.is_some()));
            let place = position(place.system);
            let same = |land: &&mut Land| land.place == place && land.player == player;
            match lands.iter_mut().find(same) {
                Some(land) => {
                    (land.whole, land.planets) = (land.whole || whole, land.planets + count)
                }
                None => lands.push(Land {
                    place,
                    player,
                    planets: count,
                    whole,
                }),
            }
        }
        let now = self.ground.paint(&lands, &self.places, &self.colours);
        self.was = std::mem::replace(&mut self.now, now);
        self.fresh = true;
        self.battle = battle.map(|(system, sides, force)| {
            let place = position(system);
            Battle {
                place,
                from: sides.map(|side| self.base(side, place)),
                colours: sides.map(|side| self.colours[side % COLOURS]),
                hit: self.clock + wait,
                force,
            }
        });
        self.lands = lands;
    }

    /// Where a player comes from to fight at a place: the closest land that they held until then,
    /// or somewhere out in the dark.
    fn base(&self, player: usize, place: DVec3) -> DVec3 {
        let own = self.lands.iter().filter(|land| land.player == player);
        let own = own.filter(|land| land.place != place);
        let away = |land: &&Land| land.place.distance_squared(place);
        let closest = own.min_by(|one, other| away(one).total_cmp(&away(other)));
        closest.map_or_else(
            || {
                let turn = player as f64 * 2.4 + place.x;
                place + DVec3::new(turn.cos(), 0.0, turn.sin()) * self.ground.reach * 9.0
            },
            |land| land.place,
        )
    }

    /// Shows the end of what goes on at once.
    pub fn skip(&mut self) {
        self.clock += AFTER * 3.0;
    }

    /// Whether something still moves.
    pub fn is_busy(&self) -> bool {
        self.battle
            .as_ref()
            .is_some_and(|one| self.clock < one.hit + AFTER)
    }

    /// How far the new colours have come, in widths of the map.
    pub fn wave(&self) -> f32 {
        let hit = self.battle.as_ref().map_or(f64::MIN, |one| one.hit);
        let age = (self.clock - hit).clamp(0.0, 3.0);
        (0.05 * age + 0.05 * age * age + 0.02 * age.powi(4)) as f32
    }
}
