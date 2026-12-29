//! What the replay adds to the galaxy: the land of the players, and the battle that shows.

use glam::{DVec3, Vec2, Vec3};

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
/// Seconds between two systems that light up at the end, and how many do. Never fast enough to
/// flicker.
const BETWEEN: f64 = 0.4;
const SALUTES: usize = 7;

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

/// What the moment of a battle does to the whole picture.
#[derive(Default)]
pub struct Shock {
    /// How far the view is thrown aside and up, in heights of the screen, and how much closer it is.
    pub thrown: Vec2,
    pub closer: f64,
    /// How dark the galaxy gets just before.
    pub dark: f32,
    pub flash: f32,
    /// How far the ring across the galaxy is, in widths of the map, and how hot new land still is.
    pub ring: f32,
    pub heat: f32,
}

/// From this force on, a battle is a turning point and shakes everything.
const TURNS: f32 = 0.7;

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
    /// The last picture of the war: the land of everyone lights up once more, one system after the
    /// other.
    pub finale: Vec<Battle>,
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
            finale: Vec::new(),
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
        self.finale.clear();
        if self.battle.is_none() {
            for land in &lands {
                if self.finale.iter().all(|one| one.place != land.place) {
                    let hit = self.clock + 1.2 + BETWEEN * self.finale.len() as f64;
                    self.finale.push(Battle {
                        place: land.place,
                        from: [land.place; 2],
                        colours: [self.colours[land.player % COLOURS]; 2],
                        hit,
                        force: 0.4,
                    });
                }
            }
            self.finale.truncate(SALUTES);
        }
        self.lands = lands;
    }

    /// Everything that explodes, or is about to.
    pub fn strikes(&self) -> impl Iterator<Item = &Battle> {
        self.battle.iter().chain(&self.finale)
    }

    pub fn shock(&self) -> Shock {
        let Some(battle) = &self.battle else {
            return Shock::default();
        };
        let age = (self.clock - battle.hit) as f32;
        let force = battle.force;
        let turns = force > TURNS;
        if age < 0.0 {
            // The view leans in, and the galaxy holds its breath.
            let near = (1.0 + age / 0.7).clamp(0.0, 1.0);
            return Shock {
                closer: f64::from(0.13 * force * near * near),
                dark: if turns { 0.75 * near } else { 0.0 },
                ..Shock::default()
            };
        }
        let shakes = 0.03 * force * force * (-age * 4.2).exp();
        let swing = |fast: f32, slow: f32| (age * fast).sin() * 0.65 + (age * slow).sin() * 0.35;
        Shock {
            thrown: Vec2::new(swing(83.0, 47.0), swing(71.0, 101.0)) * shakes,
            closer: f64::from(0.13 * force * (-age * 1.5).exp()),
            dark: if turns {
                0.75 * (-age * 5.0).exp()
            } else {
                0.0
            },
            flash: if turns {
                0.34 * force * (-age * 6.0).exp()
            } else {
                0.0
            },
            ring: age * 0.5,
            heat: force * (-age * 0.9).exp(),
        }
    }

    /// How brightly all land glows at the end.
    pub fn pulse(&self) -> f32 {
        let last = self.finale.last().map_or(f64::MAX, |one| one.hit);
        let age = (self.clock - last) as f32;
        if age < 0.0 {
            0.0
        } else {
            (-age * 0.8).exp() * (age * 5.0).min(1.0)
        }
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
        self.strikes().any(|one| self.clock < one.hit + AFTER)
    }

    /// How far the new colours have come, in widths of the map.
    pub fn wave(&self) -> f32 {
        let hit = self.battle.as_ref().map_or(f64::MIN, |one| one.hit);
        let age = (self.clock - hit).clamp(0.0, 3.0);
        (0.05 * age + 0.05 * age * age + 0.02 * age.powi(4)) as f32
    }
}
