//! The war over a planet: two fleets that bombard it.

use glam::{Mat3, Vec3};

use crate::{
    camera::{Camera, side},
    hull::Class,
    map::START,
    scene::Body,
};

/// A planet that two sides fight over, with the colours and the kind of ships
/// of both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct War {
    /// Its place in the list of planets.
    pub planet: usize,
    pub colours: [Vec3; 2],
    pub classes: [Class; 2],
}

/// Which of the two fleets a ship belongs to, its angle around the planet, and its height, distance
/// and length, in sizes of the planet.
type Berth = (usize, f32, f32, f32, f32);

/// How many ships there are over a planet.
pub const SHIPS: usize = 6;
const BERTHS: [Berth; SHIPS] = [
    (0, 1.08, -0.42, 1.3, 0.62),
    (0, 0.72, -0.2, 1.34, 0.22),
    (0, 1.42, -0.66, 1.2, 0.2),
    (1, 2.2, 0.62, 1.22, 0.4),
    (1, 2.55, 0.42, 1.3, 0.17),
    (1, 1.85, 0.8, 1.16, 0.16),
];
/// Longer ships than this also fire shells.
const GREAT: f32 = 0.3;
/// The fleets move back and forth around the planet: how far, in radians, and how fast.
const SWAY: f32 = 0.25;
const SWAY_SPEED: f32 = 0.014;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ship {
    pub planet: usize,
    /// Its place among the ships over that planet.
    pub berth: usize,
    pub class: Class,
    pub position: Vec3,
    pub length: f32,
    /// The directions of its bow, its masts and its right side.
    pub turn: Mat3,
    pub colour: Vec3,
}

impl Ship {
    pub fn ahead(&self) -> Vec3 {
        self.turn.x_axis
    }
}

/// The ships over a planet, with their bows turned down towards it.
pub fn ships(war: &War, body: &Body, time: f32) -> impl Iterator<Item = Ship> {
    let (sin, cos) = side(body.position).sin_cos();
    let (right, back) = (Vec3::new(cos, 0.0, -sin), Vec3::new(sin, 0.0, cos));
    let War {
        planet,
        colours,
        classes,
    } = *war;
    let (middle, radius) = (body.position, body.radius);
    let sway = SWAY * ((time - START) * SWAY_SPEED).sin();
    BERTHS
        .into_iter()
        .enumerate()
        .map(move |(berth, (fleet, angle, height, distance, length))| {
            // The fleets go around in opposite directions.
            let way = if fleet == 0 { 1.0 } else { -1.0 };
            let (sin, cos) = (angle + sway * way).sin_cos();
            let out = right * cos + back * sin;
            let position = middle + (out * distance + Vec3::Y * height) * radius;
            let down = (middle - position).normalize();
            let ahead = ((back * cos - right * sin) * way + down * 0.42).normalize();
            let beam = ahead.cross((Vec3::Y + out * 0.28).normalize()).normalize();
            Ship {
                planet,
                berth,
                class: classes[fleet],
                position,
                length: length * radius,
                turn: Mat3::from_cols(ahead, beam.cross(ahead), beam),
                colour: colours[fleet],
            }
        })
}

/// A beam, or a shell with its trail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub from: Vec3,
    pub to: Vec3,
    pub colour: Vec3,
    pub power: f32,
    /// In CSS pixels.
    pub width: f32,
    /// Whether it fades towards its start.
    pub shell: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// Light around a point.
    Flash {
        middle: Vec3,
        reach: f32,
        colour: Vec3,
        power: f32,
    },
    /// A blast on the ground and the embers that it leaves, on a square from its middle to `one`
    /// and `two`.
    Strike {
        middle: Vec3,
        one: Vec3,
        two: Vec3,
        /// In seconds.
        age: f32,
        seed: f32,
    },
}

#[derive(Debug, Default)]
pub struct Bombardment {
    pub shots: Vec<Shot>,
    pub hits: Vec<Hit>,
}

/// Seconds from the start of a ship's turn until its beam ends, and until its embers are cold.
const BEAM: f32 = 0.85;
const COLD: f32 = 4.4;
/// Seconds that a shell flies.
const SHELL: f32 = 0.95;

