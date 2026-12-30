//! Room for the stars that are in view, which is filled once and used again and again.
//!
//! The stars of a cube take one or more blocks of 64. The blocks of cubes that have been out of
//! view the longest go to new ones, so memory never grows.

use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
};

use crate::{
    address::Cell,
    exact::mix,
    shape::Shape,
    stars::{Packed, stars},
};

/// Stars in a block.
pub const BLOCK: usize = 64;
/// Blocks in a row of the texture that holds them all.
pub const ROW: usize = 16;
const NONE: u16 = u16::MAX;

/// The stars of one cube.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    first: u16,
    last_seen: u32,
    pub count: u32,
}

/// Cells are scrambled well enough by one round, and the usual hasher is slow.
#[derive(Default)]
struct Scramble(u64);

impl Hasher for Scramble {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = mix(self.0 ^ u64::from(*byte));
        }
    }
    fn write_u64(&mut self, number: u64) {
        self.0 = mix(number);
    }
}

pub struct Pool {
    /// Eight bytes for each star, block after block, as the graphics chip gets them.
    pub stars: Vec<[u32; 2]>,
    /// Rows that have changed since they were last sent there.
    pub changed: Vec<bool>,
    entries: HashMap<u64, Entry, BuildHasherDefault<Scramble>>,
    /// The block after each block of the same cube.
    next: Vec<u16>,
    free: Vec<u16>,
    /// Which blocks are free, while looking for more of them.
    loose: Vec<bool>,
    /// Used again for every cube, so that making one needs no new memory.
    made: Vec<[u32; 2]>,
    ages: Vec<u32>,
    /// Counts looks at the sky.
    now: u32,
    /// Nothing more can be dropped during this look.
    full: bool,
    /// Systems made since the start.
    pub total: u64,
    /// How much work it was to make them, as [`stars`] counts it.
    pub work: u64,
}

impl Pool {
    /// Room for this many blocks, at most 65,535 and in whole rows.
    pub fn new(blocks: usize) -> Self {
        let blocks = blocks.min(usize::from(NONE)) / ROW * ROW;
        Self {
            stars: vec![[0; 2]; blocks * BLOCK],
            changed: vec![true; blocks / ROW],
            entries: HashMap::default(),
            next: vec![NONE; blocks],
            loose: vec![false; blocks],
            free: (0..blocks as u16).rev().collect(),
            made: Vec::with_capacity(4096),
            ages: Vec::new(),
            now: 0,
            full: false,
            total: 0,
            work: 0,
        }
    }

    pub fn rows(&self) -> usize {
        self.changed.len()
    }

    /// Bytes that it takes, without the few that the list of cubes needs.
    pub fn bytes(&self) -> usize {
        size_of_val(&self.stars[..]) + self.next.len() * 5 + self.entries.capacity() * 24
    }

    /// Starts a new look at the sky. Everything that the last one did not see can be replaced.
    pub fn begin(&mut self) {
        self.now += 1;
        self.full = false;
    }

    /// How many cubes there is room for, with or without stars.
    pub fn most_cubes(&self) -> usize {
        self.next.len() * 2
    }

    /// The stars of a cube that are there already.
    #[inline]
    pub fn known(&mut self, cell: Cell) -> Option<Entry> {
        let entry = self.entries.get_mut(&cell.key())?;
        entry.last_seen = self.now;
        Some(*entry)
    }

    /// Makes the stars of a cube. Without enough room, there are none.
    pub fn make(&mut self, shape: &Shape, cell: Cell) -> Option<Entry> {
        if self.full && (self.free.is_empty() || self.entries.len() >= self.most_cubes()) {
            return None;
        }
        self.made.clear();
        let made = &mut self.made;
        self.work += stars(shape, cell, |_, star| made.push(star.0));
        self.total += self.made.len() as u64;
        let blocks = self.made.len().div_ceil(BLOCK);
        if !self.has_room(blocks) {
            self.forget(blocks);
            if !self.has_room(blocks) {
                return None;
            }
        }
        let mut first = NONE;
        // From the last block to the first, so that each knows the one after it.
        for part in self.made.chunks(BLOCK).rev() {
            let Some(block) = self.free.pop() else {
                break;
            };
            let start = usize::from(block) * BLOCK;
            let room = &mut self.stars[start..start + BLOCK];
            room[..part.len()].copy_from_slice(part);
            // A star without light is not drawn.
            room[part.len()..].fill([0; 2]);
            self.changed[usize::from(block) / ROW] = true;
            self.next[usize::from(block)] = first;
            first = block;
        }
        let entry = Entry {
            first,
            last_seen: self.now,
            count: self.made.len() as u32,
        };
        self.entries.insert(cell.key(), entry);
        Some(entry)
    }

