//! The galaxy and its star systems: what is in them, and the shapes of everything that is not a
//! planet.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, Vec4};
use shared::{CampaignMap, Planet, PlanetKind};

use crate::noise::{mix, unit};

/// The ground of the page, `#0b0a0a`, so that the map has no edge.
pub const CLEAR_COLOUR: [f32; 3] = [11.0 / 255.0, 10.0 / 255.0, 10.0 / 255.0];

const STAR_COUNT: u32 = 900;
const STAR_DISTANCE: f32 = 400.0;
pub const FAR: f32 = 500.0;

/// Radius of the light around the sun, and the share of it that is the sun itself.
pub const SUN_RADIUS: f32 = 3.4;
pub const SUN_CORE: f32 = 0.3;

pub const SUN_COLOUR: Vec4 = Vec4::new(1.0, 0.62, 0.25, 1.0);
pub const STARS_COLOUR: Vec4 = Vec4::new(0.85, 0.92, 1.0, 1.0);
pub const ORBIT_COLOUR: Vec4 = Vec4::new(0.42, 0.40, 0.38, 0.5);
/// How strong the line of a planet is that a faction holds.
const HELD_ORBIT: f32 = 0.55;
/// Radius of the light around a star of the galaxy, and of the ring that shows who holds it. Each
/// further faction gets a ring around that.
pub const STAR_RADIUS: f32 = 1.35;
/// Size of the solid centre of that light.
pub const STAR_CORE: f32 = 0.2;
/// Radius and strength of the haze that a faction's colour spreads around its stars, and of the one
/// in the middle of the galaxy.
pub const HAZE_RADIUS: f32 = 6.5;
pub const HAZE: f32 = 0.05;
pub const MIDDLE_HAZE_RADIUS: f32 = 15.0;
pub const MIDDLE_HAZE_COLOUR: Vec4 = Vec4::new(0.75, 0.42, 0.25, 0.035);
pub const HOLDER_RADIUS: f32 = 0.62;
pub const HOLDER_STEP: f32 = 0.18;
/// How much of a holder's ring is solid.
pub const HOLDER_WIDTH: f32 = 0.13;
/// Half the width of a route, and how far it stays away from its stars.
pub const ROUTE_HALF_WIDTH: f32 = 0.035;
const ROUTE_GAP: f32 = 0.95;
/// Distance from the middle of the galaxy to its edge. Every map is scaled to it.
const GALAXY_SIZE: f32 = 9.0;
/// Of stars and routes that no single faction holds.
const NEUTRAL: Vec4 = Vec4::new(0.62, 0.58, 0.52, 1.0);

/// Half the width of an orbit line.
pub const ORBIT_HALF_WIDTH: f32 = 0.022;

/// Radians per second at which planets turn, and at which two cloud layers drift over them.
const PLANET_TURN: f32 = 0.05;
const CLOUD_TURNS: [f32; 2] = [0.012, -0.02];

/// A planet in its place.
pub struct Body {
    pub planet: Planet,
    pub position: Vec3,
    pub radius: f32,
    pub look: Look,
    /// The colour of its orbit: that of the faction that holds it, if any.
    pub orbit: Vec4,
    tilt: Quat,
}