/// What is in the air and what still glows on the ground. In turn, every ship burns the ground with
/// a beam from its bow, and the great ones follow it with a salvo of shells. `far` is how much of the
/// view is about the whole system, where thinner beams look right.
pub fn bombard(
    ships: &[Ship],
    bodies: &[Body],
    camera: &Camera,
    time: f32,
    far: f32,
) -> Bombardment {
    let mut all = Bombardment::default();
    for (index, ship) in (0_u8..).zip(ships) {
        let body = &bodies[ship.planet];
        let (middle, radius) = (body.position, body.radius);
        let great = ship.length / radius > GREAT;
        let every = if great { 6.5 } else { 4.6 };
        let beat = (time + f32::from(index) * 1.73) / every;
        let (turn, since) = (beat.floor(), beat.fract() * every);
        let from = (ship.position - middle) / radius;
        let eye = camera.position - middle;
        let hidden = radius / eye.length();
        let towards_eye = eye.normalize();
        let chance = |salt: u32| random([turn as u32, u32::from(index), salt]) - 0.5;
        // A direction from the planet to a place that both the ship and the player can see.
        let aim = |shot: u32, spread: f32| {
            let slip = Vec3::from([0, 1, 2].map(|axis| chance(shot * 3 + axis))) * spread;
            let mut place = (from.normalize() + towards_eye * 0.55 + slip).normalize();
            for _ in 0..6 {
                if place.dot(from) >= 1.06 {
                    break;
                }
                place = (place + from.normalize() * 0.35).normalize();
            }
            let seen = place.dot(towards_eye) > hidden + 0.06 && place.dot(from) > 1.03;
            seen.then_some(place)
        };
        let strike = |place: Vec3, age: f32, reach: f32, seed: f32| {
            let one = place.cross(Vec3::new(0.3, 0.9, 0.2)).normalize();
            Hit::Strike {
                middle: middle + place * 1.003 * radius,
                one: one * reach * radius,
                two: place.cross(one) * reach * radius,
                age,
                seed,
            }
        };

        let Some(target) = aim(0, 0.9) else {
            continue;
        };
        // Keeps the seeds small enough for the noise in the shader.
        let seed = turn % 512.0 + f32::from(index);
        let thin = 3.4 - 2.2 * far;
        if since < BEAM {
            let ending = 1.0 - (since - 0.55).max(0.0) / 0.3;
            let power = (since * 14.0).min(1.0) * ending * (0.88 + 0.12 * (time * 60.0).sin());
            let bow = ship.position + ship.ahead() * 0.52 * ship.length;
            all.shots.push(Shot {
                from: bow,
                to: middle + target * radius,
                colour: ship.colour,
                power,
                width: thin * if great { 1.5 } else { 1.0 },
                shell: false,
            });
            all.hits.push(Hit::Flash {
                middle: bow,
                reach: ship.length * 0.13,
                colour: ship.colour,
                power: power * 0.6,
            });
            all.hits.push(Hit::Flash {
                middle: middle + target * 1.004 * radius,
                reach: radius * if great { 0.16 } else { 0.1 },
                colour: Vec3::new(1.0, 0.62, 0.3),
                power: power * 0.8,
            });
        }
        if since > 0.08 && since < COLD {
            let reach = if great { 0.2 } else { 0.12 };
            all.hits.push(strike(target, since - 0.08, reach, seed));
        }
        if !great {
            continue;
        }
        for shell in 1..6_u8 {
            let number = f32::from(shell);
            let share = (since - 1.5 - number * 0.17) / SHELL;
            if !(0.0..=3.6).contains(&share) {
                continue;
            }
            let Some(place) = aim(u32::from(shell), 1.15) else {
                continue;
            };
            if share >= 1.0 {
                let age = (share - 1.0) * SHELL;
                all.hits
                    .push(strike(place, age, 0.065, seed + number * 5.0));
                continue;
            }
            let along = ship.ahead() * (0.16 - number * 0.07);
            let gun = ship.position + (along - from * 0.05) * ship.length;
            let path = middle + place * radius - gun;
            all.shots.push(Shot {
                from: gun + path * (share - 0.09).max(0.0),
                to: gun + path * share,
                colour: Vec3::new(1.0, 0.6, 0.25),
                power: 0.95,
                width: thin * 0.8,
                shell: true,
            });
        }
    }
    all
}

/// From 0 to 1, and always the same for the same numbers.
fn random(numbers: [u32; 3]) -> f32 {
    let mixed = numbers.into_iter().fold(0x9e37_79b9_u32, |hash, number| {
        let hash = (hash ^ number).wrapping_mul(0x7feb_352d);
        (hash ^ (hash >> 15)).wrapping_mul(0x846c_a68b)
    });
    ((mixed ^ (mixed >> 16)) >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::{Insets, Screen, close_up},
        scene::tests::sample,
    };
    use glam::Vec2;

    const WAR: War = War {
        planet: 5,
        colours: [Vec3::X, Vec3::Z],
        classes: [Class::Cathedral, Class::Living],
    };

    #[test]
    fn ships_stay_outside_the_planet_and_face_it() {
        let bodies = sample();
        let body = &bodies[WAR.planet];
        for time in [0.0, 600.0] {
            for ship in ships(&WAR, body, time) {
                let offset = ship.position - body.position;
                assert!(offset.length() - ship.length / 2.0 > body.radius);
                assert!(ship.ahead().dot(offset) < 0.0);
                assert!((ship.turn.determinant() - 1.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn shots_reach_the_side_of_the_planet_that_can_be_seen() {
        let bodies = sample();
        let body = &bodies[WAR.planet];
        let screen = Screen {
            size: Vec2::new(400.0, 800.0),
            insets: Insets::default(),
        };
        let camera = Camera::new(&close_up(body, true, &screen), &screen);
        let (mut beams, mut shells, mut strikes) = (0, 0, 0);
        for tick in 0..400_u16 {
            let time = f32::from(tick) * 0.1;
            let ships: Vec<_> = ships(&WAR, body, time).collect();
            let Bombardment { shots, hits } = bombard(&ships, &bodies, &camera, time, 0.0);
            for shot in shots {
                assert!(shot.to.distance(body.position) > body.radius * 0.99);
                *(if shot.shell { &mut shells } else { &mut beams }) += 1;
            }
            for hit in hits {
                let Hit::Strike { middle, .. } = hit else {
                    continue;
                };
                let up = (middle - body.position).normalize();
                assert!(up.dot(camera.position - middle) > 0.0);
                strikes += 1;
            }
        }
        assert!(beams > 50 && shells > 50 && strikes > 200);
    }

    #[test]
    fn random_numbers_cover_the_whole_range() {
        let all: Vec<_> = (0..1000).map(|number| random([number, 1, 2])).collect();
        assert!(all.iter().all(|one| (0.0..1.0).contains(one)));
        let average = all.iter().sum::<f32>() / 1000.0;
        assert!((average - 0.5).abs() < 0.05, "{average}");
    }
}
