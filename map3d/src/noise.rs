//! Seeded 3D noise.
//!
//! It uses only integer hashing and basic float arithmetic, so a seed gives the same values
//! natively and in every browser.

use glam::{IVec3, Vec3};

#[derive(Debug, Clone, Copy)]
pub struct Noise {
    seed: u32,
}

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self { seed }
    }

    /// An independent noise field derived from the same seed.
    pub fn layer(self, index: u32) -> Self {
        Self::new(mix(self.seed ^ index.wrapping_mul(0x9e37_79b9)))
    }

    /// Gradient noise, roughly between -1 and 1.
    pub fn gradient(self, p: Vec3, memory: &mut Memory) -> f32 {
        let floor = p.floor();
        let f = p - floor;
        let g = f - Vec3::ONE;
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let corners = memory.corners(self.seed, floor.as_ivec3());

        // All eight corners at once, which compilers turn into a few wide instructions.
        let x = [f.x, f.x, f.x, f.x, g.x, g.x, g.x, g.x];
        let y = [f.y, f.y, g.y, g.y, f.y, f.y, g.y, g.y];
        let z = [f.z, g.z, f.z, g.z, f.z, g.z, f.z, g.z];
        let c: [f32; 8] = std::array::from_fn(|i| {
            corners.x[i] * x[i] + corners.y[i] * y[i] + corners.z[i] * z[i]
        });
        let c: [f32; 4] = std::array::from_fn(|i| lerp(c[i], c[i + 4], u.x));
        let c: [f32; 2] = std::array::from_fn(|i| lerp(c[i], c[i + 2], u.y));
        lerp(c[0], c[1], u.z)
    }

    /// Several octaves of gradient noise, roughly between -1 and 1.
    pub fn fbm(self, p: Vec3, octaves: u32, memory: &mut Memory) -> f32 {
        self.octaves(p, octaves, memory, |value| value)
    }

    /// Like [`Self::fbm`], but shaped into sharp ridges, between about 0 and 1.
    pub fn ridged(self, p: Vec3, octaves: u32, memory: &mut Memory) -> f32 {
        self.octaves(p, octaves, memory, |value| {
            let ridge = 1.0 - value.abs();
            ridge * ridge
        })
    }

    fn octaves(
        self,
        mut p: Vec3,
        octaves: u32,
        memory: &mut Memory,
        shape: impl Fn(f32) -> f32,
    ) -> f32 {
        let (mut sum, mut total, mut amplitude) = (0.0, 0.0, 1.0);
        for octave in 0..octaves {
            sum += amplitude * shape(self.layer(octave).gradient(p, memory));
            total += amplitude;
            amplitude *= 0.5;
            // Not a whole number, so that the grids of two octaves never line up.
            p = p * 2.03 + Vec3::splat(17.3);
        }
        sum / total
    }

    /// Distance to the nearest and second nearest of a set of scattered points, plus a random
    /// value between 0 and 1 for the nearest one.
    pub fn cells(self, p: Vec3, memory: &mut Memory) -> (f32, f32, f32) {
        let floor = p.floor();
        let f = p - floor;
        let points = memory.points(self.seed, floor.as_ivec3());
        let (mut nearest, mut second, mut id) = (f32::MAX, f32::MAX, 0);
        let gap = |step: i32, f: f32| match step {
            0 => 0.0,
            -1 => f * f,
            _ => (1.0 - f) * (1.0 - f),
        };
        let gaps = |f: f32| STEPS.map(|step| gap(step, f));
        let (gaps_x, gaps_y, gaps_z) = (gaps(f.x), gaps(f.y), gaps(f.z));
        for (index, (place, hash)) in points.places.iter().enumerate() {
            // Most points are too far away to matter and can be skipped. A little slack, so that
            // rounding never skips a point that counts.
            let gap = gaps_x[index / 9] + gaps_y[index / 3 % 3] + gaps_z[index % 3];
            if gap > second * 1.0001 {
                continue;
            }
            let distance = (*place - f).length_squared();
            if distance < nearest {
                (second, nearest, id) = (nearest, distance, *hash);
            } else if distance < second {
                second = distance;
            }
        }
        (nearest.sqrt(), second.sqrt(), unit(mix(id)))
    }
}

/// Steps to neighbouring grid cells. The middle first, because it nearly always holds a close
/// point.
const STEPS: [i32; 3] = [0, -1, 1];

/// Remembers the grid cells that the last point fell into, because the next point is mostly in
/// the same ones. It only saves time and never changes a result.
///
/// Each time noise is read takes the next place in the memory, so it works best when every point
/// reads the same noise in the same order, after a [`Self::restart`].
#[derive(Debug, Default)]
pub struct Memory {
    corners: Vec<Corners>,
    next_corners: usize,
    points: Vec<Points>,
    next_points: usize,
}

