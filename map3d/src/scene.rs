//! What is in the sky: the star, its planets, and the stars far away.

use std::f32::consts::TAU;

use glam::{Mat3, Vec3};
use shared::{CampaignMap, Planet};

use crate::look::{Look, Ring, ground};

/// The star in the middle.
pub const SUN: f32 = 1.5;
/// How far outside the furthest orbit the dial lies.
const DIAL: f32 = 2.3;

/// Radians per second at which planets turn, and how much faster their clouds do.
const TURN: f32 = 0.022;
const CLOUD_TURN: f32 = 1.16;

/// A planet in its place.
pub struct Body {
    pub planet: Planet,
    pub position: Vec3,
    pub radius: f32,
    pub look: &'static Look,
    pub ground: f32,
    /// The orbit goes from `position` through here, a quarter of the way around.
    pub quarter: Vec3,
}

impl Body {
    pub fn new(planet: Planet) -> Self {
        let position = Vec3::new(planet.x, planet.y, planet.z);
        let out = position.normalize_or(Vec3::X);
        let across = Vec3::Y.cross(out).normalize_or(Vec3::Z);
        Self {
            position,
            radius: planet.radius,
            look: Look::of(&planet),
            ground: ground(&planet),
            quarter: across * position.length(),
            planet,
        }
    }

    /// How the ground and the clouds are turned.
    pub fn turns(&self, time: f32) -> [Mat3; 2] {
        let angle = time * TURN + self.ground;
        let lean = Mat3::from_rotation_z(self.look.axis.to_radians());
        [angle, angle * CLOUD_TURN].map(|angle| lean * Mat3::from_rotation_y(angle))
    }

    /// How much room it takes, with its ring, compared to its radius.
    pub fn reach(&self) -> f32 {
        match self.look.ring {
            Some(Ring::Ice) => 1.9,
            Some(Ring::Iron) => 1.5,
            None => 1.0,
        }
    }
}

/// The planets of one system. A `system` that does not exist has none.
pub fn bodies(map: CampaignMap, system: usize) -> Vec<Body> {
    let Some(system) = map.systems.get(system) else {
        return Vec::new();
    };
    map.planets
        .into_iter()
        .filter(|planet| planet.system_id == system.id)
        .map(Body::new)
        .collect()
}

/// Radius of the dial around the system.
pub fn rim(bodies: &[Body]) -> f32 {
    let furthest = bodies.iter().map(|body| body.position.length());
    furthest.fold(SUN * 3.0, f32::max) + DIAL
}

/// Across the rift, which the stars crowd around. The same as in rift.frag.
const RIFT: Vec3 = Vec3::new(0.21, -0.81, 0.546);
const STAR_COUNT: usize = 5200;

/// Direction, brightness and colour of each star. Always the same ones.
pub fn stars() -> Vec<[f32; 7]> {
    let mut seed = 7_u64;
    let mut chance = || {
        seed = seed * 16_807 % 2_147_483_647;
        (seed as f64 / 2_147_483_647.0) as f32
    };
    let pole = RIFT.normalize();
    let mut stars = Vec::with_capacity(STAR_COUNT);
    while stars.len() < STAR_COUNT {
        let y = chance() * 2.0 - 1.0;
        let (sin, cos) = (chance() * TAU).sin_cos();
        let flat = (1.0 - y * y).sqrt();
        let direction = Vec3::new(flat * cos, y, flat * sin);
        let away = direction.dot(pole);
        if chance() > 0.3 + 0.7 * (-away * away * 9.0).exp() {
            continue;
        }
        // Most are faint.
        let light = (0.018 / (chance() + 0.012)).min(1.0);
        let heat = chance();
        let [r, g, b] = if heat < 0.2 {
            [1.0, 0.8, 0.62]
        } else if heat < 0.6 {
            [1.0, 0.96, 0.9]
        } else {
            [0.78, 0.87, 1.0]
        };
        stars.push([direction.x, direction.y, direction.z, light, r, g, b]);
    }
    stars
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::convert::Infallible;

    /// The map of a new campaign.
    pub fn starter() -> CampaignMap {
        let mut count = 0;
        let Ok(map) = shared::starter_map("campaign", || {
            count += 1;
            Ok::<_, Infallible>(format!("id-{count}"))
        });
        map
    }

    #[test]
    fn the_test_page_shows_a_new_campaign() {
        let sample = include_str!("../sample.json").trim_end();
        let map = serde_json::to_string(&starter()).unwrap();
        assert!(sample == map, "sample.json should be:\n{map}");
    }

    #[test]
    fn only_the_planets_of_the_system_are_there() {
        let mut map = starter();
        map.planets[0].system_id = "elsewhere".to_owned();
        assert_eq!(bodies(map.clone(), 0).len(), 11);
        assert_eq!(bodies(map, 1).len(), 0);
    }

    #[test]
    fn an_orbit_is_a_circle_around_the_star() {
        for body in bodies(starter(), 0) {
            assert!(body.position.dot(body.quarter).abs() < 1e-3);
            let difference = body.position.length() - body.quarter.length();
            assert!(difference.abs() < 1e-3);
        }
    }

    #[test]
    fn a_planet_in_an_odd_place_still_has_an_orbit() {
        let mut planet = starter().planets.remove(0);
        for (x, y) in [(0.0, 0.0), (0.0, 5.0)] {
            (planet.x, planet.y, planet.z) = (x, y, 0.0);
            assert!(Body::new(planet.clone()).quarter.is_finite());
        }
    }

    #[test]
    fn the_stars_are_far_away_in_every_direction() {
        let stars = stars();
        assert_eq!(stars.len(), STAR_COUNT);
        for [x, y, z, light, ..] in stars {
            assert!((Vec3::new(x, y, z).length() - 1.0).abs() < 1e-3);
            assert!((0.0..=1.0).contains(&light));
        }
    }
}
