//! Makes the stars of a cube, always the same ones.

use std::sync::LazyLock;

use glam::DVec3;

use crate::{
    address::{Address, Cell},
    exact::{mix, share},
    shape::Shape,
};

/// A cube holds this many stars of its own level for each system in a cubic light year. It is the
/// same for all levels: a cube that is twice as wide has eight times the room, and its stars are
/// eight times as rare.
const ROOM: f32 = 4096.0 * 0.875;
/// Up to this level, the density differs so much within a cube that each star is checked. Deeper
/// cubes are so small that one density is enough, which is much faster.
const CHECKED: u8 = 9;
/// How much longer it takes to check a star than to make it, and to begin with a cube.
const CHECK: u64 = 4;
const CUBE: u64 = 16;
/// Added to the seed for each star.
const STRIDE: u64 = 0x9E37_79B9_7F4A_7C15;

/// A star in the eight bytes that also go to the graphics chip: its place in the cube, how bright
/// it is for its level, and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packed(pub [u32; 2]);

impl Packed {
    /// Its place in the cube on each axis, from 0 to 1.
    #[inline(always)]
    pub fn share(self) -> [f32; 3] {
        let Self([first, second]) = self;
        [first & 0xFFFF, first >> 16, second & 0xFFFF].map(|one| (one as f32 + 0.5) / 65_536.0)
    }

    /// From 1 to 255. A star with 255 gives four times as much light as one with 0 would.
    #[inline(always)]
    pub fn light(self) -> u8 {
        (self.0[1] >> 16) as u8
    }

    /// Picks the kind of star.
    #[inline(always)]
    pub fn kind(self) -> u8 {
        (self.0[1] >> 24) as u8
    }

    pub fn position(self, cell: Cell) -> DVec3 {
        cell.corner() + DVec3::from_array(self.share().map(f64::from)) * cell.side()
    }
}

/// How many stars a cube may have, and how likely each of them exists.
#[derive(Clone, Copy)]
struct Plan {
    count: u32,
    seed: u64,
    /// The density at which a star always exists, or 0 if all of them do.
    most: f32,
}

#[inline(always)]
fn plan(shape: &Shape, cell: Cell) -> Plan {
    let seed = cell.seed();
    let checked = cell.level() <= CHECKED;
    let density = match checked {
        true => shape.most(cell),
        false => shape.middle(cell),
    };
    Plan {
        count: count(density * ROOM, mix(seed ^ 1)),
        seed,
        most: if checked { density } else { 0.0 },
    }
}

/// How many there are where `mean` are expected, as if each was thrown there at random.
#[inline(always)]
fn count(mean: f32, random: u64) -> u32 {
    if mean <= 0.0 {
        return 0;
    }
    if mean < 12.0 {
        // Poisson's distribution, one number after the other.
        let (mut left, mut sum) = (share(random), 0);
        let mut chance = none(mean);
        while left >= chance && sum < 60 {
            left -= chance;
            sum += 1;
            chance *= mean / sum as f32;
        }
        return sum;
    }
    // Four dice added up are close enough to it for larger numbers.
    let dice = (0..4).map(|die| (random >> (16 * die) & 0xFFFF) as u32);
    let sum = dice.sum::<u32>() as f32 / 65_536.0 - 2.0;
    let count = mean + sum * (3.0 * mean).sqrt() + 0.5;
    (count.max(0.0) as u32).min(u32::from(u16::MAX))
}

/// How many stars a cube has at most if its density is never above this one.
pub fn most_of(density: f32) -> u32 {
    /// The most for each eighth below 12, where the numbers follow Poisson. It takes long to find
    /// out, and it is needed often.
    static FEW: LazyLock<Vec<u32>> = LazyLock::new(|| {
        let most = |step: u16| count(f32::from(step) / 8.0, u64::MAX) + 1;
        (0..=96).map(most).collect()
    });
    let mean = density * ROOM;
    if mean <= 0.0 {
        return 0;
    }
    match FEW.get((mean * 8.0).ceil() as usize) {
        // Just below 12, so that it is not counted with dice.
        Some(few) if mean < 11.875 => *few,
        // The four dice are below 2 in total, and more than that would be below the limit too.
        _ => (mean + 2.0 * (3.0 * mean).sqrt()) as u32 + 2,
    }
}

