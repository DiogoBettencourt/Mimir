//! Turns a [`Generator`] into the shapes and textures of a planet.
//!
//! Everything is laid out as a cube blown up into a sphere, which avoids the pinched poles of a
//! flat map. Noise is worked out once here instead of in the shader for every pixel, which keeps
//! drawing cheap on phones.
//!
//! The work is split into many short steps, so that the map keeps moving in the meantime.

use glam::Vec3;

use crate::{
    noise::{Memory, Noise, smoothstep},
    surface::{Generator, Surface},
};

/// How far the highest ground rises, as a share of the planet's radius.
const RELIEF: f32 = 0.035;
/// How strongly slopes are shaded. Above 1, so that terrain still reads on a small screen.
const SLOPE: f32 = 2.2;

/// Direction through a point on one face of a cube, in the order and orientation that GPUs use
/// for cube textures. `s` and `t` run from -1 to 1 across the face.
fn face_direction(face: usize, s: f32, t: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -t, -s),
        1 => Vec3::new(-1.0, -t, s),
        2 => Vec3::new(s, 1.0, t),
        3 => Vec3::new(s, -1.0, -t),
        4 => Vec3::new(s, -t, 1.0),
        _ => Vec3::new(-s, -t, -1.0),
    }
    .normalize()
}