/// The directions at the corners of a grid cell. The last axis changes fastest.
#[derive(Debug)]
struct Corners {
    seed: u32,
    cell: IVec3,
    x: [f32; 8],
    y: [f32; 8],
    z: [f32; 8],
}

/// The scattered points in and around a grid cell, with their hashes.
#[derive(Debug)]
struct Points {
    seed: u32,
    cell: IVec3,
    places: [(Vec3, u32); 27],
}

impl Memory {
    /// Call before each new point.
    pub fn restart(&mut self) {
        (self.next_corners, self.next_points) = (0, 0);
    }

    fn corners(&mut self, seed: u32, cell: IVec3) -> &Corners {
        let place = self.next_corners;
        self.next_corners += 1;
        let fits = |known: &Corners| known.seed == seed && known.cell == cell;
        recall(&mut self.corners, place, fits, || Corners::new(seed, cell))
    }

    fn points(&mut self, seed: u32, cell: IVec3) -> &Points {
        let place = self.next_points;
        self.next_points += 1;
        let fits = |known: &Points| known.seed == seed && known.cell == cell;
        recall(&mut self.points, place, fits, || Points::new(seed, cell))
    }
}

/// What is at a place in the memory, made again if it is not what is needed.
fn recall<T>(
    known: &mut Vec<T>,
    place: usize,
    fits: impl Fn(&T) -> bool,
    make: impl Fn() -> T,
) -> &T {
    match known.get(place) {
        None => known.push(make()),
        Some(found) if !fits(found) => known[place] = make(),
        Some(_) => {}
    }
    &known[place]
}

impl Corners {
    fn new(seed: u32, cell: IVec3) -> Self {
        // The twelve directions from a cube's centre to its edges.
        const DIRECTIONS: [[f32; 3]; 12] = [
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [1.0, -1.0, 0.0],
            [-1.0, -1.0, 0.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
            [1.0, 0.0, -1.0],
            [-1.0, 0.0, -1.0],
            [0.0, 1.0, 1.0],
            [0.0, -1.0, 1.0],
            [0.0, 1.0, -1.0],
            [0.0, -1.0, -1.0],
        ];
        let hashes = hashes(seed, cell, [0, 1]);
        let directions: [[f32; 3]; 8] = std::array::from_fn(|index| {
            let hash = hashes[index >> 2][index >> 1 & 1][index & 1];
            DIRECTIONS[(hash % 12) as usize]
        });
        Self {
            seed,
            cell,
            x: directions.map(|direction| direction[0]),
            y: directions.map(|direction| direction[1]),
            z: directions.map(|direction| direction[2]),
        }
    }
}

impl Points {
    fn new(seed: u32, cell: IVec3) -> Self {
        let hashes = hashes(seed, cell, STEPS);
        let places = std::array::from_fn(|index| {
            let [x, y, z] = [index / 9, index / 3 % 3, index % 3];
            let step = IVec3::new(STEPS[x], STEPS[y], STEPS[z]);
            let hash = hashes[x][y][z];
            let jitter = Vec3::new(
                unit(hash),
                unit(mix(hash ^ 0x51ab_3c1d)),
                unit(mix(hash ^ 0x2f8e_9b47)),
            );
            (step.as_vec3() + jitter, hash)
        });
        Self { seed, cell, places }
    }
}

/// Hashes of the cells that are these steps away along each axis. Neighbours share most of their
/// hash, so it is worked out one axis at a time.
fn hashes<const N: usize>(seed: u32, cell: IVec3, steps: [i32; N]) -> [[[u32; N]; N]; N] {
    steps.map(|x| {
        let hash = absorb(seed, cell.x + x);
        steps.map(|y| {
            let hash = absorb(hash, cell.y + y);
            steps.map(|z| absorb(hash, cell.z + z))
        })
    })
}

/// Adds one coordinate to a hash.
fn absorb(hash: u32, value: i32) -> u32 {
    mix(hash ^ (value as u32).wrapping_mul(0x85eb_ca6b))
}
/// Scrambles the bits of a number (the finaliser of MurmurHash3).
pub fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x85eb_ca6b);
    value ^= value >> 13;
    value = value.wrapping_mul(0xc2b2_ae35);
    value ^ (value >> 16)
}

/// Turns a hash into a number from 0 up to 1.
pub fn unit(hash: u32) -> f32 {
    (hash >> 8) as f32 / (1 << 24) as f32
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 below `low`, 1 above `high` and a smooth curve in between.
pub fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
