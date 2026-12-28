//! The shape of a warship: a cathedral on its side, with a ram at the bow, guns between flying
//! buttresses, and spires over the engines. The bow points along x, up is y, and it is about 1 long.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3};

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
}
use Made::{Banner, Brass, Fire, Recess, Steel, Window};

/// Place, direction that it faces, and what it is made of.
pub type Corner = [f32; 7];

/// A cut through a hull: x, half its width, bottom and top.
type Section = [f32; 4];

const SIDES: [f32; 2] = [-1.0, 1.0];

struct Yard {
    corners: Vec<Corner>,
    /// Whether to build the finest parts too.
    full: bool,
}

/// `full` has the finest parts, which only matter up close.
pub fn ship(full: bool) -> Vec<Corner> {
    let mut yard = Yard {
        corners: Vec::new(),
        full,
    };
    yard.hull();
    yard.ram();
    yard.broadside();
    yard.turrets();
    yard.cathedral();
    yard.engines();
    yard.corners
}

const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Yard {
    fn hull(&mut self) {
        self.loft(
            &[
                [-0.46, 0.04, -0.034, 0.03],
                [-0.43, 0.056, -0.046, 0.04],
                [-0.2, 0.06, -0.05, 0.042],
                [0.08, 0.052, -0.046, 0.037],
                [0.24, 0.042, -0.04, 0.03],
                [0.34, 0.036, -0.036, 0.026],
            ],
            Steel,
            0.0,
            0.32,
        );
        // The deck.
        self.loft(
            &[
                [-0.44, 0.032, 0.035, 0.06],
                [-0.1, 0.03, 0.035, 0.057],
                [0.16, 0.022, 0.03, 0.048],
                [0.29, 0.012, 0.024, 0.034],
            ],
            Steel,
            0.0,
            0.2,
        );
        // The keel, and its fin.
        self.loft(
            &[
                [-0.4, 0.02, -0.07, -0.04],
                [-0.05, 0.026, -0.078, -0.04],
                [0.2, 0.012, -0.056, -0.034],
            ],
            Recess,
            0.0,
            0.3,
        );
        self.loft(
            &[
                [-0.33, 0.004, -0.115, -0.06],
                [-0.24, 0.005, -0.135, -0.06],
                [-0.13, 0.003, -0.075, -0.06],
            ],
            Steel,
            0.0,
            0.1,
        );
    }

    /// Armour that narrows to a blade, with a brass edge, cheeks and a band in the fleet's colour.
    fn ram(&mut self) {
        self.loft(
            &[
                [0.3181, 0.041, -0.046, 0.034],
                [0.336, 0.041, -0.047, 0.034],
            ],
            Banner,
            0.0,
            0.32,
        );
        self.loft(
            &[
                [0.336, 0.036, -0.056, 0.034],
                [0.37, 0.036, -0.074, 0.03],
                [0.43, 0.022, -0.082, 0.014],
                [0.53, 0.003, -0.074, -0.05],
            ],
            Steel,
            0.0,
            0.3,
        );
        self.loft(
            &[
                [0.345, 0.003, -0.06, 0.042],
                [0.375, 0.003, -0.084, 0.036],
                [0.435, 0.003, -0.091, 0.0185],
                [0.556, 0.001, -0.082, -0.052],
            ],
            Brass,
            0.0,
            0.05,
        );
        for side in SIDES {
            self.loft(
                &[
                    [0.35, 0.004, -0.04, 0.012],
                    [0.41, 0.004, -0.045, 0.008],
                    [0.45, 0.002, -0.03, -0.008],
                ],
                if self.full { Banner } else { Steel },
                side * 0.036,
                0.2,
            );
            if !self.full {
                continue;
            }
            for step in [0.0, 1.0, 2.0] {
                self.bar(
                    at(
                        0.36 + step * 0.026,
                        -0.052 - step * 0.003,
                        side * (0.037 - step * 0.003),
                    ),
                    at(
                        0.4 + step * 0.026,
                        0.02 - step * 0.008,
                        side * (0.034 - step * 0.004),
                    ),
                    [0.0016; 2],
                    Brass,
                    4,
                );
            }
        }
    }

    /// A dark gallery, guns that look out of it, and buttresses that arch over it from the deck.
    fn broadside(&mut self) {
        let full = self.full;
        let bays: u8 = if full { 13 } else { 6 };
        let bay = 0.44 / f32::from(bays);
        for side in SIDES {
            let across = |near: f32, far: f32| [side * near, side * far];
            self.block([-0.25, 0.19], [-0.02, 0.006], across(0.05, 0.0585), Recess);
            let ledge = if full { Brass } else { Steel };
            self.block([-0.26, 0.2], [0.006, 0.0095], across(0.045, 0.065), ledge);
            self.block([-0.26, 0.2], [-0.0245, -0.02], across(0.045, 0.065), Steel);
            for index in 0..=bays {
                let x = -0.255 + f32::from(index) * bay;
                self.block([x, x + 0.006], [-0.048, 0.02], across(0.05, 0.067), Steel);
                let x = x + 0.003;
                if full {
                    let [foot, knee] = [at(x, 0.018, side * 0.064), at(x, 0.042, side * 0.048)];
                    self.bar(foot, knee, [0.0028, 0.0022], Steel, 4);
                    self.bar(knee, at(x, 0.054, side * 0.026), [0.0022; 2], Steel, 4);
                    let pinnacle = [at(x, 0.02, side * 0.064), at(x, 0.046, side * 0.065)];
                    self.bar(pinnacle[0], pinnacle[1], [0.0028, 0.0], Steel, 4);
                }
                if index == bays {
                    break;
                }
                let gun = |z: f32| at(x + bay / 2.0, -0.007, side * z);
                let round = if full { 6 } else { 4 };
                self.bar(gun(0.05), gun(0.079), [0.0042, 0.0032], Steel, round);
                if full {
                    self.bar(gun(0.076), gun(0.08), [0.0046; 2], Brass, 6);
                }
            }
        }
    }

    /// Along the spine, each with two long guns.
    fn turrets(&mut self) {
        let turrets: &[[f32; 2]] = if self.full {
            &[[0.2, 0.042], [0.1, 0.051], [0.0, 0.054]]
        } else {
            &[[0.12, 0.05]]
        };
        for &[x, y] in turrets {
            self.bar(
                at(x, y - 0.004, 0.0),
                at(x, y + 0.009, 0.0),
                [0.017, 0.013],
                Steel,
                8,
            );
            self.block(
                [x - 0.012, x + 0.012],
                [y + 0.008, y + 0.018],
                [-0.011, 0.011],
                Steel,
            );
            for z in [-0.005, 0.005] {
                self.bar(
                    at(x + 0.01, y + 0.013, z),
                    at(x + 0.062, y + 0.018, z),
                    [0.0022, 0.0016],
                    Recess,
                    6,
                );
            }
        }
    }

    /// A nave with a steep roof and side aisles, a great tower with a lit window, and spires around
    /// it.
    fn cathedral(&mut self) {
        let full = self.full;
        self.block([-0.42, -0.1], [0.05, 0.078], [-0.02, 0.02], Steel);
        self.roof([-0.425, -0.095], 0.078, 0.023, 0.03);
        self.block([-0.42, -0.095], [0.1065, 0.11], [-0.0012, 0.0012], Brass);
        for side in SIDES {
            self.block(
                [-0.41, -0.2],
                [0.04, 0.06],
                [side * 0.02, side * 0.042],
                Steel,
            );
            if !full {
                continue;
            }
            for index in 0..7_u8 {
                let x = -0.4 + f32::from(index) * 0.03;
                let [foot, top] = [at(x, 0.055, side * 0.043), at(x, 0.078, side * 0.021)];
                self.bar(foot, top, [0.0022; 2], Steel, 4);
                self.spire(at(x, 0.052, side * 0.043), 0.0032, 0.036);
            }
        }
        // The window at the front of the nave.
        self.block(
            [-0.0955, -0.0945],
            [0.056, 0.076],
            [-0.0075, 0.0075],
            Window,
        );
        self.triangle(
            [
                at(-0.0945, 0.076, -0.0075),
                at(-0.0945, 0.076, 0.0075),
                at(-0.0945, 0.09, 0.0),
            ],
            Window,
        );
        // The great tower.
        self.block([-0.405, -0.335], [0.05, 0.15], [-0.026, 0.026], Steel);
        self.block([-0.41, -0.33], [0.115, 0.119], [-0.031, 0.031], Brass);
        self.block([-0.41, -0.33], [0.149, 0.153], [-0.03, 0.03], Brass);
        self.block([-0.335, -0.334], [0.121, 0.143], [-0.009, 0.009], Window);
        for side in SIDES {
            let pane = [side * 0.026, side * 0.0265];
            self.block([-0.385, -0.355], [0.122, 0.144], pane, Window);
        }
        self.spire(at(-0.37, 0.152, 0.0), 0.019, 0.165);
        for x in [-0.4, -0.34] {
            for z in [-0.024, 0.024] {
                self.spire(at(x, 0.146, z), 0.0055, 0.068);
            }
        }
        for side in SIDES {
            self.spire(at(-0.44, 0.04, side * 0.03), 0.012, 0.13);
            self.spire(at(-0.3, 0.055, side * 0.03), 0.0075, 0.082);
        }
        self.spire(at(-0.12, 0.09, 0.0), 0.007, 0.07);
        if full {
            self.spire(at(-0.21, 0.1, 0.0), 0.008, 0.085);
            // Masts.
            for [x, y, tall] in [
                [-0.44, 0.06, 0.1],
                [0.26, 0.036, 0.06],
                [0.05, 0.055, 0.045],
            ] {
                self.bar(at(x, y, 0.0), at(x, y + tall, 0.0), [0.0012, 0.0], Steel, 4);
            }
        }
    }

    /// Flared bells with the fire inside them.
    fn engines(&mut self) {
        let engines = [
            [-0.004, 0.0, 0.022],
            [-0.004, 0.036, 0.0155],
            [-0.004, -0.036, 0.0155],
            [-0.034, 0.02, 0.009],
            [-0.034, -0.02, 0.009],
        ];
        for &[y, z, wide] in &engines[..if self.full { 5 } else { 3 }] {
            let mut part = |from: f32, to: f32, widths: [f32; 2], made| {
                let widths = widths.map(|share| share * wide);
                self.bar(at(from, y, z), at(to, y, z), widths, made, 10);
            };
            part(-0.44, -0.475, [0.8, 0.7], Recess);
            part(-0.475, -0.505, [0.72, 1.08], Steel);
            part(-0.504, -0.5065, [0.88, 0.86], Fire);
        }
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
        for full in [true, false] {
            let corners = ship(full);
            assert!(corners.len().is_multiple_of(3));
            let xs = corners.iter().map(|corner| corner[0]);
            let (low, high) = (
                xs.clone().fold(f32::MAX, f32::min),
                xs.fold(f32::MIN, f32::max),
            );
            assert!((low + 0.5065).abs() < 1e-4 && (high - 0.556).abs() < 1e-4);
            for [.., x, y, z, part] in corners {
                assert!((Vec3::new(x, y, z).length() - 1.0).abs() < 1e-3);
                assert!((0.0..=5.0).contains(&part));
            }
        }
    }

    #[test]
    fn a_ship_far_away_is_much_simpler() {
        assert!(ship(false).len() * 3 < ship(true).len());
    }
}
