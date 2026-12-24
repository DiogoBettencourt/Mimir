//! What a planet looks like at each point: height, colour, glow and shine.

use glam::Vec3;
use shared::PlanetKind;

use crate::noise::{Memory, Noise, smoothstep};

/// The surface of a planet in one direction from its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// Between about -1 (deepest) and 1 (highest).
    pub height: f32,
    /// Linear RGB.
    pub colour: Vec3,
    /// Strength of the light the ground gives off, such as city lights or lava.
    pub glow: f32,
    /// How strongly the ground reflects the star: 0 for rock, 1 for open water.
    pub shine: f32,
}

/// Generates the surface of one planet. The same seed and kind always give the same result.
#[derive(Debug, Clone, Copy)]
pub struct Generator {
    kind: PlanetKind,
    noise: Noise,
}

impl Generator {
    pub fn new(kind: PlanetKind, seed: u32) -> Self {
        Self {
            kind,
            noise: Noise::new(seed).layer(kind as u32),
        }
    }

    /// `direction` is a unit vector from the centre of the planet. Keep the same `memory` for the
    /// next point, which is quicker when it is close by.
    pub fn sample(&self, direction: Vec3, memory: &mut Memory) -> Surface {
        memory.restart();
        match self.kind {
            PlanetKind::Hive => self.hive(direction, memory),
            PlanetKind::Death => self.death(direction, memory),
            PlanetKind::Ice => self.ice(direction, memory),
            PlanetKind::Desert => self.desert(direction, memory),
            PlanetKind::Forge => self.forge(direction, memory),
        }
    }

    /// Layer `index` of the noise, bent by a second field so that shapes look less regular.
    fn warped(&self, index: u32, p: Vec3, strength: f32, memory: &mut Memory) -> Vec3 {
        let noise = self.noise.layer(100 + index);
        let bend = Vec3::new(
            noise.gradient(p, memory),
            noise.gradient(p + Vec3::splat(31.7), memory),
            noise.gradient(p + Vec3::splat(67.1), memory),
        );
        p + bend * strength
    }

    /// Ash plains and dead seas between city plates, with lights on the night side.
    fn hive(&self, d: Vec3, memory: &mut Memory) -> Surface {
        let land = self
            .noise
            .fbm(self.warped(0, d * 1.6, 0.5, memory), 5, memory);
        let (near, far, plate) = self.noise.layer(1).cells(d * 9.0, memory);
        let street = 1.0 - smoothstep(0.02, 0.12, far - near);
        let (block_near, block_far, block) = self.noise.layer(2).cells(d * 34.0, memory);
        let alley = 1.0 - smoothstep(0.03, 0.16, block_far - block_near);

        let dry = smoothstep(-0.12, -0.04, land);
        let urban = dry * smoothstep(-0.02, 0.22, land + (plate - 0.5) * 0.35);

        let ash = rgb(0.24, 0.17, 0.11).lerp(rgb(0.40, 0.31, 0.21), smoothstep(-0.1, 0.4, land));
        let city = rgb(0.17, 0.16, 0.16).lerp(rgb(0.38, 0.35, 0.32), plate) * (0.7 + 0.5 * block);
        let city = city * (1.0 - 0.45 * street) * (1.0 - 0.3 * alley);
        let sea = rgb(0.045, 0.06, 0.055);

        Surface {
            height: land * 0.35 * dry + urban * (0.12 + 0.22 * plate + 0.10 * block)
                - urban * 0.16 * street,
            colour: sea.lerp(ash.lerp(city, urban), dry),
            glow: urban * (street * 0.9 + alley * smoothstep(0.35, 0.9, block)).min(1.0),
            shine: (1.0 - dry) * 0.6,
        }
    }

    /// Dense jungle around acid-green seas, with patches of violet growth.
    fn death(&self, d: Vec3, memory: &mut Memory) -> Surface {
        let land = self
            .noise
            .fbm(self.warped(0, d * 1.9, 0.7, memory), 6, memory);
        let ridges = self.noise.layer(1).ridged(d * 3.4, 4, memory);
        let growth = self.noise.layer(2).fbm(d * 5.0, 4, memory);
        let dry = smoothstep(-0.03, 0.02, land);
        let inland = smoothstep(0.0, 0.35, land);

        let jungle = rgb(0.035, 0.13, 0.03).lerp(rgb(0.10, 0.24, 0.05), growth + 0.5);
        let jungle = jungle.lerp(rgb(0.30, 0.07, 0.27), smoothstep(0.12, 0.30, growth));
        let jungle = jungle.lerp(
            rgb(0.13, 0.11, 0.07),
            inland * smoothstep(0.62, 0.85, ridges),
        );
        let shallows = smoothstep(-0.28, 0.0, land);
        let sea = rgb(0.01, 0.075, 0.065).lerp(rgb(0.16, 0.38, 0.09), shallows * shallows);

        Surface {
            height: dry * (0.08 + land * 0.5 + inland * ridges * 0.55),
            colour: sea.lerp(jungle, dry),
            glow: 0.0,
            shine: 1.0 - dry,
        }
    }