    /// The stars of a cube, if it is there. This does not count as seeing it.
    pub fn stars_of(&self, cell: Cell) -> impl Iterator<Item = Packed> {
        let entry = self.entries.get(&cell.key()).copied();
        let blocks = entry.into_iter().flat_map(|entry| self.blocks(entry));
        let all = blocks.flat_map(|block| {
            let start = usize::from(block) * BLOCK;
            &self.stars[start..start + BLOCK]
        });
        all.map(|star| Packed(*star))
            .filter(|star| star.light() > 0)
    }

    /// The blocks of a cube.
    pub fn blocks(&self, entry: Entry) -> impl Iterator<Item = u16> {
        let follow = |block: u16| (block != NONE).then_some(block);
        std::iter::successors(follow(entry.first), move |block| {
            follow(self.next[usize::from(*block)])
        })
    }

    fn has_room(&self, blocks: usize) -> bool {
        self.free.len() >= blocks && self.entries.len() < self.most_cubes()
    }

    /// Frees room by dropping the older half of all cubes that are out of view, until there is
    /// enough. This goes through all cubes, so once nothing is left to drop, it does not try again
    /// before the next look.
    fn forget(&mut self, needed: usize) {
        while !self.full && !self.has_room(needed) {
            let now = self.now;
            self.ages.clear();
            let ages = self.entries.values().map(|entry| now - entry.last_seen);
            // What the last look saw is probably still in view, and this one has only not come to
            // it yet.
            self.ages.extend(ages.filter(|age| *age > 1));
            if self.ages.is_empty() {
                self.full = true;
                break;
            }
            let middle = self.ages.len() / 2;
            let (_, &mut limit, _) = self.ages.select_nth_unstable(middle);
            self.loose.fill(false);
            for block in self.free.drain(..) {
                self.loose[usize::from(block)] = true;
            }
            let (next, loose) = (&self.next, &mut self.loose);
            self.entries.retain(|_, entry| {
                let keep = now - entry.last_seen < limit;
                if !keep {
                    let mut block = entry.first;
                    while block != NONE {
                        loose[usize::from(block)] = true;
                        block = next[usize::from(block)];
                    }
                }
                keep
            });
            // New cubes then fill neighbouring rows, which go to the graphics chip together.
            let blocks = (0..self.loose.len() as u16).rev();
            let loose = blocks.filter(|block| self.loose[usize::from(*block)]);
            self.free.extend(loose);
        }
    }

    /// After the graphics chip was taken away, everything has to be sent again.
    pub fn resend(&mut self) {
        self.changed.fill(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::IVec3;

    #[test]
    fn old_cubes_make_room_and_no_block_is_used_twice() {
        let shape = Shape::new();
        let mut pool = Pool::new(256);
        let cell = |x: i32, z: i32| Cell::new(13, IVec3::new(4096 + x, 4096, 4096 + z)).unwrap();
        for look in 0..200 {
            pool.begin();
            let mut used = std::collections::HashSet::new();
            for z in 0..3 {
                let cell = cell(look, z);
                let entry = match pool.known(cell) {
                    Some(entry) => entry,
                    None => pool.make(&shape, cell).unwrap_or_else(|| {
                        // What the last look saw goes in the next one.
                        pool.begin();
                        used.clear();
                        pool.make(&shape, cell).expect("there is room for three")
                    }),
                };
                let blocks: Vec<_> = pool.blocks(entry).collect();
                assert_eq!(blocks.len(), (entry.count as usize).div_ceil(BLOCK));
                assert!(blocks.iter().all(|block| used.insert(*block)));
                let stars = blocks.iter().flat_map(|block| {
                    let start = usize::from(*block) * BLOCK;
                    &pool.stars[start..start + BLOCK]
                });
                let drawn = stars.filter(|star| star[1] >> 16 & 0xFF > 0).count();
                assert_eq!(drawn as u32, entry.count);
            }
        }
        assert_eq!(pool.stars.len(), 256 * BLOCK);
    }

    #[test]
    fn what_is_in_view_is_never_dropped() {
        let shape = Shape::new();
        let mut pool = Pool::new(64);
        pool.begin();
        let mut kept = 0;
        for x in 0..40 {
            let cell = Cell::new(13, IVec3::new(4300 + x, 4096, 4300)).unwrap();
            kept += u32::from(pool.make(&shape, cell).is_some());
        }
        assert!((1..30).contains(&kept), "{kept}");
    }
}
