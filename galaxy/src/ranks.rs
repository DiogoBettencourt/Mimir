//! Numbers all systems, so that names can count them.
//!
//! An address says where a system is, and most addresses have no star. This finds a number for
//! each system that is not much larger than the number of systems, and the address of each number,
//! without making any stars: every part of space gets as many numbers as it could need. The larger
//! the cubes of a system, the brighter it is, and those are counted first, for shorter names.

use std::sync::LazyLock;

use glam::IVec3;

use crate::{
    address::{Address, Cell, DEEPEST},
    shape::{COLUMNS, most_with},
    stars::most_of,
};

/// How far a system can be seen, which decides how long its name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Levels 0 to 5: a few hundred thousand systems, which can be seen across the galaxy.
    Great,
    /// Levels 6 to 8.
    Bright,
    /// Levels 9 to 13: nearly all of them.
    Faint,
}

/// The first level of the bright systems. A cube of it stands on one column of the map.
const BRIGHT: u8 = 6;
/// The first level of the faint ones.
const FAINT: u8 = 9;
/// Cubes of all levels in one cube: of the first three from it, and of the first five.
const IN_BRIGHT: u64 = 1 + 8 + 64;
const IN_FAINT: u64 = (8_u64.pow(5) - 1) / 7;
/// Cubes of the first faint level next to each other in a column.
const FLOOR: u64 = 64;
/// How many of them lie above the middle of the galaxy where there are stars. As many lie below.
const FLOORS: usize = 21;
/// The same for cubes of the first bright level.
const STOREYS: usize = 3;
/// Cubes of the levels before the bright ones.
const LARGE: usize = (8_usize.pow(BRIGHT as u32) - 1) / 7;

struct Ranks {
    /// Where the numbers of each cube, or of each group of cubes, begin. One more at the end.
    great: Vec<u32>,
    bright: Vec<u32>,
    columns: Vec<u64>,
    /// Numbers for one cube on each floor of a column, added up from the middle outwards.
    floors: Vec<u32>,
}

/// Numbers for the cubes of the first level below `level`, and then all levels up to there.
fn before(level: u8) -> u64 {
    (8_u64.pow(level.into()) - 1) / 7
}

/// A place in a cube that is `depth` levels larger, as one number, and back.
fn inside([x, y, z]: [u32; 3], depth: u8) -> u64 {
    u64::from(x) << (2 * depth) | u64::from(y) << depth | u64::from(z)
}

fn outside(number: u64, depth: u8) -> [u32; 3] {
    let part = |shift: u8| (number >> shift) as u32 & ((1 << depth) - 1);
    [part(2 * depth), part(depth), part(0)]
}

/// A floor from the middle outwards, first above and then below, from its place among all of its
/// level, and back.
fn floor(y: u32, level: u8) -> usize {
    let middle = 1 << (level - 1);
    match y.checked_sub(middle) {
        Some(up) => 2 * up as usize,
        None => 2 * (middle - 1 - y) as usize + 1,
    }
}

fn height(floor: usize, level: u8) -> u32 {
    let (up, middle) = (floor as u32 / 2, 1 << (level - 1));
    if floor.is_multiple_of(2) {
        middle + up
    } else {
        middle - 1 - up
    }
}

