//! Where a system is written down: a cube of space, and a number inside it.
//!
//! The galaxy lies in one cube, 131,072 light years wide. Each cube is cut into eight, down to
//! cubes of 16 light years at level 13. Every level has stars of its own: the largest cubes hold
//! the few that can be seen across the galaxy, and the smallest hold the faint ones, which are
//! most of them. So a cube far away can be left closed, because what is inside is too faint to see.

use std::{fmt, str::FromStr};

use glam::{DVec3, IVec3};

use crate::exact::mix;

/// The width of the whole cube in light years. The middle of the galaxy is in its middle.
pub const WIDTH: f64 = 131_072.0;
/// The level of the smallest cubes, which are 16 light years wide.
pub const DEEPEST: u8 = 13;
/// Everything comes from this number. With another one, every system is somewhere else.
const SEED: u64 = 0x4D69_6D69_7220_0001;

/// A cube of space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell(u64);

impl Cell {
    /// The whole galaxy.
    pub const ALL: Self = Self(0);

    pub fn new(level: u8, place: IVec3) -> Option<Self> {
        let fits = |one: i32| (0..1 << level).contains(&one);
        let inside = level <= DEEPEST && place.to_array().into_iter().all(fits);
        let [x, y, z] = place.to_array().map(|one| one as u64);
        inside.then_some(Self(u64::from(level) << 39 | x << 26 | y << 13 | z))
    }

    /// The cube of a level that a place is in, if it is in the galaxy.
    pub fn around(level: u8, position: DVec3) -> Option<Self> {
        let place = (position + WIDTH / 2.0) / side(level);
        Self::new(level, place.floor().as_ivec3())
    }

    #[inline(always)]
    pub fn level(self) -> u8 {
        (self.0 >> 39) as u8
    }

    #[inline(always)]
    pub fn place(self) -> [u32; 3] {
        [26, 13, 0].map(|shift| (self.0 >> shift) as u32 & 0x1FFF)
    }

    /// Its width in light years.
    #[inline(always)]
    pub fn side(self) -> f64 {
        side(self.level())
    }

    /// Its corner with the lowest numbers.
    #[inline(always)]
    pub fn corner(self) -> DVec3 {
        let [x, y, z] = self.place().map(f64::from);
        DVec3::new(x, y, z) * self.side() - WIDTH / 2.0
    }

    /// The eight cubes inside it. Only for cubes above the deepest level.
    #[inline(always)]
    pub fn parts(self) -> [Self; 8] {
        // Doubles the place on all three axes at once.
        let first = u64::from(self.level() + 1) << 39 | (self.0 & ((1 << 39) - 1)) << 1;
        std::array::from_fn(|part| {
            let part = part as u64;
            Self(first | (part & 1) << 26 | (part >> 1 & 1) << 13 | part >> 2)
        })
    }

    /// A number that belongs to this cube.
    #[inline(always)]
    pub fn seed(self) -> u64 {
        mix(self.0 ^ SEED)
    }

    /// A number of its own, as a key.
    pub fn key(self) -> u64 {
        self.0
    }
}

fn side(level: u8) -> f64 {
    (1_u32 << (17 - level)) as f64
}

/// The address of one system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address {
    pub cell: Cell,
    pub index: u16,
}

/// Without the letters that look like others, as in Crockford's base 32.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Twelve letters, such as `6M3K-9TQ2-041C`, that anyone can copy or say aloud.
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let number = self.cell.0 << 16 | u64::from(self.index);
        for place in 0..12 {
            if place == 4 || place == 8 {
                f.write_str("-")?;
            }
            let letter = LETTERS[(number >> (55 - 5 * place)) as usize & 31];
            write!(f, "{}", letter as char)?;
        }
        Ok(())
    }
}

impl FromStr for Address {
    type Err = &'static str;

    /// Understands small letters, spaces, and letters that were mistaken for numbers.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        const WRONG: &str = "This is not the address of a star system.";
        let (mut number, mut count) = (0_u64, 0);
        for letter in text.bytes().filter(|one| !b"- ".contains(one)) {
            let letter = match letter.to_ascii_uppercase() {
                b'O' => b'0',
                b'I' | b'L' => b'1',
                other => other,
            };
            let value = LETTERS.iter().position(|one| *one == letter).ok_or(WRONG)?;
            count += 1;
            if count > 12 {
                return Err(WRONG);
            }
            number = number << 5 | value as u64;
        }
        let cell = Cell(number >> 16);
        let place = IVec3::from_array(cell.place().map(|one| one as i32));
        let level = (number >> 55) as u8;
        // The same cube must not have two addresses.
        if count != 12 || Cell::new(level, place) != Some(cell) {
            return Err(WRONG);
        }
        Ok(Self {
            cell,
            index: number as u16,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_knows_its_parts() {
        let cell = Cell::new(5, IVec3::new(7, 31, 0)).unwrap();
        let middle = cell.corner() + cell.side() / 2.0;
        for part in cell.parts() {
            assert_eq!(part.level(), 6);
            assert_eq!(part.side() * 2.0, cell.side());
            let inside = part.corner() + part.side() / 2.0;
            assert_eq!(Cell::around(5, inside), Some(cell));
            assert!((inside - middle).abs().max_element() < cell.side() / 2.0);
        }
        let all: std::collections::HashSet<_> = cell.parts().into_iter().collect();
        assert_eq!(all.len(), 8);
        assert_eq!(Cell::around(13, DVec3::splat(WIDTH)), None);
    }

    #[test]
    fn an_address_can_be_written_down_and_read_again() {
        for number in 0..5000_u64 {
            let random = mix(number);
            let level = (random % 14) as u8;
            let place = [20, 34, 48].map(|shift| (random >> shift) as i32 & ((1 << level) - 1));
            let address = Address {
                cell: Cell::new(level, IVec3::from_array(place)).unwrap(),
                index: random as u16,
            };
            let text = address.to_string();
            assert_eq!(text.len(), 14);
            assert_eq!(text.parse(), Ok(address));
            assert_eq!(text.to_lowercase().replace('-', " ").parse(), Ok(address));
        }
    }

    #[test]
    fn other_text_is_no_address() {
        for wrong in ["", "Vesper Hold", "0000-0000-000", "ZZZZ-ZZZZ-ZZZZ", "é"] {
            assert!(wrong.parse::<Address>().is_err(), "{wrong}");
        }
        // Level 0 has only one cube.
        assert!("0000-0100-0000".parse::<Address>().is_err());
        assert!("0000-0000-0000".parse::<Address>().is_ok());
    }
}
