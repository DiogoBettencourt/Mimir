//! What the planets look like. A kind has a few looks, and a planet's seed decides which one it
//! gets and what its ground is like.

use glam::{Vec2, Vec3};
use shared::{Planet, PlanetKind};

/// How many different grounds each look has. The rest of a seed decides the look.
const GROUNDS: u32 = 2000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ring {
    Ice,
    /// Docks around a forge world.
    Iron,
}

/// Colours are `0xrrggbb`, as on a screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// How far the axis leans over, in degrees.
    pub axis: f32,
    /// How much of the ground is built over, from 0 to 1.
    pub hive: f32,
    pub ring: Option<Ring>,
    /// Size of the lands, how much they bend, height of the sea, and height of the mountains.
    /// A sea at -9 is dry.
    pub land: [f32; 4],
    /// Craters, cracks, streaks and ice at the poles.
    pub marks: [f32; 4],
    /// Deep sea, shallow sea, lowland, other lowland, upland, peaks and ice.
    pub paint: [u32; 7],
    pub air: u32,
    pub air_thickness: f32,
    /// How much of the sky the clouds cover, and how soft their edges are.
    pub clouds: Vec2,
    pub cloud: u32,
    pub glow: u32,
    /// How much of the glow comes from cities, and how much from lava.
    pub lit: Vec2,
}

const BARE: Look = Look {
    axis: 0.0,
    hive: 0.0,
    ring: None,
    land: [1.0, 1.0, -9.0, 0.5],
    marks: [0.0; 4],
    paint: [0; 7],
    air: 0,
    air_thickness: 0.0,
    clouds: Vec2::new(0.0, 0.5),
    cloud: 0xffffff,
    glow: 0,
    lit: Vec2::ZERO,
};

const FORGE: [Look; 2] = [
    // A black crust over lava.
    Look {
        axis: 5.0,
        hive: 0.55,
        land: [1.3, 1.6, -9.0, 0.8],
        marks: [0.15, 1.1, 0.0, 0.0],
        paint: [0, 0, 0x211c1b, 0x372622, 0x453a36, 0x6c5c54, 0xffffff],
        air: 0xc2643c,
        air_thickness: 0.5,
        clouds: Vec2::new(0.24, 0.6),
        cloud: 0x6e625c,
        glow: 0xff4a10,
        lit: Vec2::new(0.5, 1.4),
        ..BARE
    },
    // Rust and foundries, inside a ring of docks.
    Look {
        axis: 8.0,
        hive: 0.9,
        ring: Some(Ring::Iron),
        land: [1.5, 1.2, -9.0, 0.5],
        marks: [0.55, 0.75, 0.2, 0.0],
        paint: [0, 0, 0x3a2f2a, 0x5e3a28, 0x6f5a4c, 0x97826f, 0xffffff],
        air: 0xd98a52,
        air_thickness: 0.35,
        clouds: Vec2::new(0.16, 0.5),
        cloud: 0xa58d7c,
        glow: 0xff7a24,
        lit: Vec2::new(0.9, 0.7),
    },
];

const HIVE: [Look; 3] = [
    // Grey cities around cold seas.
    Look {
        axis: 22.0,
        hive: 1.0,
        land: [1.25, 0.9, 0.02, 0.45],
        marks: [0.0, 0.0, 0.1, 0.1],
        paint: [
            0x0a1216, 0x25343b, 0x55524d, 0x44463f, 0x6f6a62, 0xa8a298, 0xcfd3d4,
        ],
        air: 0x90a4b8,
        air_thickness: 0.85,
        clouds: Vec2::new(0.46, 0.45),
        cloud: 0xc4c8ca,
        glow: 0xffc06a,
        lit: Vec2::new(1.0, 0.0),
        ..BARE
    },
    // Brown cities under dirty air.
    Look {
        axis: 24.0,
        hive: 1.0,
        land: [1.2, 1.15, 0.04, 0.6],
        marks: [0.0, 0.0, 0.25, 0.08],
        paint: [
            0x14242a, 0x31484a, 0x6b5847, 0x544c40, 0x80705f, 0xa39280, 0xc9c4bb,
        ],
        air: 0xb8916a,
        air_thickness: 0.85,
        clouds: Vec2::new(0.42, 0.42),
        cloud: 0xc9bba9,
        glow: 0xffb458,
        lit: Vec2::new(1.25, 0.0),
        ..BARE
    },
    // Cities between craters, with hardly any air.
    Look {
        axis: 9.0,
        hive: 0.95,
        land: [1.4, 0.9, -9.0, 0.45],
        marks: [1.0, 0.0, 0.15, 0.0],
        paint: [0, 0, 0x5b5148, 0x453f3c, 0x7d7164, 0xa99c8b, 0xffffff],
        air: 0xa99a8c,
        air_thickness: 0.3,
        cloud: 0xcfc6ba,
        glow: 0xffcf86,
        lit: Vec2::new(1.1, 0.0),
        ..BARE
    },
];