impl Ranks {
    fn new() -> Self {
        fn sum<T: Copy + From<u8> + std::ops::AddAssign>(each: impl Iterator<Item = T>) -> Vec<T> {
            let mut sum = T::from(0);
            let mut all = vec![sum];
            for one in each {
                sum += one;
                all.push(sum);
            }
            all
        }
        // The densest column that a cube of a large level stands on.
        let mut densest = vec![COLUMNS.map(|one| f32::from(one) / STEPS).to_vec()];
        for level in (0..BRIGHT).rev() {
            let (finer, width) = (&densest[0], 1 << level);
            let square = |index: usize| {
                let first = index / width * 4 * width + index % width * 2;
                let four = [0, 1, 2 * width, 2 * width + 1];
                four.into_iter()
                    .map(|one| finer[first + one])
                    .fold(0.0, f32::max)
            };
            densest.insert(0, (0..width * width).map(square).collect());
        }
        let most = |level: u8, [x, y, z]: [u32; 3]| {
            let shift = level.saturating_sub(BRIGHT);
            let columns = &densest[usize::from(level.min(BRIGHT))];
            let disc = columns[((z >> shift << level.min(BRIGHT)) + (x >> shift)) as usize];
            let place = IVec3::new(x as i32, y as i32, z as i32);
            Cell::new(level, place).map_or(0, |cell| most_of(most_with(disc, cell)))
        };
        let large = (0..LARGE as u64).map(|number| {
            let level = level_of(number);
            most(level, outside(number - before(level), level))
        });
        let blocks = COLUMNS.len() * 2 * STOREYS;
        let bright = (0..blocks).map(|block| {
            let (column, storey) = (block / (2 * STOREYS), block % (2 * STOREYS));
            let [z, x] = [column / 64, column % 64].map(|one| one as u32);
            most(BRIGHT, [x, height(storey, BRIGHT), z])
        });
        let mut floors = Vec::with_capacity(COLUMNS.len() * (FLOORS + 1));
        let columns = COLUMNS.iter().enumerate().map(|(column, _)| {
            // The middle of the galaxy is at a corner of cubes, so the cube of a column that is
            // closest to it has as many as any.
            let [z, x] = [column / 64, column % 64].map(|one| one as u32);
            let closest = |one: u32| if one < 32 { one * 8 + 7 } else { one * 8 };
            let each = (0..FLOORS)
                .map(|floor| most(FAINT, [closest(x), height(2 * floor, FAINT), closest(z)]));
            let sums = sum(each);
            floors.extend(&sums);
            u64::from(sums[FLOORS]) * 2 * FLOOR * IN_FAINT
        });
        Self {
            great: sum(large),
            bright: sum(bright),
            columns: sum(columns),
            floors,
        }
    }
}

/// `COLUMNS` has this many steps for each 1 in the map of the disc.
pub const STEPS: f32 = 50.0;

/// The level of a cube among all of the large levels.
fn level_of(number: u64) -> u8 {
    (0..BRIGHT)
        .rfind(|level| before(*level) <= number)
        .unwrap_or(0)
}

static RANKS: LazyLock<Ranks> = LazyLock::new(Ranks::new);

/// The class of the systems of a cube, and the number of the first one. The others follow.
pub fn first(cell: Cell) -> (Class, u64) {
    let (ranks, level, place) = (&*RANKS, cell.level(), cell.place());
    if level < BRIGHT {
        let number = before(level) + inside(place, level);
        return (Class::Great, ranks.great[number as usize].into());
    }
    let depth = level - BRIGHT;
    let [x, _, z] = place.map(|one| one >> depth);
    let column = (z * 64 + x) as usize;
    let part = |depth: u8| inside(place.map(|one| one & ((1 << depth) - 1)), depth);
    if level < FAINT {
        let storey = floor(place[1] >> depth, BRIGHT).min(2 * STOREYS - 1);
        let block = column * 2 * STOREYS + storey;
        let [low, high] = [block, block + 1].map(|one| u64::from(ranks.bright[one]));
        let number = low * IN_BRIGHT + (before(depth) + part(depth)) * (high - low);
        return (Class::Bright, number);
    }
    let depth = level - FAINT;
    let [x, y, z] = place.map(|one| one >> depth);
    let on_floor = u64::from((z & 7) * 8 + (x & 7));
    let floor = floor(y, FAINT).min(2 * FLOORS - 1);
    let sums = &ranks.floors[column * (FLOORS + 1)..][floor / 2..];
    let each = u64::from(sums[1] - sums[0]);
    let cubes = u64::from(sums[0]) * 2 * FLOOR * IN_FAINT
        + ((floor as u64 % 2 * FLOOR + on_floor) * IN_FAINT + before(depth) + part(depth)) * each;
    (Class::Faint, ranks.columns[column] + cubes)
}