/// The chance that there are none: `exp(-mean)`, for a mean below 12. Counting the whole galaxy
/// takes this billions of times, and a short sum that is squared four times is much faster than
/// the exact function.
#[inline(always)]
fn none(mean: f32) -> f32 {
    let part = mean * (-1.0 / 16.0);
    let sum = 1.0 / 24.0 + part * (1.0 / 120.0 + part * (1.0 / 720.0));
    let sum = 1.0 + part * (1.0 + part * (0.5 + part * (1.0 / 6.0 + part * sum)));
    let square = sum * sum;
    let square = square * square;
    let square = square * square;
    square * square
}

/// A star that a cube may have, and the random number that it comes from.
#[inline(always)]
fn candidate(seed: u64, index: u32) -> (Packed, u64) {
    let random = mix(seed.wrapping_add(STRIDE.wrapping_mul(u64::from(index) + 1)));
    let more = (random ^ random >> 32).wrapping_mul(STRIDE);
    let light = ((more >> 48) as u32 & 0xFF).max(1);
    let look = (more >> 56) as u32 & 0xFF;
    let look = look << 24 | light << 16;
    let packed = Packed([random as u32, (random >> 32) as u32 & 0xFFFF | look]);
    (packed, random)
}

#[inline(always)]
fn star(plan: &Plan, shape: &Shape, cell: Cell, corner: [f32; 3], index: u32) -> Option<Packed> {
    let (packed, random) = candidate(plan.seed, index);
    if plan.most > 0.0 {
        let side = cell.side() as f32;
        let [x, y, z] = packed.share();
        let [left, low, front] = corner;
        let density = shape.density(left + x * side, low + y * side, front + z * side);
        let chance = (random >> 48) as f32 / 65_536.0;
        if chance * plan.most >= density {
            return None;
        }
    }
    Some(packed)
}

/// Calls `each` with every star of a cube, but not those of the cubes inside it. Returns how much
/// work that was, compared to a star that is not checked.
#[inline(always)]
pub fn stars(shape: &Shape, cell: Cell, mut each: impl FnMut(u16, Packed)) -> u64 {
    let plan = plan(shape, cell);
    let corner = cell.corner().as_vec3().to_array();
    for index in 0..plan.count {
        if let Some(star) = star(&plan, shape, cell, corner, index) {
            each(index as u16, star);
        }
    }
    let one = if plan.most > 0.0 { CHECK } else { 1 };
    CUBE + one * u64::from(plan.count)
}

/// About how many stars a cube has, without making them.
#[inline(always)]
pub fn expected(shape: &Shape, cell: Cell) -> f32 {
    shape.middle(cell) * ROOM
}

/// How many stars a cube has, without those of the cubes inside it.
pub fn number(shape: &Shape, cell: Cell) -> u32 {
    let plan = plan(shape, cell);
    if plan.most == 0.0 {
        return plan.count;
    }
    let mut number = 0;
    stars(shape, cell, |_, _| number += 1);
    number
}

/// The star with this address, if there is one. It does not need any other star.
pub fn find(shape: &Shape, address: Address) -> Option<Packed> {
    let Address { cell, index } = address;
    let plan = plan(shape, cell);
    let corner = cell.corner().as_vec3().to_array();
    (u32::from(index) < plan.count)
        .then(|| star(&plan, shape, cell, corner, u32::from(index)))
        .flatten()
}

/// The address of a star that is known to be in this cube. It only compares, which is much faster
/// than making the stars.
pub fn address_of(shape: &Shape, cell: Cell, star: Packed) -> Option<Address> {
    let plan = plan(shape, cell);
    let index = (0..plan.count).find(|index| candidate(plan.seed, *index).0 == star)?;
    Some(Address {
        cell,
        index: index as u16,
    })
}

