//! The planets of a system as the replay shows them: close together and large around their star, so
//! that all of them can be seen while the view is at one.

use std::f32::consts::{PI, TAU};

use glam::{DVec3, Vec2};
use shared::PlanetKind;

use crate::{
    address::Address,
    camera::{Camera, Screen, View},
    planets::StarSystem,
    stars::position,
};

/// The first orbit and the room between two, in light years.
const FIRST: f64 = 0.36;
const NEXT: f64 = 0.25;
/// How large a planet with the usual radius is.
const SIZE: f64 = 0.066;
/// How high the view is above the planets.
const PITCH: f32 = 0.32;

#[derive(Debug, Clone, PartialEq)]
pub struct World {
    /// From the star.
    pub offset: DVec3,
    pub radius: f64,
    /// The place of its kind in `PlanetKind::ALL`.
    pub kind: usize,
    pub seed: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Orrery {
    pub address: Address,
    pub star: DVec3,
    pub worlds: Vec<World>,
}

/// A system for `Orrery::read`, such as `DBBJ-009P-P00E|0,17,1,90;…`, with the kind, the seed, the
/// radius and the angle of each planet.
pub fn write(address: Address, system: &StarSystem) -> String {
    let mut order: Vec<_> = system.planets.iter().map(|one| one.distance).collect();
    order.sort_unstable_by(f32::total_cmp);
    let planets = system.planets.iter().map(|one| {
        let kind = PlanetKind::ALL.iter().position(|kind| *kind == one.kind);
        let rank = order.iter().position(|distance| *distance == one.distance);
        let (kind, rank) = (kind.unwrap_or_default(), rank.unwrap_or_default());
        format!(
            "{kind},{},{},{},{rank}",
            one.seed % 1000,
            one.radius,
            one.angle
        )
    });
    format!("{address}|{}", planets.collect::<Vec<_>>().join(";"))
}

impl Orrery {
    pub fn read(text: &str) -> Option<Self> {
        let (address, planets) = text.split_once('|')?;
        let address: Address = address.parse().ok()?;
        let worlds = planets.split(';').map(|one| {
            let mut numbers = one.split(',').map(|number| number.parse::<f64>().ok());
            let mut next = || numbers.next().flatten();
            let (kind, seed, radius, angle, rank) = (next()?, next()?, next()?, next()?, next()?);
            let (sin, cos) = angle.to_radians().sin_cos();
            Some(World {
                offset: DVec3::new(sin, 0.0, cos) * (FIRST + NEXT * rank),
                radius: SIZE * radius,
                kind: kind as usize,
                seed: seed as u32,
            })
        });
        Some(Self {
            address,
            star: position(address),
            worlds: worlds.collect::<Option<_>>()?,
        })
    }

    pub fn world(&self, planet: u8) -> Option<&World> {
        self.worlds.get(usize::from(planet).checked_sub(1)?)
    }

    /// A view of one planet that is this large on the screen, from outside, so that the star and
    /// the other planets are behind it. None of them is in the way.
    pub fn close(&self, planet: u8, size: f32, before: &View, screen: Screen) -> Option<View> {
        let world = self.world(planet)?;
        let scale = f64::from(Camera::new(before, screen).scale());
        let distance = world.radius * scale / f64::from(size);
        let outside = (world.offset.x as f32).atan2(world.offset.z as f32);
        let view = |turn: f32| View {
            focus: self.star + world.offset,
            distance,
            yaw: outside + turn,
            pitch: PITCH,
        };
        let turns = (1..=20).map(|step| {
            let side = if step % 2 == 0 { 1.0 } else { -1.0 };
            side * (0.35 + 0.07 * step as f32)
        });
        let cost = |view: &View| {
            let camera = Camera::new(view, screen);
            let hidden = self.worlds.iter().filter(|one| *one != world);
            let hidden = hidden.map(|one| {
                let offset = (self.star + one.offset - camera.eye).as_vec3();
                let ahead = f64::from(offset.dot(camera.ahead));
                // What is behind the planet can be anywhere.
                if ahead > distance || ahead < -one.radius {
                    return 0.0;
                }
                let aside = f64::from(offset.reject_from(camera.ahead).length());
                (3.0 * (one.radius + world.radius) - aside).max(0.0) * 100.0
            });
            let turn = (view.yaw - before.yaw + PI).rem_euclid(TAU) - PI;
            hidden.sum::<f64>() + f64::from(turn.abs()) * 0.1
        };
        turns
            .map(view)
            .min_by(|one, other| cost(one).total_cmp(&cost(other)))
    }

