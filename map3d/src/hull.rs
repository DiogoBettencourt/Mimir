//! The shapes of warships, of which every kind of fleet has its own. The bow points along x, up is y, and
//! a ship is about 1 long.

mod cathedral;
mod living;
mod pods;
mod renegade;
mod sail;
mod scrap;
mod tomb;

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3};

/// What the ships of a fleet are like. The numbers are the same as in ship.frag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Class {
    /// Armour, guns and spires.
    #[default]
    Cathedral,
    /// The same once, but long lost: horns, blades and chains.
    Renegade,
    /// Whatever could be welded together, with a jaw at the front.
    Scrap,
    /// A beast that swims between the stars.
    Living,
    /// A slender hull under tall sails.
    Sail,
    /// Black blades around a pyramid, older than the stars.
    Tomb,
    /// Clean plates and round pods.
    Pods,
}

impl Class {
    pub const ALL: [(&'static str, Self); 7] = [
        ("cathedral", Self::Cathedral),
        ("renegade", Self::Renegade),
        ("scrap", Self::Scrap),
        ("living", Self::Living),
        ("sail", Self::Sail),
        ("tomb", Self::Tomb),
        ("pods", Self::Pods),
    ];

    /// The light of its engines, and how strong it is.
    pub fn engine(self) -> (Vec3, f32) {
        match self {
            Self::Cathedral => (Vec3::new(1.0, 0.55, 0.26), 1.0),
            Self::Renegade => (Vec3::new(1.0, 0.27, 0.12), 1.0),
            Self::Scrap => (Vec3::new(1.0, 0.45, 0.12), 1.2),
            Self::Living => (Vec3::new(0.75, 0.3, 0.9), 0.3),
            Self::Sail => (Vec3::new(0.4, 0.75, 1.0), 0.6),
            Self::Tomb => (Vec3::new(0.25, 1.0, 0.4), 0.6),
            Self::Pods => (Vec3::new(0.4, 0.7, 1.0), 0.9),
        }
    }
}

/// What a part is made of. The numbers are the same as in ship.frag.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Made {
    Steel = 0,
    Brass = 1,
    /// The colour of the fleet.
    Banner = 2,
    Fire = 3,
    Recess = 4,
    Window = 5,
    /// Horn and bone.
    Shell = 6,
    Flesh = 7,
    /// A hull without seams.
    Smooth = 8,
    /// Thin, so that light shines through.
    Cloth = 9,
    Rust = 10,
}
use Made::{Brass, Steel};

/// Place, direction that it faces, and what it is made of.
pub type Corner = [f32; 7];

/// A cut through a hull: x, half its width, bottom and top.
type Section = [f32; 4];

const SIDES: [f32; 2] = [-1.0, 1.0];

struct Yard {
    corners: Vec<Corner>,
    /// Whether to build the finest parts too.
    full: bool,
    seed: u32,
}

/// `full` has the finest parts, which only matter up close.
pub fn ship(class: Class, full: bool) -> Vec<Corner> {
    let mut yard = Yard {
        corners: Vec::new(),
        full,
        seed: 1,
    };
    match class {
        Class::Cathedral => yard.cathedral_ship(),
        Class::Renegade => yard.renegade_ship(),
        Class::Scrap => yard.scrap_ship(),
        Class::Living => yard.living_ship(),
        Class::Sail => yard.sail_ship(),
        Class::Tomb => yard.tomb_ship(),
        Class::Pods => yard.pods_ship(),
    }
    yard.corners
}

const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The middle and half the size of the box around a ship.
pub fn room(corners: &[Corner]) -> [Vec3; 2] {
    let places = || {
        corners
            .iter()
            .map(|corner| at(corner[0], corner[1], corner[2]))
    };
    let low = places().fold(Vec3::MAX, Vec3::min);
    let high = places().fold(Vec3::MIN, Vec3::max);
    [(low + high) / 2.0, (high - low) / 2.0]
}

/// Points along each side of the picture that `solid` makes.
pub const SOLID: [usize; 3] = [128, 64, 64];

