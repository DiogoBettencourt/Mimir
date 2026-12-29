//! The shape of the galaxy: how many systems there are in each cubic light year.
//!
//! A map seen from above holds the disc with its arms, and simple formulas add the height of the
//! disc and the bulge in the middle. The same map paints the haze behind the stars, so the light
//! and the stars are always in the same places.

use glam::DVec3;

use crate::{
    address::{Cell, WIDTH},
    exact::{exp, ln, mix, sin_cos},
};

/// Points along each side of the map, so one of them is 256 light years wide.
pub const MAP: usize = 512;
/// Above and below this many light years, the disc has no stars.
pub const DISC: f32 = 2600.0;
/// Half of the length, height and width of the bulge, in light years.
pub const BULGE: [f32; 3] = [11_000.0, 5_200.0, 6_000.0];
/// Systems in a cubic light year in the middle of the bulge, and in the disc where the map says 1.
const BULGE_PEAK: f32 = 0.785;
const DISC_PEAK: f32 = 0.0684;
/// How far from the middle the disc ends, in light years.
const EDGE: (f64, f64) = (41_000.0, 55_000.0);

pub struct Shape {
    /// The disc from above, row by row along `z`.
    pub disc: Vec<f32>,
    /// The highest values: first within one point and its neighbours, then for squares that are
    /// twice as wide each time, up to the whole map.
    highest: Vec<Vec<f32>>,
}

impl Default for Shape {
    fn default() -> Self {
        Self::new()
    }
}

impl Shape {
    pub fn new() -> Self {
        let place = |index: usize| (index as f64 + 0.5) * (WIDTH / MAP as f64) - WIDTH / 2.0;
        let disc: Vec<f32> = (0..MAP * MAP)
            .map(|index| disc_at(place(index % MAP), place(index / MAP)) as f32)
            .collect();
        let at = |x: usize, z: usize| disc[z.min(MAP - 1) * MAP + x.min(MAP - 1)];
        // A place between two points gets some of both, so neighbours count too.
        let around = |x: usize, z: usize| {
            let rows = z.saturating_sub(1)..=z + 1;
            rows.flat_map(|z| [at(x.saturating_sub(1), z), at(x, z), at(x + 1, z)])
                .fold(0.0, f32::max)
        };
        let mut highest: Vec<Vec<f32>> = vec![
            (0..MAP * MAP)
                .map(|index| around(index % MAP, index / MAP))
                .collect(),
        ];
        let mut width = MAP;
        while width > 1 {
            let finer = &highest[highest.len() - 1];
            let half = width / 2;
            let square = |index: usize| {
                let first = index / half * 2 * width + index % half * 2;
                [first, first + 1, first + width, first + width + 1]
                    .into_iter()
                    .fold(0.0, |most, one| finer[one].max(most))
            };
            let coarser = (0..half * half).map(square).collect();
            highest.push(coarser);
            width = half;
        }
        Self { disc, highest }
    }

    /// Systems in a cubic light year.
    #[inline(always)]
    pub fn density(&self, x: f32, y: f32, z: f32) -> f32 {
        self.disc_density(x, z) * DISC_PEAK * height(y) + BULGE_PEAK * bulge(x, y, z)
    }

    /// Between the points of the map.
    #[inline(always)]
    fn disc_density(&self, x: f32, z: f32) -> f32 {
        const STEP: f32 = (MAP as f64 / WIDTH) as f32;
        const LAST: f32 = MAP as f32 - 1.001;
        let across = (x * STEP + (MAP as f32 / 2.0 - 0.5)).clamp(0.0, LAST);
        let along = (z * STEP + (MAP as f32 / 2.0 - 0.5)).clamp(0.0, LAST);
        let (column, row) = (across as usize, along as usize);
        let (right, down) = (across - column as f32, along - row as f32);
        let first = row * MAP + column;
        let Some(&[a, b]) = self.disc[first..].first_chunk() else {
            return 0.0;
        };
        let Some(&[c, d]) = self.disc[first + MAP..].first_chunk() else {
            return 0.0;
        };
        let (above, below) = (a + (b - a) * right, c + (d - c) * right);
        above + (below - above) * down
    }

    /// A density that no place in a cube exceeds. It is 0 only for a cube without stars.
    #[inline(always)]
    pub fn most(&self, cell: Cell) -> f32 {
        let level = cell.level();
        let [x, _, z] = cell.place();
        // Level 9 has cubes as wide as a point of the map.
        let (shrink, table) = match level {
            0..=9 => (0, 9 - usize::from(level)),
            _ => (level - 9, 0),
        };
        let width = MAP >> table;
        let disc = self.highest[table][(z >> shrink) as usize * width + (x >> shrink) as usize];
        most_with(disc, cell)
    }

    /// Where the stars of a view are likely to be: the middle of a cube, which says enough for the
    /// small ones.
    #[inline(always)]
    pub fn middle(&self, cell: Cell) -> f32 {
        let middle: DVec3 = cell.corner() + cell.side() / 2.0;
        self.density(middle.x as f32, middle.y as f32, middle.z as f32)
    }
}

/// A density that no place in a cube exceeds, where the map says at most `disc`.
#[inline(always)]
pub fn most_with(disc: f32, cell: Cell) -> f32 {
    let corner = cell.corner().as_vec3();
    let side = cell.side() as f32;
    // The place in the cube that is closest to the middle, on each axis.
    let near = corner.to_array().map(|low| {
        let high = low + side;
        if low > 0.0 {
            low
        } else if high < 0.0 {
            -high
        } else {
            0.0
        }
    });
    disc * DISC_PEAK * height(near[1]) + BULGE_PEAK * bulge(near[0], near[1], near[2])
}