/// Where a system would be, without checking that it exists. This needs no map of the galaxy.
pub fn position(address: Address) -> DVec3 {
    let random = address
        .cell
        .seed()
        .wrapping_add(STRIDE.wrapping_mul(u64::from(address.index) + 1));
    let random = mix(random);
    Packed([random as u32, (random >> 32) as u32 & 0xFFFF]).position(address.cell)
}

/// A number that changes when any part of the galaxy does. It looks at a few thousand stars.
pub fn fingerprint(shape: &Shape) -> u64 {
    let mut sum = 0;
    let mut cell = Cell::ALL;
    loop {
        stars(shape, cell, |index, star| {
            let [first, second] = star.0.map(u64::from);
            sum = mix(sum ^ (first << 32 | second)).wrapping_add(u64::from(index));
        });
        if cell.level() == crate::address::DEEPEST {
            return sum;
        }
        let most = |cell: &Cell| shape.middle(*cell);
        let parts = cell.parts().into_iter();
        cell = parts
            .max_by(|a, b| most(a).total_cmp(&most(b)))
            .unwrap_or(cell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::DEEPEST;

    /// Cubes on the way from the whole galaxy down to a few places in it.
    fn cubes() -> Vec<Cell> {
        let places = [
            DVec3::new(900.0, 40.0, -300.0),
            DVec3::new(-24_100.0, -12.0, 8_000.0),
            DVec3::new(30_000.0, 600.0, 21_000.0),
        ];
        let levels = 0..=DEEPEST;
        levels
            .flat_map(|level| places.map(|place| Cell::around(level, place).unwrap()))
            .collect()
    }

    #[test]
    fn every_star_can_be_found_by_its_address() {
        let shape = Shape::new();
        for cell in cubes() {
            let mut last = None;
            stars(&shape, cell, |index, star| {
                let address = Address { cell, index };
                assert_eq!(find(&shape, address), Some(star));
                assert_eq!(position(address), star.position(cell));
                assert!(star.light() > 0);
                last = Some(index);
            });
            let after = last.map_or(0, |last| last.saturating_add(1));
            if after == 0 {
                assert_eq!(number(&shape, cell), 0);
            }
            assert_eq!(
                find(
                    &shape,
                    Address {
                        cell,
                        index: 65_535
                    }
                ),
                None
            );
        }
    }

    #[test]
    fn the_numbers_of_stars_follow_the_density() {
        for mean in [0.02_f32, 0.7, 5.0, 11.9, 12.1, 40.0, 900.0] {
            let tries = 60_000_u64;
            let counts = (0..tries).map(|one| f64::from(count(mean, mix(one ^ 77))));
            let counts: Vec<_> = counts.collect();
            let average = counts.iter().sum::<f64>() / tries as f64;
            let spread = counts.iter().map(|one| (one - average) * (one - average));
            let spread = spread.sum::<f64>() / tries as f64;
            let mean = f64::from(mean);
            assert!(
                (average - mean).abs() < 0.02 * mean.max(1.0),
                "{average}, not {mean}"
            );
            assert!((spread / mean - 1.0).abs() < 0.1, "{spread}, not {mean}");
        }
    }

    #[test]
    fn the_short_sum_is_close_enough() {
        for step in 0..1200_u16 {
            let mean = f32::from(step) / 100.0;
            assert!((none(mean) / (-mean).exp() - 1.0).abs() < 1e-3, "{mean}");
        }
    }

    /// Players keep addresses, so a system must never move. If this fails, a change to the
    /// generator has moved all of them. The page shows the same number, worked out in the browser.
    #[test]
    fn the_galaxy_is_still_the_same() {
        assert_eq!(fingerprint(&Shape::new()), 3_461_467_692_493_142_894);
    }
}
