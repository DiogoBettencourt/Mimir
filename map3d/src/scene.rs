//! The star system: what is in it, and the shapes of everything that is not a planet.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, Vec4};
use shared::{Planet, PlanetKind};

use crate::noise::{mix, unit};

pub const CLEAR_COLOUR: [f32; 3] = [0.012, 0.016, 0.027];

const STAR_COUNT: u32 = 900;
const STAR_DISTANCE: f32 = 400.0;
pub const FAR: f32 = 500.0;

/// Radius of the light around the sun, and the share of it that is the sun itself.
pub const SUN_RADIUS: f32 = 3.4;
pub const SUN_CORE: f32 = 0.3;

pub const SUN_COLOUR: Vec4 = Vec4::new(1.0, 0.62, 0.25, 1.0);
pub const STARS_COLOUR: Vec4 = Vec4::new(0.85, 0.92, 1.0, 1.0);
pub const ORBIT_COLOUR: Vec4 = Vec4::new(0.30, 0.42, 0.50, 0.7);
pub const SELECTION_COLOUR: Vec4 = Vec4::new(0.25, 1.0, 0.55, 1.0);
/// Half the width of an orbit line.
pub const ORBIT_HALF_WIDTH: f32 = 0.022;
/// Size of the selection ring, compared to the planet.
pub const SELECTION_SIZE: f32 = 1.28;

/// Radians per second at which planets turn, and at which two cloud layers drift over them.
const PLANET_TURN: f32 = 0.05;
const CLOUD_TURNS: [f32; 2] = [0.012, -0.02];

/// A planet in its place.
pub struct Body {
    pub planet: Planet,
    pub position: Vec3,
    pub radius: f32,
    pub look: Look,
    tilt: Quat,
}

impl Body {
    fn new(planet: Planet) -> Self {
        Self {
            position: Vec3::new(planet.x, planet.y, planet.z),
            radius: planet.radius,
            look: Look::of(planet.kind),
            tilt: Quat::from_rotation_z(0.15 + 0.3 * unit(mix(planet.seed))),
            planet,
        }
    }

    pub fn rotation(&self, time: f32) -> Quat {
        self.tilt * Quat::from_rotation_y(PLANET_TURN * time % TAU)
    }

    /// Cosine and sine of the angle between the ground and each cloud layer. The clouds share
    /// the planet's tilt but not its turning.
    pub fn cloud_turns(&self, time: f32) -> Vec4 {
        let [lower, upper] =
            CLOUD_TURNS.map(|speed| Vec2::from_angle((PLANET_TURN + speed) * time % TAU));
        Vec4::new(lower.x, lower.y, upper.x, upper.y)
    }
}

/// Colours of a planet that do not depend on its seed, as linear light.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// Colour of city lights or lava. The last number is how much of it can be seen by day.
    pub glow: Vec4,
    /// The last number is how much of the sky the clouds cover.
    pub clouds: Vec4,
    /// The last number is the strength.
    pub air: Vec4,
}

impl Look {
    fn of(kind: PlanetKind) -> Self {
        let colour = Vec4::new;
        match kind {
            PlanetKind::Hive => Self {
                glow: colour(1.5, 0.85, 0.32, 0.0),
                clouds: colour(0.80, 0.66, 0.48, 0.50),
                air: colour(0.85, 0.58, 0.28, 0.9),
            },
            PlanetKind::Death => Self {
                glow: Vec4::ZERO,
                clouds: colour(0.80, 0.88, 0.72, 0.52),
                air: colour(0.38, 0.85, 0.40, 0.9),
            },
            PlanetKind::Ice => Self {
                glow: Vec4::ZERO,
                clouds: colour(0.46, 0.60, 0.80, 0.52),
                air: colour(0.35, 0.65, 1.0, 1.0),
            },
            PlanetKind::Desert => Self {
                glow: Vec4::ZERO,
                clouds: colour(0.88, 0.68, 0.46, 0.36),
                air: colour(0.95, 0.60, 0.32, 0.8),
            },
            PlanetKind::Forge => Self {
                glow: colour(2.4, 0.55, 0.08, 0.7),
                clouds: colour(0.44, 0.36, 0.33, 0.50),
                air: colour(0.95, 0.30, 0.12, 0.8),
            },
        }
    }
}

/// Placeholder map, until the API provides one.
pub fn bodies() -> Vec<Body> {
    let body = |name: &str, kind, seed, [x, y, z]: [f32; 3], radius| {
        Body::new(Planet {
            id: name.to_owned(),
            campaign_id: String::new(),
            system_id: String::new(),
            controller_id: None,
            name: name.to_owned(),
            kind,
            seed,
            x,
            y,
            z,
            radius,
        })
    };
    vec![
        body("Cindermaw", PlanetKind::Forge, 11, [2.1, 0.0, 3.3], 1.15),
        body("Vesper Hold", PlanetKind::Hive, 27, [-1.9, 0.0, -5.0], 1.45),
        body("Hoarfall", PlanetKind::Ice, 5, [-1.5, 0.0, 7.7], 1.3),
    ]
}