const DESERT: [Look; 2] = [
    // Red dunes.
    Look {
        axis: 14.0,
        land: [1.1, 1.4, -9.0, 0.75],
        marks: [0.35, 0.0, 0.9, 0.05],
        paint: [0, 0, 0x9a5532, 0x6f3822, 0xb0764c, 0xcfa27a, 0xe0d2c2],
        air: 0xd79a66,
        air_thickness: 0.55,
        clouds: Vec2::new(0.12, 0.8),
        cloud: 0xe0b88c,
        ..BARE
    },
    // White salt.
    Look {
        axis: 11.0,
        land: [0.95, 1.2, -9.0, 0.35],
        marks: [0.1, 0.3, 0.55, 0.0],
        paint: [0, 0, 0xbfb2a2, 0x94796a, 0xcfc5b6, 0xe6ded2, 0xffffff],
        air: 0xc9b5a8,
        air_thickness: 0.4,
        clouds: Vec2::new(0.08, 0.7),
        cloud: 0xfff8f0,
        ..BARE
    },
];

const DEATH: [Look; 3] = [
    // An ocean with a few islands.
    Look {
        axis: 18.0,
        land: [1.35, 1.1, 0.33, 0.35],
        marks: [0.0, 0.0, 0.0, 0.12],
        paint: [
            0x04264a, 0x1c8fa3, 0xb9a983, 0x6f8a5a, 0x8d8264, 0xc9c0a8, 0xf2f7fa,
        ],
        air: 0x4f9cff,
        air_thickness: 1.05,
        clouds: Vec2::new(0.44, 0.34),
        ..BARE
    },
    // Swamps.
    Look {
        axis: 28.0,
        land: [2.1, 1.7, -0.02, 0.12],
        paint: [
            0x10201a, 0x2f4433, 0x43482c, 0x5d5636, 0x565a3c, 0x8d8d62, 0xffffff,
        ],
        air: 0x94a35e,
        air_thickness: 0.95,
        clouds: Vec2::new(0.5, 0.6),
        cloud: 0xd9dcc6,
        ..BARE
    },
    // Jungle.
    Look {
        axis: 20.0,
        land: [1.3, 1.3, -0.12, 0.5],
        paint: [
            0x0a2a30, 0x1c5a58, 0x24401f, 0x3b4f2a, 0x4d5a38, 0x7f805f, 0xffffff,
        ],
        air: 0x7cc3c8,
        air_thickness: 0.95,
        clouds: Vec2::new(0.47, 0.38),
        cloud: 0xf4faf4,
        ..BARE
    },
];

const ICE: [Look; 2] = [
    // Frozen seas with cracks.
    Look {
        axis: 16.0,
        land: [1.15, 0.8, -0.2, 0.4],
        marks: [0.22, 0.9, 0.0, 0.5],
        paint: [
            0x4f86a8, 0x86b4cc, 0xb9cbd6, 0x8fabbd, 0xd0dce3, 0xe6edf1, 0xe4ecf1,
        ],
        air: 0x86b9f0,
        air_thickness: 0.6,
        clouds: Vec2::new(0.26, 0.5),
        ..BARE
    },
    // Blue-grey rock, inside a ring of ice.
    Look {
        axis: 26.0,
        ring: Some(Ring::Ice),
        land: [0.9, 0.7, -9.0, 0.2],
        marks: [0.45, 0.6, 0.1, 0.4],
        paint: [0, 0, 0x8a9cab, 0x667a8c, 0xa9b9c4, 0xd3dde3, 0xdbe4ea],
        air: 0x8fb4de,
        air_thickness: 0.3,
        ..BARE
    },
];

impl Look {
    pub fn of(planet: &Planet) -> &'static Self {
        Self::pick(planet.kind, planet.seed)
    }

    pub fn pick(kind: PlanetKind, seed: u32) -> &'static Self {
        let looks: &[Self] = match kind {
            PlanetKind::Hive => &HIVE,
            PlanetKind::Death => &DEATH,
            PlanetKind::Ice => &ICE,
            PlanetKind::Desert => &DESERT,
            PlanetKind::Forge => &FORGE,
        };
        &looks[(seed / GROUNDS) as usize % looks.len()]
    }
}

/// Where in the noise the ground of a planet is.
pub fn ground(planet: &Planet) -> f32 {
    (planet.seed % GROUNDS) as f32 / 10.0
}

/// The light of a colour on a screen, which the shaders work with.
pub fn light(colour: u32) -> Vec3 {
    let [_, r, g, b] = colour.to_be_bytes();
    Vec3::from([r, g, b].map(|part| (f32::from(part) / 255.0).powf(2.2)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::tests::sample;
    use std::collections::HashSet;

    #[test]
    fn the_test_page_shows_every_look_once() {
        let bodies = sample();
        let looks = bodies.iter().map(|body| std::ptr::from_ref(body.look));
        let looks: HashSet<_> = looks.collect();
        let all = [&FORGE[..], &HIVE, &DESERT, &DEATH, &ICE].concat().len();
        assert_eq!((looks.len(), bodies.len()), (all, all));
    }

    #[test]
    fn every_seed_has_a_look_and_a_ground() {
        let mut planet = sample().remove(0).planet;
        for kind in PlanetKind::ALL {
            for seed in [0, 1, GROUNDS, u32::MAX] {
                (planet.kind, planet.seed) = (kind, seed);
                assert!(Look::of(&planet).air_thickness > 0.0);
                assert!((0.0..200.0).contains(&ground(&planet)));
            }
        }
    }

    #[test]
    fn colours_keep_their_order() {
        assert_eq!(light(0xff0000), Vec3::X);
        assert_eq!(light(0x0000ff), Vec3::Z);
    }
}