impl Body {
    fn new(planet: Planet, holder: Option<Vec4>) -> Self {
        Self {
            position: Vec3::new(planet.x, planet.y, planet.z),
            radius: planet.radius,
            look: Look::of(planet.kind),
            orbit: holder.map_or(ORBIT_COLOUR, |colour| colour.truncate().extend(HELD_ORBIT)),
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

/// A system, as seen from far away.
pub struct Star {
    pub position: Vec3,
    pub colour: Vec4,
    /// The colours of the factions that hold planets here, each once.
    pub holders: Vec<Vec4>,
}

/// A warp route between two stars.
pub struct Road {
    pub ends: [Vec3; 2],
    pub colour: Vec4,
}

/// The whole map of a campaign.
pub struct Galaxy {
    map: CampaignMap,
    pub stars: Vec<Star>,
    pub roads: Vec<Road>,
}

impl Galaxy {
    /// The systems keep their order, so that the page can name them by their place in the list.
    pub fn new(map: CampaignMap) -> Self {
        let place = places(&map);
        let stars: Vec<Star> = map
            .systems
            .iter()
            .zip(place)
            .map(|(system, position)| {
                let mut holders: Vec<Vec4> = Vec::new();
                let mut unclaimed = false;
                for planet in map.planets.iter().filter(|one| one.system_id == system.id) {
                    match holder(&map, planet) {
                        Some(colour) if !holders.contains(&colour) => holders.push(colour),
                        Some(_) => {}
                        None => unclaimed = true,
                    }
                }
                let colour = match holders.as_slice() {
                    [one] if !unclaimed => *one,
                    _ => NEUTRAL,
                };
                Star {
                    position,
                    colour,
                    holders,
                }
            })
            .collect();
        let find = |id: &str| {
            let index = map.systems.iter().position(|system| system.id == id)?;
            Some(&stars[index])
        };
        let roads = map
            .routes
            .iter()
            .filter_map(|route| {
                let (a, b) = (find(&route.system_a_id)?, find(&route.system_b_id)?);
                let gap = (b.position - a.position).normalize_or_zero() * ROUTE_GAP;
                let near = a.position.distance(b.position) <= 2.0 * ROUTE_GAP;
                let shared = a.colour == b.colour && a.colour != NEUTRAL;
                (!near).then(|| Road {
                    ends: [a.position + gap, b.position - gap],
                    colour: if shared { a.colour } else { NEUTRAL * 0.45 },
                })
            })
            .collect();
        Self { map, stars, roads }
    }

    /// The planets of a system, in the order of the map.
    pub fn bodies(&self, system: usize) -> Vec<Body> {
        let Some(system) = self.map.systems.get(system) else {
            return Vec::new();
        };
        self.map
            .planets
            .iter()
            .filter(|planet| planet.system_id == system.id)
            .map(|planet| Body::new(planet.clone(), holder(&self.map, planet)))
            .collect()
    }
}

/// Where the stars go: around the middle, and always about as far apart, whatever numbers the
/// campaign uses.
fn places(map: &CampaignMap) -> Vec<Vec3> {
    let places: Vec<Vec3> = map
        .systems
        .iter()
        .map(|system| Vec3::new(system.x, system.y, system.z))
        .collect();
    let low = places.iter().copied().reduce(Vec3::min).unwrap_or_default();
    let high = places.iter().copied().reduce(Vec3::max).unwrap_or_default();
    let middle = (low + high) / 2.0;
    let size = ((high - low) / 2.0).max_element();
    let scale = if size > 0.0 { GALAXY_SIZE / size } else { 1.0 };
    places
        .iter()
        .map(|place| (place - middle) * scale)
        .collect()
}

fn holder(map: &CampaignMap, planet: &Planet) -> Option<Vec4> {
    let id = planet.controller_id.as_ref()?;
    let faction = map.factions.iter().find(|faction| &faction.id == id)?;
    light_of(&faction.colour)
}

/// Turns a colour such as `#ffb040` into linear light.
fn light_of(colour: &str) -> Option<Vec4> {
    let digits = colour
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6)?;
    let number = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| {
        let value = (number >> shift & 0xff) as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(Vec4::new(channel(16), channel(8), channel(0), 1.0))
}

/// A map with several systems.
#[cfg(test)]
pub fn sample() -> Galaxy {
    let map = serde_json::from_str(include_str!("../sample.json"));
    Galaxy::new(map.unwrap())
}

/// The map that a new campaign has.
#[cfg(test)]
pub fn starter() -> Galaxy {
    let mut count = 0;
    let map = shared::starter_map("campaign", || {
        count += 1;
        Ok::<_, std::convert::Infallible>(format!("id-{count}"))
    });
    let Ok(map) = map;
    Galaxy::new(map)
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

/// Something that shines by itself: stars, orbit lines or the rings of holders.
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

/// A ring along the path of a planet.
pub fn orbit(body: &Body) -> Glow {
    // glow.vert gives the line its width.
    ring(body.position.length(), 0.0, Vec3::Y)
}

/// A line from -1 to 1 along X, which is brightest along its middle.
pub fn line() -> Glow {
    let mut glow = Glow::default();
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        glow.push(Vec3::new(x, y, 0.0), Vec2::new(0.0, y), 1.0);
    }
    glow.indices.extend([0, 1, 2, 0, 2, 3]);
    glow
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_triangle_uses_corners_that_exist() {
        for glow in [stars(), disc(), ring(1.0, 0.1, Vec3::Z), line()] {
            assert!(glow.indices.len().is_multiple_of(3));
            let highest = glow.indices.iter().max().copied().unwrap();
            assert_eq!(usize::from(highest) + 1, glow.corners.len());
        }
    }

    #[test]
    fn orbits_pass_through_their_planets() {
        for body in sample().bodies(8) {
            let nearest = orbit(&body)
                .corners
                .iter()
                .map(|corner| Vec3::from(corner.position).distance(body.position))
                .fold(f32::MAX, f32::min);
            assert!(nearest < 0.3, "{nearest}");
        }
    }

    #[test]
    fn a_galaxy_has_the_colours_of_its_holders() {
        let galaxy = sample();
        assert_eq!((galaxy.stars.len(), galaxy.roads.len()), (9, 12));
        let first = &galaxy.stars[0];
        assert_eq!(first.holders, [light_of("#ffb040").unwrap()]);
        assert_eq!(first.colour, first.holders[0]);
        assert_eq!(
            galaxy.bodies(0)[0].orbit.truncate(),
            first.colour.truncate()
        );
        // Nobody holds the middle.
        assert!(galaxy.stars[8].holders.is_empty());
        assert_eq!(galaxy.stars[8].colour, NEUTRAL);
        assert_eq!(galaxy.bodies(8).len(), 3);
        assert!(galaxy.bodies(99).is_empty());
    }

    #[test]
    fn every_galaxy_gets_the_same_size() {
        let Galaxy { mut map, .. } = sample();
        for system in &mut map.systems {
            system.x = system.x * 1000.0 + 5000.0;
            system.z *= 1000.0;
        }
        let far = |galaxy: &Galaxy| {
            let across = galaxy.stars.iter().map(|star| star.position.x.abs());
            across.fold(0.0, f32::max)
        };
        assert!((far(&Galaxy::new(map.clone())) - GALAXY_SIZE).abs() < 0.01);
        map.systems.truncate(1);
        assert_eq!(Galaxy::new(map).stars[0].position, Vec3::ZERO);
    }

    #[test]
    fn broken_colours_count_as_none() {
        for colour in ["", "red", "#fff", "#gggggg", "#ééé"] {
            assert_eq!(light_of(colour), None);
        }
        assert_eq!(light_of("#ffffff"), Some(Vec4::ONE));
    }
}