/// A corner of something that shines by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct GlowCorner {
    pub position: [f32; 3],
    /// Place within the glow: brightest at the middle (0, 0) and gone at a distance of 1.
    pub place: [f32; 2],
    pub brightness: f32,
}

/// Something that shines by itself: stars, orbit lines or the selection ring.
#[derive(Debug, Default)]
pub struct Glow {
    pub corners: Vec<GlowCorner>,
    pub indices: Vec<u16>,
}

impl Glow {
    fn push(&mut self, position: Vec3, place: Vec2, brightness: f32) {
        self.corners.push(GlowCorner {
            position: position.to_array(),
            place: place.to_array(),
            brightness,
        });
    }
}

/// Points of light all around the system.
pub fn stars() -> Glow {
    let mut glow = Glow::default();
    for index in 0..STAR_COUNT {
        let random = |salt: u32| unit(mix(mix(index + 1) ^ salt));
        let y = random(1) * 2.0 - 1.0;
        let flat = (1.0 - y * y).sqrt();
        let around = Vec2::from_angle(random(2) * TAU) * flat;
        let direction = Vec3::new(around.x, y, around.y);
        // Mostly faint, with a few bright ones.
        let brightness = 0.15 + 0.85 * random(3).powi(4);
        let size = 0.9 + 1.2 * brightness;
        let right = direction.cross(Vec3::Y).normalize();
        let up = right.cross(direction);

        let first = glow.corners.len() as u16;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let position = direction * STAR_DISTANCE + (right * x + up * y) * size;
            glow.push(position, Vec2::new(x, y), brightness);
        }
        glow.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    glow
}

/// A disc facing +Z with a radius of 1. Hugging the circle leaves fewer empty pixels to draw than
/// a square would.
pub fn disc() -> Glow {
    const SIDES: u16 = 24;
    let mut glow = Glow::default();
    // Slightly larger, so that the flat sides stay outside the circle.
    let reach = 1.0 / (TAU / f32::from(SIDES) / 2.0).cos();
    glow.push(Vec3::ZERO, Vec2::ZERO, 1.0);
    for side in 0..SIDES {
        let place = Vec2::from_angle(f32::from(side) / f32::from(SIDES) * TAU) * reach;
        glow.push(place.extend(0.0), place, 1.0);
        glow.indices.extend([0, side + 1, (side + 1) % SIDES + 1]);
    }
    glow
}

/// A ring around the origin that is brightest along its middle. It lies across `axis`.
pub fn ring(radius: f32, width: f32, axis: Vec3) -> Glow {
    const STEPS: u16 = 160;
    let mut glow = Glow::default();
    let turn = Quat::from_rotation_arc(Vec3::Z, axis);
    for step in 0..STEPS {
        let around = Vec2::from_angle(f32::from(step) / f32::from(STEPS) * TAU);
        for side in [-1.0, 1.0] {
            let place = around * (radius + width * side / 2.0);
            glow.push(turn * place.extend(0.0), Vec2::new(0.0, side), 1.0);
        }
        let [a, b] = [step * 2, (step + 1) % STEPS * 2];
        glow.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }
    glow
}

/// Rings along the paths of the planets.
pub fn orbits(bodies: &[Body]) -> Glow {
    let mut all = Glow::default();
    for body in bodies {
        // glow.vert gives the lines their width.
        let ring = ring(body.position.length(), 0.0, Vec3::Y);
        let first = all.corners.len() as u16;
        all.corners.extend(ring.corners);
        all.indices.extend(ring.indices.iter().map(|i| first + i));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_triangle_uses_corners_that_exist() {
        for glow in [stars(), disc(), ring(1.0, 0.1, Vec3::Z), orbits(&bodies())] {
            assert!(glow.indices.len().is_multiple_of(3));
            let highest = glow.indices.iter().max().copied().unwrap();
            assert_eq!(usize::from(highest) + 1, glow.corners.len());
        }
    }

    #[test]
    fn orbits_pass_through_their_planets() {
        let bodies = bodies();
        let orbits = orbits(&bodies);
        for body in &bodies {
            let nearest = orbits
                .corners
                .iter()
                .map(|corner| Vec3::from(corner.position).distance(body.position))
                .fold(f32::MAX, f32::min);
            assert!(nearest < 0.3, "{nearest}");
        }
    }
}
