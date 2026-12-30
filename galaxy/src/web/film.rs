//! What the replay adds to the galaxy: the planets of the systems that were fought over, who holds
//! them, and the battle that shows.

use glam::{DVec3, Vec2, Vec3, Vec4};

use crate::{
    camera::{Screen, View},
    kind::{self, Kind},
    orrery::Orrery,
    place::Place,
    setting::colour,
    shape::Shape,
    stars::find,
};

/// Colours that players can have. More players share them.
const COLOURS: usize = 8;
/// How large the planet of a battle is on the screen, compared to its smaller side, and that of a
/// turning point.
const LARGE: [f32; 2] = [0.17, 0.215];
/// From this close to a system on, in light years, its planets show.
const NEAR: f64 = 150.0;
/// Seconds that a planet takes to get the colour of its new holder.
const CAPTURE: f32 = 0.9;
/// Seconds before a battle at which the view is there.
pub const ARRIVES: f64 = 0.3;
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
}

/// From this force on, a battle is a turning point and shakes everything.
const TURNS: f32 = 0.7;

/// Who holds a planet, as a number of a player.
type Holder = Option<usize>;

/// The game that shows: its planet, both sides, and who held the planet before.
pub struct Game {
    pub place: Place,
    pub sides: [usize; 2],
    pub before: Holder,
    pub force: f32,
}

/// A planet as it shows now.
pub struct Shown {
    pub place: DVec3,
    pub radius: f64,
    pub kind: usize,
    pub seed: u32,
    /// The colours of who held it and who holds it, with nothing for nobody.
    pub was: Vec4,
    pub now: Vec4,
    /// How far the new colour is, and seconds since the battle, which are negative before.
    pub taken: Vec2,
}

pub struct Film {
    pub systems: Vec<Orrery>,
    /// The light of the star of each of them.
    lights: Vec<Vec3>,
    held: Vec<Vec<Holder>>,
    colours: [Vec3; COLOURS],
    game: Option<Game>,
    pub battle: Option<Battle>,
    /// The last picture of the war: whatever anyone holds lights up once more, one after the other.
    pub finale: Vec<Battle>,
    pub clock: f64,
}

impl Film {
    /// For the systems that were fought over, as `orrery::write` has them, with a colour for each
    /// player, both with spaces in between. Nothing without a system.
    pub fn new(shape: &Shape, systems: &str, colours: &str) -> Option<Self> {
        let systems: Vec<Orrery> = systems.split(' ').filter_map(Orrery::read).collect();
        let mut list = [Vec3::ONE; COLOURS];
        for (one, text) in list.iter_mut().zip(colours.split(' ')) {
            *one = Vec3::from_array(colour(text)?.map(|part| f32::from(part) / 255.0));
        }
        let light = |one: &Orrery| {
            let star = find(shape, one.address)?;
            let heat = Kind::of(one.address.cell.level(), star).heat;
            Some(Vec3::from_array(kind::colour(heat)))
        };
        let lights = systems.iter().map(|one| light(one).unwrap_or(Vec3::ONE));
        let lights = lights.collect();
        let held = systems
            .iter()
            .map(|one| vec![None; one.worlds.len()])
            .collect();
        (!systems.is_empty()).then(|| Self {
            held,
            lights,
            systems,
            colours: list,
            game: None,
            battle: None,
            finale: Vec::new(),
            clock: 0.0,
        })
    }

    /// Goes on with who holds what now, as a list of planets with the numbers of their holders,
    /// such as `DBBJ-009P-P00E.1=0`, and with the game that led to it.
    pub fn go(&mut self, held: &str, game: Option<Game>) {
        self.held.iter_mut().for_each(|one| one.fill(None));
        for one in held.split(' ') {
            let Some((place, player)) = one.split_once('=') else {
                continue;
            };
            let (Ok(place), Ok(player)) = (place.parse::<Place>(), player.parse()) else {
                continue;
            };
            let planet = usize::from(place.planet.unwrap_or_default()).wrapping_sub(1);
            let system = self
                .systems
                .iter()
                .position(|one| one.address == place.system);
            if let Some(holder) = system.and_then(|system| self.held[system].get_mut(planet)) {
                *holder = Some(player);
            }
        }
        self.game = game;
        self.battle = None;
        self.finale.clear();
    }

