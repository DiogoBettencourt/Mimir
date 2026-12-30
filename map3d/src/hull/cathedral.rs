//! A cathedral on its side, with a ram at the bow, guns between flying buttresses, and spires over the
//! engines.

use super::{
    Made::{Banner, Brass, Fire, Recess, Steel, Window},
    SIDES, Yard, at,
};

impl Yard {
    pub(super) fn cathedral_ship(&mut self) {
        self.hull();
        self.ram();
        self.broadside();
        self.turrets();
        self.cathedral();
        self.engines();
        self.fittings();
        // Chapels along the spine, between the nave and the turrets.
        for index in 0..if self.full { 4_u8 } else { 0 } {
            let x = -0.07 + f32::from(index) * 0.016;
            let tall = 0.085 - f32::from(index) * 0.006;
            self.block([x, x + 0.01], [0.05, tall], [-0.012, 0.012], Steel);
            for side in SIDES {
                self.spire(at(x + 0.005, tall - 0.01, side * 0.01), 0.0024, 0.03);
            }
        }
    }

    /// Hatches, pipes and vents all over the hull.
    pub(super) fn fittings(&mut self) {
        let wide = |x: f32| 0.055 - (x - 0.05).max(0.0) * 0.06;
        self.clutter(
            150,
            [-0.1, 0.3],
            [0.007, 0.004, 0.005],
            Steel,
            |x, across| {
                at(
                    x,
                    0.057 - (x + 0.1).max(0.0) * 0.055,
                    across * wide(x) * 0.42,
                )
            },
        );
        for side in SIDES {
            // The slope between the deck and the guns, the stern, the bow and the belly.
            self.clutter(130, [-0.44, 0.3], [0.007, 0.003, 0.003], Steel, |x, up| {
                at(x, 0.026 + up * 0.009, side * (wide(x) - 0.008 - up * 0.006))
            });
            self.clutter(
                70,
                [-0.45, -0.27],
                [0.007, 0.003, 0.0025],
                Steel,
                |x, up| at(x, -0.006 + up * 0.03, side * (0.059 + (x + 0.27) * 0.06)),
            );
            self.clutter(45, [0.2, 0.32], [0.006, 0.003, 0.0025], Steel, |x, up| {
                at(x, -0.006 + up * 0.02, side * (0.0445 - (x - 0.2) * 0.06))
            });
            self.clutter(110, [-0.4, 0.25], [0.009, 0.003, 0.004], Recess, |x, up| {
                at(x, -0.045, side * (0.03 + up * 0.012))
            });
        }
    }

    pub(super) fn hull(&mut self) {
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
    pub(super) fn ram(&mut self) {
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
    pub(super) fn broadside(&mut self) {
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
    pub(super) fn turrets(&mut self) {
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
    pub(super) fn cathedral(&mut self) {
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
    pub(super) fn engines(&mut self) {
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
}