    /// A view of all planets from above.
    pub fn whole(&self, before: &View, screen: Screen) -> View {
        let [top, right, bottom, left] = screen.covered;
        let free = screen.size - Vec2::new(left + right, top + bottom);
        let pitch = 0.8_f32;
        let scale = f64::from(Camera::new(before, screen).scale());
        let far = |one: &World| one.offset.length() + one.radius * 2.0;
        let reach = self.worlds.iter().map(far).fold(FIRST, f64::max);
        // The front is closer to the eye, and looks larger.
        let half = f64::from((free.x / 2.0).min(free.y / 2.0 / pitch.sin()).max(40.0));
        View {
            focus: self.star,
            distance: reach * (scale / half + 0.7),
            yaw: before.yaw,
            pitch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::RULES;

    const SCREENS: [Screen; 2] = [
        Screen {
            size: Vec2::new(412.0, 850.0),
            covered: [120.0, 30.0, 220.0, 0.0],
        },
        Screen {
            size: Vec2::new(1440.0, 900.0),
            covered: [130.0, 90.0, 170.0, 30.0],
        },
    ];

    #[test]
    fn every_planet_can_be_seen_from_close_and_from_above() {
        let home: Address = RULES.home.parse().unwrap();
        let before = View {
            focus: DVec3::ZERO,
            distance: 9_000.0,
            yaw: 1.0,
            pitch: 0.9,
        };
        for index in 0..40 {
            let address = Address { index, ..home };
            let system = StarSystem::at(address);
            let orrery = Orrery::read(&write(address, &system)).unwrap();
            assert_eq!(orrery.worlds.len(), system.planets.len());
            for (one, others) in (1..).zip(&orrery.worlds) {
                let apart = |other: &&World| *other != others;
                let mut rest = orrery.worlds.iter().filter(apart);
                assert!(rest.all(|other| {
                    other.offset.distance(others.offset) > other.radius + others.radius
                }));
                for screen in SCREENS {
                    let view = orrery.close(one, 100.0, &before, screen).unwrap();
                    let camera = Camera::new(&view, screen);
                    let spot = |world: &World| {
                        let offset = (orrery.star + world.offset - camera.eye).as_vec3();
                        (camera.place(offset), offset.dot(camera.ahead))
                    };
                    let (middle, depth) = spot(others);
                    assert!(middle.unwrap().distance(screen.middle()) < 0.5);
                    // Nothing covers it.
                    for other in orrery.worlds.iter().filter(apart) {
                        let (place, near) = spot(other);
                        let Some(place) = place.filter(|_| near < depth) else {
                            continue;
                        };
                        let size = other.radius as f32 * camera.scale() / near;
                        let away = place.distance(screen.middle());
                        assert!(away > 60.0 + size, "{index} {one}: {away} {size}");
                    }
                }
            }
            for screen in SCREENS {
                let camera = Camera::new(&orrery.whole(&before, screen), screen);
                let [top, right, bottom, left] = screen.covered;
                for world in &orrery.worlds {
                    let offset = (orrery.star + world.offset - camera.eye).as_vec3();
                    let place = camera.place(offset).unwrap();
                    assert!(place.cmpge(Vec2::new(left, top)).all(), "{place}");
                    let high = screen.size - Vec2::new(right, bottom);
                    assert!(place.cmple(high).all(), "{place} {high}");
                }
            }
        }
        assert!(Orrery::read("nothing").is_none() && Orrery::read("|").is_none());
    }
}
