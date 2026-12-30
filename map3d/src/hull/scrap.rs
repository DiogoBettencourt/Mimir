//! Whatever could be welded together: a jaw full of teeth, plates that do not match, guns of every size,
//! and engines that are too large.

use super::{
    Made::{Banner, Brass, Fire, Recess, Rust, Shell, Steel, Window},
    SIDES, Yard, at,
};

impl Yard {
    pub(super) fn scrap_ship(&mut self) {
        self.wreck();
        self.jaw();
        self.junk_guns();
        self.bridge();
        self.burners();
    }

    fn wreck(&mut self) {
        self.loft(
            &[
                [-0.42, 0.075, -0.075, 0.06],
                [-0.3, 0.088, -0.09, 0.07],
                [-0.29, 0.07, -0.07, 0.062],
                [-0.02, 0.078, -0.082, 0.056],
                [0.0, 0.06, -0.066, 0.064],
                [0.24, 0.068, -0.07, 0.05],
            ],
            Rust,
            0.0,
            0.22,
        );
        // Plates over plates, a few of them painted.
        let plates = if self.full { 230_u8 } else { 24 };
        for index in 0..plates {
            let x = -0.41 + 0.62 * self.chance();
            let [long, tall] = [0.012, 0.01].map(|least| least + 0.03 * self.chance().powi(2));
            let slip = self.chance() * 2.0 - 1.0;
            let thick = 0.002 + 0.007 * self.chance();
            let made = match index % 7 {
                0 | 4 => Steel,
                1 => Banner,
                _ => Rust,
            };
            let side = SIDES[usize::from(index % 2)];
            match index % 5 {
                0..=2 => {
                    let y = -0.01 + slip * 0.045;
                    let z = [side * 0.055, side * (0.076 + thick)];
                    self.block([x - long, x + long], [y - tall, y + tall], z, made);
                }
                3 => {
                    let z = slip * 0.05;
                    let y = [0.045, 0.06 + thick * 1.6];
                    self.block([x - long, x + long], y, [z - tall, z + tall], made);
                }
                _ => {
                    let z = slip * 0.05;
                    let y = [-0.08 - thick * 1.5, -0.055];
                    self.block([x - long, x + long], y, [z - tall, z + tall], made);
                }
            }
        }
        for side in SIDES {
            self.clutter(
                130,
                [-0.41, 0.23],
                [0.006, 0.005, 0.004],
                Recess,
                |x, up| at(x, -0.01 + up * 0.055, side * 0.08),
            );
        }
        self.clutter(
            120,
            [-0.4, 0.23],
            [0.006, 0.009, 0.005],
            Rust,
            |x, across| at(x, 0.064, across * 0.055),
        );
    }

    fn jaw(&mut self) {
        // The lower one sticks out.
        self.loft(
            &[
                [0.2, 0.07, -0.085, -0.02],
                [0.36, 0.084, -0.112, -0.05],
                [0.47, 0.07, -0.11, -0.066],
                [0.5, 0.05, -0.1, -0.075],
            ],
            Rust,
            0.0,
            0.2,
        );
        self.loft(
            &[
                [0.2, 0.066, 0.0, 0.07],
                [0.33, 0.074, 0.012, 0.066],
                [0.42, 0.054, 0.014, 0.044],
            ],
            Banner,
            0.0,
            0.25,
        );
        self.block([0.2, 0.3], [-0.05, 0.02], [-0.045, 0.045], Recess);
        for side in SIDES {
            let teeth = if self.full { 6_u8 } else { 3 };
            for index in 0..teeth {
                let share = f32::from(index) / f32::from(teeth - 1);
                let x = 0.32 + share * 0.165;
                let z = side * (0.072 - share.powi(3) * 0.05);
                let tall = 0.034 + 0.026 * self.chance();
                self.bar(
                    at(x, -0.066, z),
                    at(x + 0.012, -0.066 + tall, z),
                    [0.012, 0.0],
                    Shell,
                    5,
                );
                if share < 0.7 {
                    let x = 0.33 + share * 0.12;
                    let z = side * (0.06 - share * 0.02);
                    self.bar(
                        at(x, 0.02, z),
                        at(x + 0.008, -0.018, z),
                        [0.009, 0.0],
                        Shell,
                        5,
                    );
                }
            }
            // Eyes, and the bolts that hold the jaw.
            self.block(
                [0.335, 0.372],
                [0.034, 0.046],
                [side * 0.05, side * 0.0725],
                Window,
            );
            self.bar(
                at(0.24, -0.03, side * 0.06),
                at(0.24, -0.03, side * 0.093),
                [0.026; 2],
                Steel,
                10,
            );
            self.bar(
                at(0.24, -0.03, side * 0.09),
                at(0.24, -0.03, side * 0.099),
                [0.011; 2],
                Brass,
                6,
            );
        }
    }