/// The most that the map says in each of 64 by 64 columns, in steps of a fiftieth, rounded up.
/// Whoever only needs to know that does not have to make the map.
pub const COLUMNS: &[u8; 4096] = include_bytes!("columns.bin");

/// What [`COLUMNS`] has to be.
#[cfg(test)]
pub fn columns(shape: &Shape) -> Vec<u8> {
    let steps = |most: &f32| (most * crate::ranks::STEPS).ceil();
    let columns = shape.highest[3].iter().map(steps);
    columns
        .map(|one| u8::try_from(one as u32).expect("the steps are too small"))
        .collect()
}

/// How the disc thins out above and below, from 1 to 0.
#[inline(always)]
fn height(y: f32) -> f32 {
    let share = y / DISC;
    let left = (1.0 - share * share).max(0.0);
    left * left * left * left
}

/// The bulge, from 1 in the middle to 0 at its edge.
#[inline(always)]
fn bulge(x: f32, y: f32, z: f32) -> f32 {
    let [length, tall, wide] = BULGE;
    let (x, y, z) = (x / length, y / tall, z / wide);
    let square = x * x + y * y + z * z;
    let left = (1.0 - square).max(0.0);
    left * left * left / (1.0 + 55.0 * square)
}

/// The disc from above, about 1 where it is dense.
fn disc_at(x: f64, z: f64) -> f64 {
    let far = (x * x + z * z).sqrt().max(1.0);
    if far > EDGE.1 {
        return 0.0;
    }
    // Noise bends the arms and breaks them up.
    let bend = clouds(x / 9000.0, z / 9000.0, 4, 11) - 0.5;
    let turn = ln(far / 9500.0) * 3.4 + bend * 1.9;
    let (sin, cos) = sin_cos(turn + 0.35);
    let across = (x * cos + z * sin) / far;
    let twice = 2.0 * across * across - 1.0;
    let ridge = |strength: f64| {
        let square = strength * strength;
        square * square * strength
    };
    // Two arms begin at the ends of the bar, and two weaker ones between them.
    let main = ridge((1.0 + twice) / 2.0);
    let weak = ridge((1.0 - twice) / 2.0);
    let patches = 0.35 + 1.3 * clouds(x / 2600.0, z / 2600.0, 4, 23);
    let arms = (main * 2.3 + weak * 1.15) * patches;
    let edge = ((EDGE.1 - far) / (EDGE.1 - EDGE.0)).min(1.0);
    let edge = edge * edge * (3.0 - 2.0 * edge);
    // The bulge takes the place of the disc in the middle.
    let hollow = 1.0 - 0.8 * exp(-(far / 5200.0) * (far / 5200.0));
    exp(-far / 13_500.0) * 2.4 * (0.3 + arms) * hollow * edge
}

/// Soft noise from 0 to 1, with finer noise added to it.
fn clouds(x: f64, z: f64, layers: u32, seed: u64) -> f64 {
    let (mut sum, mut most, mut weight, mut scale) = (0.0, 0.0, 1.0, 1.0);
    for layer in 0..layers {
        sum += weight * noise(x * scale, z * scale, seed + u64::from(layer));
        most += weight;
        weight *= 0.55;
        scale *= 2.07;
    }
    sum / most
}

fn noise(x: f64, z: f64, seed: u64) -> f64 {
    let (left, top) = (x.floor(), z.floor());
    let soft = |share: f64| share * share * (3.0 - 2.0 * share);
    let (across, along) = (soft(x - left), soft(z - top));
    let corner = |right: i64, down: i64| {
        let (x, z) = ((left as i64 + right) as u64, (top as i64 + down) as u64);
        let random = mix(mix(x ^ seed << 48).wrapping_add(z));
        (random >> 40) as f64 / 16_777_216.0
    };
    let above = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * across;
    let below = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * across;
    above + (below - above) * along
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::IVec3;

    #[test]
    fn no_place_in_a_cube_has_more_stars_than_its_most() {
        let shape = Shape::new();
        for number in 0..40_000_u64 {
            let random = mix(number);
            let level = (random % 14) as u8;
            let middle = 1 << level >> 1;
            // Most of the galaxy is flat, so look close to its plane.
            let place = [20, 34, 48].map(|shift| (random >> shift) as i32 & ((1 << level) - 1));
            let height = (middle + place[1] % (level as i32 + 2) - level as i32 / 2)
                .clamp(0, (1 << level) - 1);
            let cell = Cell::new(level, IVec3::new(place[0], height, place[2])).unwrap();
            let most = shape.most(cell);
            for point in 0..8 {
                let random = mix(random ^ point);
                let share = |shift: u32| (random >> shift & 0xFFFF) as f64 / 65_536.0;
                let place =
                    cell.corner() + DVec3::new(share(0), share(16), share(32)) * cell.side();
                let place = place.as_vec3();
                let density = shape.density(place.x, place.y, place.z);
                assert!(density <= most * 1.0001, "{cell:?}: {density} > {most}");
            }
        }
    }

    #[test]
    fn it_is_a_flat_disc_with_a_dense_middle() {
        let shape = Shape::new();
        let middle = shape.density(0.0, 0.0, 0.0);
        assert!(middle > 0.4, "{middle}");
        let ring: f32 = (0..64)
            .map(|step| {
                let (sin, cos) = (step as f32 * 0.0982).sin_cos();
                shape.density(26_000.0 * cos, 0.0, 26_000.0 * sin)
            })
            .sum::<f32>()
            / 64.0;
        assert!((0.002..0.05).contains(&ring), "{ring}");
        assert_eq!(shape.density(26_000.0, 3000.0, 0.0), 0.0);
        assert_eq!(shape.density(60_000.0, 0.0, 0.0), 0.0);
    }
}