/// Where in its room a ship has walls, as a byte for each point. It tells how much of the sky a place
/// on the hull can see.
pub fn solid(corners: &[Corner], [middle, half]: [Vec3; 2]) -> Vec<u8> {
    let [wide, high, deep] = SOLID;
    let size = Vec3::new(wide as f32, high as f32, deep as f32);
    let mut points = vec![0; wide * high * deep];
    for corner in corners.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|index| {
            let place = Vec3::from_slice(&corner[index]);
            ((place - middle) / half * 0.5 + 0.5) * size
        });
        // Steps short enough that no point on the triangle is left out.
        let steps = ((b - a).length().max((c - a).length()).max((c - b).length()) * 1.5).ceil();
        for one in 0..=steps as usize {
            for two in 0..=steps as usize - one {
                let place = a + ((b - a) * one as f32 + (c - a) * two as f32) / steps.max(1.0);
                let [x, y, z] = place.min(size - 1.0).max(Vec3::ZERO).to_array();
                points[(z as usize * high + y as usize) * wide + x as usize] = 255;
            }
        }
    }
    points
}

impl Yard {
    /// From 0 to 1, and the same for every ship of a class.
    fn chance(&mut self) -> f32 {
        self.seed = (self.seed ^ (self.seed >> 15)).wrapping_mul(0x7feb_352d) ^ 0x9e37_79b9;
        ((self.seed ^ (self.seed >> 16)) & 0xffff) as f32 / 65535.0
    }

    /// Small boxes, of up to `most` in half their size, all over a surface that `place` describes: it gets x and a
    /// number from -1 to 1.
    fn clutter(
        &mut self,
        count: u16,
        [x0, x1]: [f32; 2],
        most: [f32; 3],
        made: Made,
        place: impl Fn(f32, f32) -> Vec3,
    ) {
        if !self.full {
            return;
        }
        for _ in 0..count {
            let x = x0 + (x1 - x0) * self.chance();
            let middle = place(x, self.chance() * 2.0 - 1.0);
            let half = most.map(|most| most * (0.2 + 0.8 * self.chance().powi(2)));
            let [x, y, z] =
                [0, 1, 2].map(|axis| [middle[axis] - half[axis], middle[axis] + half[axis]]);
            self.block(x, y, z, made);
        }
    }

    /// A smooth surface through rows of points. It faces to the left of a row, seen along the next rows.
    fn sheet(&mut self, rows: &[Vec<Vec3>], made: Made) {
        let part = f32::from(made as u8);
        let (last, end) = (rows.len() - 1, rows[0].len() - 1);
        // Rows that go around a body end where they start.
        let round = rows[0][0].distance(rows[0][end]) < 1e-6;
        let corner = |row: usize, step: usize| {
            let (before, after) = match step {
                0 if round => (end - 1, 1),
                step if step == end && round => (end - 1, 1),
                step => (step.saturating_sub(1), (step + 1).min(end)),
            };
            let across = rows[row][after] - rows[row][before];
            let along = rows[(row + 1).min(last)][step] - rows[row.saturating_sub(1)][step];
            let facing = along.cross(across).normalize_or(Vec3::X);
            let place = rows[row][step];
            [
                place.x, place.y, place.z, facing.x, facing.y, facing.z, part,
            ]
        };
        for row in 0..last {
            for step in 0..end {
                let [a, b, c, d] = [
                    corner(row, step),
                    corner(row, step + 1),
                    corner(row + 1, step + 1),
                    corner(row + 1, step),
                ];
                self.corners.extend([a, b, c, a, c, d]);
            }
        }
    }