    fn junk_guns(&mut self) {
        let guns = if self.full { 11_u8 } else { 4 };
        for side in SIDES {
            for index in 0..guns {
                let x = -0.27 + 0.46 * (f32::from(index) + 0.6 * self.chance()) / f32::from(guns);
                let y = -0.045 + 0.06 * self.chance();
                let wide = 0.0045 + 0.007 * self.chance();
                let long = 0.1 + 0.04 * self.chance();
                let ahead = 0.03 * self.chance();
                self.bar(
                    at(x, y, side * 0.06),
                    at(x + ahead, y, side * long),
                    [wide; 2],
                    Steel,
                    8,
                );
                let muzzle = [
                    at(x + ahead * 0.9, y, side * (long - 0.004)),
                    at(x + ahead, y, side * (long + 0.008)),
                ];
                self.bar(muzzle[0], muzzle[1], [wide * 1.35; 2], Rust, 8);
                let end = muzzle[1] + (muzzle[1] - muzzle[0]).normalize() * 0.0004;
                self.bar(muzzle[1], end, [wide * 0.9; 2], Recess, 8);
            }
        }
        // The great one, on top.
        self.bar(
            at(0.02, 0.05, 0.0),
            at(0.02, 0.085, 0.0),
            [0.042, 0.034],
            Rust,
            9,
        );
        self.block([-0.05, 0.06], [0.08, 0.118], [-0.026, 0.026], Steel);
        self.bar(
            at(0.04, 0.1, 0.0),
            at(0.24, 0.122, 0.0),
            [0.019, 0.016],
            Recess,
            10,
        );
        self.bar(
            at(0.225, 0.12, 0.0),
            at(0.262, 0.1245, 0.0),
            [0.025; 2],
            Brass,
            10,
        );
        self.bar(
            at(0.26, 0.1244, 0.0),
            at(0.2625, 0.1246, 0.0),
            [0.016; 2],
            Recess,
            10,
        );
        self.block([-0.052, 0.03], [0.085, 0.11], [-0.03, 0.03], Banner);
    }

    /// A crooked tower that somebody kept adding to.
    fn bridge(&mut self) {
        let floors: &[[f32; 4]] = &[
            [-0.24, 0.05, 0.1, 0.045],
            [-0.255, 0.1, 0.142, 0.036],
            [-0.235, 0.14, 0.172, 0.04],
            [-0.262, 0.17, 0.205, 0.024],
        ];
        for (index, &[x, low, high, wide]) in floors.iter().enumerate() {
            let made = if index % 2 == 0 { Rust } else { Steel };
            let slip = if index % 2 == 0 { 0.007 } else { -0.006 };
            let z = [slip - wide, slip + wide];
            self.block([x - wide, x + wide], [low, high], z, made);
            let pane = [high - 0.016, high - 0.009];
            self.block(
                [x + wide, x + wide + 0.001],
                pane,
                z.map(|z| z * 0.8),
                Window,
            );
            self.block(
                [x - wide * 1.1, x + wide * 1.1],
                [high - 0.004, high],
                z.map(|z| z * 1.12),
                Brass,
            );
        }
        self.block([-0.3, -0.21], [0.15, 0.2], [0.046, 0.049], Banner);
        self.clutter(60, [-0.29, -0.2], [0.006, 0.009, 0.006], Steel, |x, up| {
            at(
                x,
                0.12 + up * 0.065,
                if (x * 900.0).sin() > 0.0 {
                    0.042
                } else {
                    -0.04
                },
            )
        });
        for [x, z, tall] in [
            [-0.27, 0.0, 0.1],
            [-0.25, 0.015, 0.06],
            [-0.28, -0.012, 0.07],
        ] {
            self.bar(
                at(x, 0.2, z),
                at(x - 0.01, 0.2 + tall, z * 1.5),
                [0.0025, 0.0006],
                Steel,
                4,
            );
        }
    }

    fn burners(&mut self) {
        for [y, z, wide, end] in [
            [-0.02, 0.05, 0.05, -0.5],
            [0.005, -0.046, 0.042, -0.485],
            [0.075, 0.012, 0.03, -0.47],
            [-0.085, -0.02, 0.026, -0.46],
        ] {
            self.bar(
                at(-0.36, y, z),
                at(end + 0.05, y, z),
                [wide * 0.75; 2],
                Rust,
                10,
            );
            self.bar(
                at(end + 0.05, y, z),
                at(end, y, z),
                [wide * 0.7, wide],
                Steel,
                12,
            );
            self.bar(
                at(end + 0.03, y, z),
                at(end + 0.022, y, z),
                [wide; 2],
                Brass,
                12,
            );
            self.bar(
                at(end, y, z),
                at(end - 0.002, y, z),
                [wide * 0.86; 2],
                Fire,
                12,
            );
        }
        // Pipes for the smoke.
        for index in 0..5_u8 {
            let x = -0.4 + f32::from(index) * 0.022;
            let z = if index % 2 == 0 { 0.045 } else { -0.05 };
            let tall = 0.06 + 0.04 * self.chance();
            self.bar(
                at(x, 0.05, z),
                at(x - 0.02, 0.05 + tall, z * 1.25),
                [0.0075; 2],
                Rust,
                7,
            );
            self.bar(
                at(x - 0.018, 0.045 + tall, z * 1.23),
                at(x - 0.022, 0.056 + tall, z * 1.27),
                [0.0095; 2],
                Steel,
                7,
            );
        }
    }
}