/// The address that a number belongs to, if any. There may still be no star.
pub fn address(class: Class, number: u64) -> Option<Address> {
    fn group<T: Copy + PartialOrd>(sums: &[T], number: T) -> Option<usize> {
        let after = sums.partition_point(|one| *one <= number);
        (after < sums.len()).then(|| after - 1)
    }
    let ranks = &*RANKS;
    let cell = |level: u8, place: [u32; 3]| {
        Cell::new(level, IVec3::from_array(place.map(|one| one as i32)))
    };
    // A cube below another one, by its number among all of them.
    let below = |level: u8, place: [u32; 3], number: u64| {
        let depth = (0..=DEEPEST - level).rfind(|depth| before(*depth) <= number)?;
        let part = outside(number - before(depth), depth);
        cell(
            level + depth,
            std::array::from_fn(|axis| place[axis] << depth | part[axis]),
        )
    };
    let (cell, index) = match class {
        Class::Great => {
            let number = u32::try_from(number).ok()?;
            let found = group(&ranks.great, number)?;
            let level = level_of(found as u64);
            let place = outside(found as u64 - before(level), level);
            (cell(level, place)?, u64::from(number - ranks.great[found]))
        }
        Class::Bright => {
            let block = group(&ranks.bright, u32::try_from(number / IN_BRIGHT).ok()?)?;
            let [low, high] = [block, block + 1].map(|one| u64::from(ranks.bright[one]));
            let rest = number - low * IN_BRIGHT;
            let (column, storey) = (block / (2 * STOREYS), block % (2 * STOREYS));
            let place = [column % 64, height(storey, BRIGHT) as usize, column / 64];
            let place = place.map(|one| one as u32);
            (
                below(BRIGHT, place, rest / (high - low))?,
                rest % (high - low),
            )
        }
        Class::Faint => {
            let column = group(&ranks.columns, number)?;
            let rest = number - ranks.columns[column];
            let sums = &ranks.floors[column * (FLOORS + 1)..][..=FLOORS];
            let pair = group(sums, (rest / (2 * FLOOR * IN_FAINT)) as u32)?;
            let each = u64::from(sums[pair + 1] - sums[pair]);
            let rest = rest - u64::from(sums[pair]) * 2 * FLOOR * IN_FAINT;
            let (cube, index) = (rest / each, rest % each);
            let (cube, deeper) = (cube / IN_FAINT, cube % IN_FAINT);
            let floor = 2 * pair + (cube / FLOOR) as usize;
            let place = [
                (column % 64) as u32 * 8 + (cube % 8) as u32,
                height(floor, FAINT),
                (column / 64) as u32 * 8 + (cube % FLOOR / 8) as u32,
            ];
            (below(FAINT, place, deeper)?, index)
        }
    };
    Some(Address {
        cell,
        index: index as u16,
    })
}

/// How many numbers there are.
pub fn count(class: Class) -> u64 {
    let ranks = &*RANKS;
    let last = |sums: &[u32]| u64::from(sums[sums.len() - 1]);
    match class {
        Class::Great => last(&ranks.great),
        Class::Bright => last(&ranks.bright) * IN_BRIGHT,
        Class::Faint => ranks.columns[ranks.columns.len() - 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        address::WIDTH,
        exact::mix,
        shape::{Shape, columns},
        stars::stars,
    };
    use glam::DVec3;

    /// If the shape of the galaxy ever changes, this writes the file again.
    #[test]
    fn the_file_of_columns_fits_the_galaxy() {
        let columns = columns(&Shape::new());
        if columns[..] != COLUMNS[..] {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/columns.bin");
            std::fs::write(path, columns).unwrap();
            panic!("The file was out of date. It is new now, so run the tests again.");
        }
    }

    #[test]
    fn every_system_has_a_number_of_its_own_that_leads_back() {
        let shape = Shape::new();
        let mut checked = [0, 0, 0];
        for number in 0..60_000_u64 {
            let random = mix(number);
            // Mostly where the stars are.
            let part = |shift: u32| (random >> shift & 0xFFFF) as f64 / 65_536.0 - 0.5;
            let wide = [0.8, 0.1, 0.04][(random >> 62) as usize % 3];
            let tall = if number % 3 == 0 { 9000.0 } else { 1500.0 };
            let place = DVec3::new(
                part(0) * WIDTH * wide,
                part(16) * tall,
                part(32) * WIDTH * wide,
            );
            let level = (number % 14) as u8;
            let Some(cell) = Cell::around(level, place) else {
                continue;
            };
            let (class, first) = first(cell);
            let mut last = None;
            stars(&shape, cell, |index, _| last = Some(index));
            for index in [Some(0), last]
                .into_iter()
                .flatten()
                .filter(|_| last.is_some())
            {
                checked[class as usize] += 1;
                assert_eq!(
                    address(class, first + u64::from(index)),
                    Some(Address { cell, index })
                );
            }
        }
        assert!(checked.iter().all(|one| *one > 3000), "{checked:?}");
        for class in [Class::Great, Class::Bright, Class::Faint] {
            let count = count(class);
            assert_eq!(address(class, count), None);
            assert!(address(class, count - 1).is_some());
            for number in 0..20_000 {
                let number = mix(number) % count;
                let found = address(class, number).unwrap();
                let (same, first) = first(found.cell);
                assert_eq!((same, first + u64::from(found.index)), (class, number));
            }
        }
    }
}
