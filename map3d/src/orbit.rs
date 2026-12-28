//! The paths that planets follow around their star.

use std::f32::consts::TAU;

use glam::Vec3;

/// How far a path is from a circle: 0 is a circle, 1 is a line.
const STRETCH: f32 = 0.06;
/// Where paths come closest to the star: the angle for one right at the star, and how much further
/// around it is for each unit of size. Paths next to each other are stretched almost the same way,
/// so they never cross.
const CLOSEST: (f32, f32) = (3.7, 0.03);
/// Seconds that a path of size 1 takes. By Kepler's third law, one four times as large takes eight
/// times as long.
const YEAR: f32 = 15.0;
/// Keeps a planet that was put into its star from racing.
const SMALLEST: f32 = 1.0;

/// An ellipse with the star at one focus, as real orbits are. All planets go the same way around,
/// inner ones faster, and each one is faster while it is closer to the star.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    middle: Vec3,
    /// From the middle to where the planet is closest to the star, and to a quarter of the way
    /// around from there.
    long: Vec3,
    short: Vec3,
    /// How far around the planet starts, if it always went at the same speed.
    start: f32,
}

impl Orbit {
    /// The path through a place. The star is at zero.
    pub fn through(place: Vec3) -> Self {
        let distance = place.length();
        let out = place.normalize_or(Vec3::X);
        // The path is level where the planet starts, so the start also decides how it is tilted.
        let across = Vec3::Y.cross(out).normalize_or(Vec3::Z);
        let angle = f32::atan2(-across.x, -across.z);
        // How far past its closest place the planet is, which depends on the size a little.
        let past = |size: f32| angle - CLOSEST.0 - CLOSEST.1 * size;
        let round = 1.0 - STRETCH * STRETCH;
        let mut size = distance;
        for _ in 0..12 {
            size = distance * (1.0 + STRETCH * past(size).cos()) / round;
        }
        let (sin, cos) = past(size).sin_cos();
        let closest = out * cos - across * sin;
        let eccentric = f32::atan2(sin * round.sqrt(), cos + STRETCH);
        Self {
            middle: closest * -STRETCH * size,
            long: closest * size,
            short: (out * sin + across * cos) * size * round.sqrt(),
            start: eccentric - STRETCH * eccentric.sin(),
        }
    }

    /// How far around the ellipse the planet is after some seconds.
    pub fn angle(&self, seconds: f32) -> f32 {
        let size = self.long.length().max(SMALLEST);
        let year = YEAR * size.powf(1.5);
        let even = (self.start + (seconds / year).fract() * TAU).rem_euclid(TAU);
        // Kepler's equation has no direct solution, but this comes closer with every step.
        let mut angle = even;
        for _ in 0..4 {
            let (sin, cos) = angle.sin_cos();
            angle -= (angle - STRETCH * sin - even) / (1.0 - STRETCH * cos);
        }
        angle
    }

    pub fn at(&self, angle: f32) -> Vec3 {
        let [middle, here, _] = self.from(angle);
        middle + here
    }

    /// The middle of the ellipse, and from there the ways to a place on it and to a quarter
    /// further around.
    pub fn from(&self, angle: f32) -> [Vec3; 3] {
        let (sin, cos) = angle.sin_cos();
        let here = self.long * cos + self.short * sin;
        let ahead = self.short * cos - self.long * sin;
        [self.middle, here, ahead]
    }

    /// Places all around it.
    pub fn places(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..48_u8).map(|step| self.at(f32::from(step) * TAU / 48.0))
    }

    /// The largest distance from the star.
    pub fn furthest(&self) -> f32 {
        self.long.length() * (1.0 + STRETCH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{bodies, tests::starter};

    fn orbits() -> Vec<(Orbit, f32)> {
        let bodies = bodies(starter(), 0).into_iter();
        bodies.map(|body| (body.orbit, body.radius)).collect()
    }

    fn place(orbit: &Orbit, seconds: f32) -> Vec3 {
        orbit.at(orbit.angle(seconds))
    }

    /// Seconds until the planet is back where it started.
    fn year(orbit: &Orbit) -> f32 {
        YEAR * orbit.long.length().powf(1.5)
    }

    #[test]
    fn a_planet_starts_where_the_campaign_puts_it() {
        for planet in starter().planets {
            let start = Vec3::new(planet.x, planet.y, planet.z);
            let orbit = Orbit::through(start);
            assert!(place(&orbit, 0.0).distance(start) < 0.01);
            assert!(place(&orbit, year(&orbit)).distance(start) < 0.01);
        }
    }

    #[test]
    fn planets_follow_keplers_laws() {
        let speed = |orbit: &Orbit, seconds| {
            let step = place(orbit, seconds + 0.5) - place(orbit, seconds - 0.5);
            // The same way around for all of them.
            assert!(place(orbit, seconds).cross(step).y > 0.0);
            step.length()
        };
        let mut last = f32::INFINITY;
        for (orbit, _) in orbits() {
            let size = orbit.long.length();
            let mut area = None;
            for step in 0..20_u8 {
                let seconds = year(&orbit) * f32::from(step) / 20.0;
                let here = place(&orbit, seconds);
                // An ellipse with the star at a focus.
                let other = here.distance(orbit.middle * 2.0);
                assert!((here.length() + other - 2.0 * size).abs() < 0.01);
                // It covers the same area in the same time.
                let new = here.length() * speed(&orbit, seconds);
                assert!((new / *area.get_or_insert(new) - 1.0).abs() < 0.02);
            }
            let average = TAU * size / year(&orbit);
            assert!(average < last, "planets further out are slower");
            last = average;
        }
    }

    #[test]
    fn planets_never_touch() {
        let orbits = orbits();
        for (index, (one, radius)) in orbits.iter().enumerate() {
            for (other, other_radius) in &orbits[..index] {
                let places = one.places();
                let gaps = places.flat_map(|here| other.places().map(move |it| it.distance(here)));
                let space = gaps.fold(f32::INFINITY, f32::min) - radius - other_radius;
                assert!(space > 0.05, "{index}: {space}");
            }
        }
    }

    #[test]
    fn a_planet_in_an_odd_place_still_has_an_orbit() {
        for start in [Vec3::ZERO, Vec3::Y * 5.0, Vec3::X * 0.001] {
            let orbit = Orbit::through(start);
            assert!(place(&orbit, 0.0).distance(start) < 0.01);
            assert!(place(&orbit, 1000.0).is_finite());
        }
    }
}
// Test.