    /// Pale ice sheets split by deep blue cracks.
    fn ice(&self, d: Vec3, memory: &mut Memory) -> Surface {
        let sheet = self
            .noise
            .fbm(self.warped(0, d * 1.7, 0.4, memory), 5, memory);
        let crack = self
            .noise
            .layer(1)
            .ridged(self.warped(1, d * 2.1, 0.5, memory), 3, memory);
        let crack = smoothstep(0.80, 0.97, crack);
        let peaks = self.noise.layer(2).ridged(d * 3.8, 4, memory) * smoothstep(0.05, 0.35, sheet);

        let snow = rgb(0.50, 0.68, 0.82).lerp(rgb(0.88, 0.94, 0.98), smoothstep(-0.3, 0.3, sheet));
        let snow = snow.lerp(rgb(0.27, 0.36, 0.46), smoothstep(0.55, 0.8, peaks));

        Surface {
            height: sheet * 0.4 + peaks * 0.6 - crack * 0.35,
            colour: snow.lerp(rgb(0.03, 0.17, 0.36), crack),
            glow: 0.0,
            shine: 0.35 + 0.45 * crack,
        }
    }

    /// Banded dunes, dark mesas and pale salt flats.
    fn desert(&self, d: Vec3, memory: &mut Memory) -> Surface {
        let land = self
            .noise
            .fbm(self.warped(0, d * 1.5, 0.8, memory), 5, memory);
        let mesa = smoothstep(0.10, 0.17, land);
        let terrace = smoothstep(0.26, 0.31, land);
        // Stretched along the equator, so that dunes run in bands.
        let dunes = self.noise.layer(1).ridged(
            self.warped(1, d * Vec3::new(2.5, 11.0, 2.5), 0.9, memory),
            3,
            memory,
        );
        let salt = smoothstep(-0.18, -0.32, land);

        let sand = rgb(0.56, 0.25, 0.08).lerp(rgb(0.80, 0.47, 0.19), dunes);
        let sand = sand.lerp(rgb(0.84, 0.72, 0.53), salt);
        let rock = rgb(0.30, 0.10, 0.045).lerp(rgb(0.46, 0.19, 0.08), terrace);

        Surface {
            height: land * 0.25 + mesa * 0.3 + terrace * 0.25 + dunes * 0.12 * (1.0 - mesa),
            colour: sand.lerp(rock, mesa),
            glow: 0.0,
            shine: salt * 0.15,
        }
    }

    /// Black iron crust broken by molten channels.
    fn forge(&self, d: Vec3, memory: &mut Memory) -> Surface {
        let crust = self.noise.fbm(d * 2.4, 5, memory);
        let (near, far, plate) = self
            .noise
            .layer(1)
            .cells(self.warped(1, d * 3.2, 0.5, memory), memory);
        let heat = smoothstep(-0.15, 0.25, self.noise.layer(2).fbm(d * 1.4, 3, memory));
        let channel = 1.0 - smoothstep(0.0, 0.05 + 0.11 * heat, far - near);
        let rust = smoothstep(0.0, 0.35, crust + (plate - 0.5) * 0.4);

        let iron = rgb(0.055, 0.05, 0.055).lerp(rgb(0.13, 0.12, 0.125), plate);
        let ground = iron.lerp(rgb(0.27, 0.085, 0.035), rust);

        Surface {
            height: crust * 0.5 + plate * 0.25 - channel * 0.35,
            colour: ground.lerp(rgb(0.10, 0.02, 0.01), channel),
            glow: channel * (0.25 + 0.75 * heat),
            shine: 0.12,
        }
    }
}

fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Directions spread evenly over the planet.
    fn directions() -> impl Iterator<Item = Vec3> {
        const COUNT: u32 = 2000;
        (0..COUNT).map(|index| {
            let y = 1.0 - 2.0 * (index as f32 + 0.5) / COUNT as f32;
            let angle = index as f32 * 2.399_963;
            let radius = (1.0 - y * y).sqrt();
            Vec3::new(radius * angle.cos(), y, radius * angle.sin())
        })
    }

    fn samples(kind: PlanetKind, seed: u32) -> Vec<Surface> {
        let generator = Generator::new(kind, seed);
        let mut memory = Memory::default();
        directions()
            .map(|d| generator.sample(d, &mut memory))
            .collect()
    }

    #[test]
    fn same_seed_and_kind_give_the_same_planet() {
        for kind in PlanetKind::ALL {
            assert_eq!(samples(kind, 7), samples(kind, 7), "{kind:?}");
        }
    }

    #[test]
    fn another_seed_gives_another_planet() {
        for kind in PlanetKind::ALL {
            assert_ne!(samples(kind, 7), samples(kind, 8), "{kind:?}");
        }
    }

    #[test]
    fn kinds_have_clearly_different_average_colours() {
        let averages = PlanetKind::ALL.map(|kind| {
            let samples = samples(kind, 7);
            samples.iter().map(|s| s.colour).sum::<Vec3>() / samples.len() as f32
        });
        for (index, a) in averages.iter().enumerate() {
            for b in &averages[index + 1..] {
                assert!(a.distance(*b) > 0.08, "{averages:?}");
            }
        }
    }

    #[test]
    fn values_stay_in_range() {
        for kind in PlanetKind::ALL {
            for seed in 0..5 {
                for s in samples(kind, seed) {
                    assert!((-1.0..=1.2).contains(&s.height), "{kind:?} {s:?}");
                    assert!((0.0..=1.0).contains(&s.glow), "{kind:?} {s:?}");
                    assert!((0.0..=1.0).contains(&s.shine), "{kind:?} {s:?}");
                    assert!(s.colour.min_element() >= 0.0, "{kind:?} {s:?}");
                    assert!(s.colour.max_element() <= 1.0, "{kind:?} {s:?}");
                }
            }
        }
    }
}