/// The triangles of a sphere with this many squares along each edge of each cube face. A `step`
/// above 1 skips corners, for drawing the same shape with less detail.
pub fn sphere_indices(divisions: u16, step: u16) -> Vec<u16> {
    let row = divisions + 1;
    let mut indices = Vec::new();
    for face in 0..6 {
        let first = face * row * row;
        for y in (0..divisions).step_by(step.into()) {
            for x in (0..divisions).step_by(step.into()) {
                let a = first + y * row + x;
                let (b, c, d) = (a + step, a + step * row, a + step * row + step);
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    indices
}

/// Works out the corners of a planet's ground, one row at a time.
struct GroundBake {
    divisions: u16,
    next_row: u16,
    corners: Vec<[f32; 3]>,
    memory: Memory,
}

impl GroundBake {
    fn new(divisions: u16) -> Self {
        let row = usize::from(divisions + 1);
        Self {
            divisions,
            next_row: 0,
            corners: Vec::with_capacity(6 * row * row),
            memory: Memory::default(),
        }
    }

    /// Returns whether everything is done.
    fn step(&mut self, generator: &Generator) -> bool {
        let row = self.divisions + 1;
        let (face, y) = (self.next_row / row, self.next_row % row);
        let at = |step: u16| f32::from(step) / f32::from(self.divisions) * 2.0 - 1.0;
        for x in 0..row {
            let direction = face_direction(face.into(), at(x), at(y));
            let height = generator.sample(direction, &mut self.memory).height * RELIEF;
            self.corners.push((direction * (1.0 + height)).to_array());
        }
        self.next_row += 1;
        self.next_row == 6 * row
    }
}

/// The colour and slope textures of a planet.
pub struct SurfaceMaps {
    /// Colour in RGB, glow in alpha. RGB is stored as sRGB.
    pub colour: CubeMap,
    /// Direction the ground faces in RGB, shine in alpha.
    pub normal: CubeMap,
}

/// Bakes the textures of a planet's ground.
struct SurfaceBake {
    size: usize,
    face: usize,
    samples: Vec<(Vec3, Surface)>,
    memory: Memory,
    maps: SurfaceMaps,
}

impl SurfaceBake {
    /// `size` is the width of a cube face and a power of two.
    fn new(size: usize) -> Self {
        Self {
            size,
            face: 0,
            samples: Vec::with_capacity((size + 2) * (size + 2)),
            memory: Memory::default(),
            maps: SurfaceMaps {
                colour: CubeMap::new(size, true),
                normal: CubeMap::new(size, false),
            },
        }
    }

    fn step(&mut self, generator: &Generator) -> bool {
        // Finish the smaller copies of the last face first.
        if self.maps.colour.shrink() || self.maps.normal.shrink() {
            return false;
        }
        if self.face == 6 {
            return true;
        }

        // One extra sample on every side, so that slopes can be measured at the edges too.
        let stride = self.size + 2;
        let at = |step: usize| (step as f32 - 0.5) / self.size as f32 * 2.0 - 1.0;
        let y = self.samples.len() / stride;
        for x in 0..stride {
            let direction = face_direction(self.face, at(x), at(y));
            let surface = generator.sample(direction, &mut self.memory);
            self.samples.push((direction, surface));
        }
        // The slope of a row needs the rows on both sides of it.
        if y >= 2 {
            self.finish_row(y - 1);
        }
        if y + 1 == stride {
            self.samples.clear();
            self.face += 1;
        }
        false
    }

    fn finish_row(&mut self, y: usize) {
        let stride = self.size + 2;
        let point = |index: usize| {
            let (direction, surface) = self.samples[index];
            direction * (1.0 + surface.height * RELIEF * SLOPE)
        };
        for x in 1..=self.size {
            let index = y * stride + x;
            let (direction, surface) = self.samples[index];
            let across = point(index + 1) - point(index - 1);
            let down = point(index + stride) - point(index - stride);
            let slope = down.cross(across).normalize();
            debug_assert!(slope.dot(direction) > 0.0);

            self.maps
                .colour
                .push(surface.colour.extend(surface.glow).to_array());
            self.maps
                .normal
                .push((slope * 0.5 + 0.5).extend(surface.shine).to_array());
        }
    }
}

/// Bakes two cloud patterns, in red and green. Drifting one over the other changes their shape.
struct CloudBake {
    noise: Noise,
    next_row: usize,
    map: CubeMap,
    memory: Memory,
}

impl CloudBake {
    fn new(seed: u32, size: usize) -> Self {
        Self {
            noise: Noise::new(seed).layer(500),
            next_row: 0,
            map: CubeMap::new(size, false),
            memory: Memory::default(),
        }
    }

    fn step(&mut self) -> bool {
        if self.map.shrink() {
            return false;
        }
        let size = self.map.size;
        if self.next_row == 6 * size {
            return true;
        }
        let (face, y) = (self.next_row / size, self.next_row % size);
        let at = |step: usize| (step as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        for x in 0..size {
            let d = face_direction(face, at(x), at(y));
            let memory = &mut self.memory;
            memory.restart();
            let bend = Vec3::splat(self.noise.layer(2).gradient(d * 2.0, memory) * 0.6);
            // Flattened, so that clouds stretch along the direction the planet turns.
            let p = d * Vec3::new(2.0, 4.0, 2.0) + bend;
            let large = smoothstep(-0.35, 0.45, self.noise.fbm(p, 5, memory));
            let small = smoothstep(-0.45, 0.45, self.noise.layer(1).fbm(p * 1.7, 4, memory));
            self.map.push([large, small, 0.0, 1.0]);
        }
        self.next_row += 1;
        false
    }
}

/// A finished part of a planet.
pub enum Baked {
    /// Corners for [`sphere_indices`].
    Ground(Vec<[f32; 3]>),
    Surface(SurfaceMaps),
    Clouds(CubeMap),
}

enum Task {
    Ground(GroundBake),
    Surface(Box<SurfaceBake>),
    Clouds(CloudBake),
}

/// Generates parts of one planet, a little at a time.
pub struct PlanetBake {
    generator: Generator,
    tasks: Vec<Task>,
}

impl PlanetBake {
    /// Everything needed to draw the planet, with coarse textures that are quick to make.
    pub fn preview(generator: Generator, seed: u32, divisions: u16, size: usize) -> Self {
        let mut bake = Self::textures(generator, seed, size, size / 2);
        bake.tasks.push(Task::Ground(GroundBake::new(divisions)));
        bake
    }

    pub fn textures(generator: Generator, seed: u32, size: usize, cloud_size: usize) -> Self {
        Self {
            generator,
            tasks: vec![
                Task::Clouds(CloudBake::new(seed, cloud_size)),
                Task::Surface(Box::new(SurfaceBake::new(size))),
            ],
        }
    }

    pub fn is_done(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Does a short piece of work, and returns a part of the planet when that finishes one.
    pub fn step(&mut self) -> Option<Baked> {
        let done = match self.tasks.last_mut()? {
            Task::Ground(bake) => bake.step(&self.generator),
            Task::Surface(bake) => bake.step(&self.generator),
            Task::Clouds(bake) => bake.step(),
        };
        if !done {
            return None;
        }
        self.tasks.pop().map(|task| match task {
            Task::Ground(bake) => Baked::Ground(bake.corners),
            Task::Surface(bake) => Baked::Surface(bake.maps),
            Task::Clouds(bake) => Baked::Clouds(bake.map),
        })
    }
}

/// A cube texture with every smaller copy of itself, which stop it from shimmering far away.
pub struct CubeMap {
    /// Width of a face.
    pub size: usize,
    /// RGBA bytes: face by face, each from the largest copy to the smallest.
    pub data: Vec<u8>,
    /// Missing when colours are stored as they are.
    srgb: Option<Box<SrgbTable>>,
    /// The copy being worked on, as linear colours.
    level: Vec<[f32; 4]>,
    next: Vec<[f32; 4]>,
    width: usize,
    row: usize,
}

impl CubeMap {
    fn new(size: usize, srgb: bool) -> Self {
        assert!(size.is_power_of_two());
        Self {
            size,
            data: Vec::with_capacity(6 * size * size * 4 * 4 / 3 + 24),
            srgb: srgb.then(|| Box::new(SrgbTable::new())),
            level: Vec::with_capacity(size * size),
            next: Vec::with_capacity(size * size / 4),
            width: size,
            row: 0,
        }
    }

    /// Whether red, green and blue are stored as sRGB.
    pub fn is_srgb(&self) -> bool {
        self.srgb.is_some()
    }

    pub fn levels(&self) -> usize {
        self.size.ilog2() as usize + 1
    }

    /// Adds a pixel to the largest copy of a face.
    fn push(&mut self, pixel: [f32; 4]) {
        self.level.push(pixel);
    }

    /// Once a face is complete, stores a few of its rows and adds them to the next smaller copy.
    /// Returns false when there is nothing to do.
    fn shrink(&mut self) -> bool {
        let width = self.width;
        if self.level.len() < width * width || self.level.is_empty() {
            return false;
        }
        for _ in 0..(1024 / width).clamp(1, width) {
            let start = self.row * width;
            for pixel in &self.level[start..start + width] {
                self.data.extend(encode(*pixel, self.srgb.as_deref()));
            }
            if self.row % 2 == 1 {
                let above = start - width;
                for x in (0..width).step_by(2) {
                    let four = [above + x, above + x + 1, start + x, start + x + 1];
                    self.next.push(std::array::from_fn(|channel| {
                        four.iter().map(|&i| self.level[i][channel]).sum::<f32>() / 4.0
                    }));
                }
            }
            self.row += 1;
        }
        if self.row == width {
            self.row = 0;
            self.level.clear();
            if width == 1 {
                self.width = self.size;
            } else {
                std::mem::swap(&mut self.level, &mut self.next);
                self.width = width / 2;
            }
        }
        true
    }
}

fn encode(pixel: [f32; 4], srgb: Option<&SrgbTable>) -> [u8; 4] {
    std::array::from_fn(|channel| {
        let value = pixel[channel].clamp(0.0, 1.0);
        match srgb {
            Some(table) if channel < 3 => table.encode(value),
            _ => to_byte(value),
        }
    })
}

fn to_byte(value: f32) -> u8 {
    (value * 255.0 + 0.5) as u8
}

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Gives the same bytes as [`linear_to_srgb`] without its slow power function.
struct SrgbTable {
    /// The smallest number that gives each byte.
    starts: [f32; 256],
    /// The byte at the start of each of many equal steps from 0 to 1.
    guesses: [u8; Self::STEPS + 1],
}

impl SrgbTable {
    const STEPS: usize = 4096;

    fn new() -> Self {
        let exact = |value| to_byte(linear_to_srgb(value));
        let starts = std::array::from_fn(|byte| {
            // Halves the range until it holds one number. The bits of positive numbers sort in
            // the same order as the numbers do.
            let (mut low, mut high) = (0, 1.0_f32.to_bits());
            while low < high {
                let middle = (low + high) / 2;
                if usize::from(exact(f32::from_bits(middle))) < byte {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            f32::from_bits(low)
        });
        let guesses = std::array::from_fn(|step| exact(step as f32 / Self::STEPS as f32));
        Self { starts, guesses }
    }

    /// `value` is between 0 and 1.
    fn encode(&self, value: f32) -> u8 {
        let mut byte = self.guesses[(value * Self::STEPS as f32) as usize];
        while byte < 255 && value >= self.starts[usize::from(byte) + 1] {
            byte += 1;
        }
        byte
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::PlanetKind;

    fn surface_maps(generator: &Generator, size: usize) -> SurfaceMaps {
        let mut bake = SurfaceBake::new(size);
        while !bake.step(generator) {}
        bake.maps
    }

    /// The face, and place on it, that a GPU reads for a direction.
    fn gpu_lookup(d: Vec3) -> (usize, f32, f32) {
        let a = d.abs();
        let (face, s, t, major) = if a.x >= a.y && a.x >= a.z {
            if d.x > 0.0 {
                (0, -d.z, -d.y, a.x)
            } else {
                (1, d.z, -d.y, a.x)
            }
        } else if a.y >= a.z {
            if d.y > 0.0 {
                (2, d.x, d.z, a.y)
            } else {
                (3, d.x, -d.z, a.y)
            }
        } else if d.z > 0.0 {
            (4, d.x, -d.y, a.z)
        } else {
            (5, -d.x, -d.y, a.z)
        };
        (face, s / major, t / major)
    }

    #[test]
    fn faces_match_the_layout_gpus_expect() {
        for face in 0..6 {
            for (s, t) in [(0.0, 0.0), (0.5, -0.25), (-0.75, 0.6)] {
                let (found, s2, t2) = gpu_lookup(face_direction(face, s, t));
                assert_eq!(found, face);
                assert!((s - s2).abs() < 1e-5 && (t - t2).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn triangles_face_outwards() {
        let mut bake = GroundBake::new(4);
        while !bake.step(&Generator::new(PlanetKind::Ice, 1)) {}
        for step in [1, 2] {
            let indices = sphere_indices(4, step);
            assert_eq!(indices.len(), 6 * 2 * 3 * (4 / usize::from(step)).pow(2));
            for triangle in indices.chunks_exact(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|i| Vec3::from(bake.corners[usize::from(triangle[i])]));
                assert!((b - a).cross(c - a).dot(a) > 0.0);
            }
        }
    }

    #[test]
    fn textures_hold_every_smaller_copy() {
        let maps = surface_maps(&Generator::new(PlanetKind::Ice, 1), 8);
        let expected = 6 * (64 + 16 + 4 + 1) * 4;
        assert_eq!(maps.colour.data.len(), expected);
        assert_eq!(maps.normal.data.len(), expected);
        assert_eq!(maps.colour.levels(), 4);
    }

    #[test]
    fn the_srgb_table_gives_exact_bytes() {
        let table = SrgbTable::new();
        let near_changes = table
            .starts
            .iter()
            .flat_map(|start| (0..20).map(|step| (start.to_bits() + step).saturating_sub(10)));
        let everywhere = (0..=1.0_f32.to_bits()).step_by(9973);
        for bits in near_changes.chain(everywhere) {
            let value = f32::from_bits(bits).min(1.0);
            assert_eq!(
                table.encode(value),
                to_byte(linear_to_srgb(value)),
                "{value}"
            );
        }
    }

    /// Guards against a change that silently redraws the planets of existing campaigns, and
    /// against platforms disagreeing. Update the values only when the look changes on purpose.
    #[test]
    fn planets_match_their_recorded_checksums() {
        let checksums = PlanetKind::ALL.map(|kind| {
            let maps = surface_maps(&Generator::new(kind, 42), 16);
            [maps.colour, maps.normal]
                .into_iter()
                .flat_map(|map| map.data)
                .fold(0x811c_9dc5_u32, |hash, byte| {
                    (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
                })
        });
        assert_eq!(
            checksums,
            [
                3_533_925_425,
                2_881_864_618,
                1_435_628_403,
                2_087_836_676,
                751_502_789
            ]
        );
    }
}