    /// Starts the battle, in which both sides meet after `wait` seconds. Returns the view to be at
    /// by then, or nothing if everything shows.
    pub fn shoot(&mut self, wait: f64, before: &View, screen: Screen) -> Option<View> {
        let Some(game) = &self.game else {
            self.salute();
            return None;
        };
        let mut systems = self.systems.iter();
        let system = systems.find(|one| one.address == game.place.system)?;
        let planet = game.place.planet?;
        let world = system.world(planet)?;
        let size = screen.size.min_element() * LARGE[usize::from(game.force > TURNS)];
        let view = system.close(planet, size, before, screen)?;
        let (sin, cos) = view.yaw.sin_cos();
        let (right, back) = (Vec3::new(cos, 0.0, -sin), Vec3::new(sin, 0.0, cos));
        let place = system.star + world.offset;
        // Both fleets come from out of sight, one from each side.
        let from = |side: f32| {
            let away = right * side * 1.5 - back * 0.5 + Vec3::Y * 0.25;
            place + away.as_dvec3() * view.distance
        };
        self.battle = Some(Battle {
            // In the middle of what shows of the planet.
            place: place
                + (back * view.pitch.cos() + Vec3::Y * view.pitch.sin()).as_dvec3() * world.radius,
            from: [from(-1.0), from(1.0)],
            colours: game.sides.map(|side| self.colours[side % COLOURS]),
            hit: self.clock + wait,
            force: game.force,
        });
        Some(view)
    }

    /// Whether the whole war shows, before the first game and after the last.
    pub fn shows_all(&self) -> bool {
        self.game.is_none()
    }

    fn salute(&mut self) {
        let alone = self.systems.len() == 1;
        for (system, held) in self.systems.iter().zip(&self.held) {
            for (world, holder) in system.worlds.iter().zip(held) {
                let Some(holder) = holder else { continue };
                let place = system.star + if alone { world.offset } else { DVec3::ZERO };
                if self.finale.iter().any(|one| one.place == place) {
                    continue;
                }
                self.finale.push(Battle {
                    place,
                    from: [place; 2],
                    colours: [self.colours[holder % COLOURS]; 2],
                    hit: self.clock + 1.4 + BETWEEN * self.finale.len() as f64,
                    force: if alone { 0.25 } else { 0.4 },
                });
            }
        }
        self.finale.truncate(SALUTES);
    }

    /// Whether the view is so close to a system that its planets show, and names are in the way.
    pub fn near(&self, eye: DVec3) -> Option<&Orrery> {
        let mut systems = self.systems.iter();
        systems.find(|one| one.star.distance(eye) < NEAR)
    }

    pub fn light(&self, system: &Orrery) -> Vec3 {
        let mut all = self.systems.iter().zip(&self.lights);
        all.find(|(one, _)| *one == system)
            .map_or(Vec3::ONE, |(_, light)| *light)
    }

    /// How bright the galaxy is, so that whatever happens stands out.
    pub fn dim(&self, eye: DVec3) -> f32 {
        let close = self.near(eye);
        let close = close.map_or(0.0, |one| 1.0 - one.star.distance(eye) / NEAR) as f32;
        0.5 * (1.0 - self.shock().dark) * (1.0 - 0.55 * close)
    }

    /// The planets of a system, in their order.
    pub fn worlds<'a>(&'a self, system: &'a Orrery) -> impl Iterator<Item = Shown> + 'a {
        let place = self.systems.iter().position(|one| one == system);
        let held = &self.held[place.unwrap_or_default()];
        let game = self.game.as_ref();
        let game = game.filter(|one| one.place.system == system.address);
        let colour = |holder: Holder| {
            holder.map_or(Vec4::ZERO, |one| self.colours[one % COLOURS].extend(1.0))
        };
        (1..)
            .zip(system.worlds.iter().zip(held))
            .map(move |(number, (world, holder))| {
                let game = game.filter(|one| one.place.planet == Some(number));
                let age = self
                    .battle
                    .as_ref()
                    .map(|one| (self.clock - one.hit) as f32);
                let since = game.and(age).unwrap_or(-1.0);
                let changes = game.filter(|one| one.before != *holder);
                let cover = match changes {
                    Some(_) => (since / CAPTURE).clamp(0.0, 1.0) * 1.7 - 0.15,
                    None => 9.0,
                };
                Shown {
                    place: system.star + world.offset,
                    radius: world.radius,
                    kind: world.kind,
                    seed: world.seed,
                    was: colour(changes.map_or(*holder, |one| one.before)),
                    now: colour(*holder),
                    taken: Vec2::new(cover, since),
                }
            })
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
        }
    }

    /// Shows the end of what goes on at once.
    pub fn skip(&mut self) {
        self.clock += AFTER * 3.0;
    }

    /// Whether something still moves.
    pub fn is_busy(&self) -> bool {
        self.strikes().any(|one| self.clock < one.hit + AFTER)
    }
}