    /// A smooth body around a line. For each place on the line: half its height and width there. A
    /// `soft` of 1 is round, and less is closer to a box.
    fn body(&mut self, line: &[(Vec3, [f32; 2])], sides: u8, soft: f32, made: Made) {
        let last = line.len() - 1;
        let rows: Vec<Vec<Vec3>> = (0..line.len())
            .map(|index| {
                let (middle, [high, wide]) = line[index];
                let along = line[(index + 1).min(last)].0 - line[index.saturating_sub(1)].0;
                let other = if along.y.abs() > along.length() * 0.95 {
                    Vec3::X
                } else {
                    Vec3::Y
                };
                let side = along.cross(other).normalize_or(Vec3::Z);
                let up = side.cross(along).normalize_or(Vec3::Y);
                (0..=sides)
                    .map(|step| {
                        let around =
                            Vec2::from_angle(f32::from(step % sides) / f32::from(sides) * TAU);
                        let [across, upwards] = around
                            .to_array()
                            .map(|part| part.signum() * part.abs().powf(soft));
                        middle + side * across * wide + up * upwards * high
                    })
                    .collect()
            })
            .collect();
        self.sheet(&rows, made);
    }

    /// A body that bends from one place to another by way of a third, and gets thinner: a tusk, a
    /// tentacle or a cable.
    fn horn(&mut self, [from, by, to]: [Vec3; 3], [start, end]: [f32; 2], made: Made) {
        let steps = if self.full { 9_u8 } else { 4 };
        let line: Vec<_> = (0..=steps)
            .map(|step| {
                let share = f32::from(step) / f32::from(steps);
                let place = from.lerp(by, share).lerp(by.lerp(to, share), share);
                (place, [start + (end - start) * share; 2])
            })
            .collect();
        self.body(&line, if self.full { 7 } else { 4 }, 1.0, made);
    }

    fn triangle(&mut self, corners: [Vec3; 3], made: Made) {
        let [a, b, c] = corners;
        let across = (b - a).cross(c - a);
        if across.length() < 1e-9 {
            return;
        }
        let Vec3 { x, y, z } = across / across.length();
        let part = f32::from(made as u8);
        self.corners
            .extend(corners.map(|corner| [corner.x, corner.y, corner.z, x, y, z, part]));
    }

    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], made: Made) {
        self.triangle([a, b, c], made);
        self.triangle([a, c, d], made);
    }

    /// A hull through sections, with a share `cut` of its corners cut off.
    fn loft(&mut self, sections: &[Section], made: Made, z: f32, cut: f32) {
        let rings: Vec<[Vec3; 8]> = sections
            .iter()
            .map(|&[x, wide, low, high]| {
                let cut = wide.min((high - low) / 2.0) * 2.0 * cut;
                [
                    [wide, low + cut],
                    [wide, high - cut],
                    [wide - cut, high],
                    [cut - wide, high],
                    [-wide, high - cut],
                    [-wide, low + cut],
                    [cut - wide, low],
                    [wide - cut, low],
                ]
                .map(|[across, y]| at(x, y, z + across))
            })
            .collect();
        for pair in rings.windows(2) {
            for index in 0..8 {
                let next = (index + 1) % 8;
                let corners = [pair[0][index], pair[0][next], pair[1][next], pair[1][index]];
                self.quad(corners, made);
            }
        }
        for ring in [&rings[0], &rings[rings.len() - 1]] {
            for index in 1..7 {
                self.triangle([ring[0], ring[index], ring[index + 1]], made);
            }
        }
    }

    fn block(&mut self, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], [z0, z1]: [f32; 2], made: Made) {
        for z in [z0, z1] {
            self.quad(
                [at(x0, y0, z), at(x1, y0, z), at(x1, y1, z), at(x0, y1, z)],
                made,
            );
        }
        for x in [x0, x1] {
            self.quad(
                [at(x, y0, z0), at(x, y1, z0), at(x, y1, z1), at(x, y0, z1)],
                made,
            );
        }
        for y in [y0, y1] {
            self.quad(
                [at(x0, y, z0), at(x1, y, z0), at(x1, y, z1), at(x0, y, z1)],
                made,
            );
        }
    }

    /// A bar between two points, such as a gun, a buttress or a mast, with its width at both ends.
    fn bar(&mut self, from: Vec3, to: Vec3, [start, end]: [f32; 2], made: Made, sides: u8) {
        let along = (to - from).normalize();
        let other = if along.y.abs() > 0.9 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let side = along.cross(other).normalize();
        let up = side.cross(along);
        let corner = |point: Vec3, wide: f32, index: u8| {
            let around = Vec2::from_angle((f32::from(index) + 0.5) / f32::from(sides) * TAU);
            point + (side * around.x + up * around.y) * wide
        };
        for index in 0..sides {
            let next = index + 1;
            self.quad(
                [
                    corner(from, start, index),
                    corner(from, start, next),
                    corner(to, end, next),
                    corner(to, end, index),
                ],
                made,
            );
            if end > 0.0 {
                self.triangle([to, corner(to, end, index), corner(to, end, next)], made);
            }
        }
    }

    fn roof(&mut self, [x0, x1]: [f32; 2], y: f32, wide: f32, tall: f32) {
        let ridge = [at(x0, y + tall, 0.0), at(x1, y + tall, 0.0)];
        for z in [-wide, wide] {
            self.quad([at(x0, y, z), at(x1, y, z), ridge[1], ridge[0]], Steel);
        }
        for (x, top) in [x0, x1].into_iter().zip(ridge) {
            self.triangle([at(x, y, -wide), at(x, y, wide), top], Steel);
        }
    }

    fn spire(&mut self, foot: Vec3, wide: f32, tall: f32) {
        let sides = if self.full { 8 } else { 4 };
        let up = |height: f32| foot + Vec3::Y * height * tall;
        self.bar(up(0.0), up(0.42), [wide, wide * 0.86], Steel, sides);
        self.bar(up(0.42), up(0.45), [wide * 1.18; 2], Brass, sides);
        self.bar(up(0.45), up(1.0), [wide * 0.92, 0.0], Steel, sides);
        if !self.full || wide <= 0.006 {
            return;
        }
        self.bar(up(0.94), up(1.12), [wide * 0.12, 0.0], Brass, 4);
        // Four small ones around it.
        for index in 0..4_u8 {
            let around = Vec2::from_angle((f32::from(index) + 0.5) * FRAC_PI_2) * wide * 1.15;
            let low = up(0.36) + at(around.x, 0.0, around.y);
            self.bar(
                low,
                low + Vec3::Y * tall * 0.24,
                [wide * 0.2, 0.0],
                Steel,
                4,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_are_whole_triangles_about_as_long_as_they_should_be() {
        for (class, full) in Class::ALL
            .into_iter()
            .flat_map(|(_, one)| [(one, true), (one, false)])
        {
            let corners = ship(class, full);
            assert!(corners.len().is_multiple_of(3));
            let xs = corners.iter().map(|corner| corner[0]);
            let (low, high) = (
                xs.clone().fold(f32::MAX, f32::min),
                xs.fold(f32::MIN, f32::max),
            );
            assert!((-0.6..-0.47).contains(&low), "{class:?} starts at {low}");
            assert!((0.5..0.62).contains(&high), "{class:?} ends at {high}");
            for [.., x, y, z, part] in corners {
                assert!((Vec3::new(x, y, z).length() - 1.0).abs() < 1e-3);
                assert!((0.0..=10.0).contains(&part));
            }
        }
    }

    #[test]
    fn teams_can_choose_every_class() {
        let known = Class::ALL.map(|(name, _)| name);
        assert_eq!(shared::Ships::ALL.map(shared::Ships::name), known);
    }

    #[test]
    fn walls_are_only_where_the_ship_is() {
        let corners = ship(Class::Cathedral, true);
        let room = room(&corners);
        let points = solid(&corners, room);
        assert_eq!(points.len(), SOLID.iter().product::<usize>());
        let walls = points.iter().filter(|&&point| point > 0).count();
        let share = walls as f32 / points.len() as f32;
        assert!((0.005..0.2).contains(&share), "{share}");
        // Nothing is above the bow.
        assert_eq!(points[(32 * 64 + 60) * 128 + 125], 0);
    }

    #[test]
    fn a_ship_far_away_is_much_simpler() {
        for (_, class) in Class::ALL {
            let [near, far] = [true, false].map(|full| ship(class, full).len() / 3);
            assert!(far * 3 < near, "{class:?}: {far} and {near} triangles");
            assert!(near < 24_000, "{class:?}: {near} triangles");
        }
    }
}
