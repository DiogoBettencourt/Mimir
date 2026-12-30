//! Black blades around a pyramid, with ribs along them and a cold light in every gap.

use super::{
    Made::{Banner, Brass, Fire, Recess, Steel},
    SIDES, Yard, at,
};

impl Yard {
    pub(super) fn tomb_ship(&mut self) {
        let full = self.full;
        // The spine, thin and wide.
        self.loft(
            &[
                [-0.47, 0.03, -0.014, 0.014],
                [-0.36, 0.062, -0.024, 0.02],
                [-0.1, 0.07, -0.026, 0.022],
                [0.1, 0.04, -0.018, 0.016],
                [0.2, 0.014, -0.01, 0.01],
            ],
            Steel,
            0.0,
            0.3,
        );
        for side in SIDES {
            // Two blades that run past the bow, with the light between them.
            let blade = |z: f32, wide: f32| (z, wide);
            for (index, (z, wide)) in [blade(0.05, 0.011), blade(0.094, 0.008)]
                .into_iter()
                .enumerate()
            {
                let long = if index == 0 { 0.555 } else { 0.33 };
                self.loft(
                    &[
                        [-0.45 + z * 0.8, wide * 0.4, -0.006, 0.006],
                        [-0.3, wide, -0.03, 0.026],
                        [0.08, wide, -0.036, 0.028],
                        [long - 0.13, wide * 0.8, -0.03, 0.02],
                        [long, wide * 0.08, -0.034, -0.028],
                    ],
                    Steel,
                    side * z,
                    0.28,
                );
                self.block(
                    [-0.2, long - 0.16],
                    [-0.0045, -0.001],
                    [side * (z + wide * 0.9), side * (z + wide * 1.06)],
                    Fire,
                );
            }
            let ribs = if full { 22_u8 } else { 5 };
            for index in 0..ribs {
                let x = -0.3 + 0.52 * f32::from(index) / f32::from(ribs);
                self.block(
                    [x, x + 0.009],
                    [-0.031, 0.024],
                    [side * 0.052, side * 0.099],
                    Steel,
                );
                if full {
                    self.block(
                        [x + 0.011, x + 0.0125],
                        [-0.012, 0.008],
                        [side * 0.058, side * 0.088],
                        Fire,
                    );
                    self.block(
                        [x + 0.001, x + 0.008],
                        [0.024, 0.031],
                        [side * 0.046, side * 0.056],
                        Brass,
                    );
                }
            }
            // Hooks at the stern.
            self.horn(
                [
                    at(-0.3, 0.0, side * 0.09),
                    at(-0.38, 0.01, side * 0.17),
                    at(-0.52, 0.0, side * 0.1),
                ],
                [0.013, 0.001],
                Steel,
            );
            self.bar(
                at(-0.468, 0.0, side * 0.016),
                at(-0.476, 0.0, side * 0.016),
                [0.01; 2],
                Fire,
                4,
            );
        }

        // The pyramid, in steps.
        let tiers = if full { 9_u8 } else { 4 };
        for index in 0..tiers {
            let share = f32::from(index) / f32::from(tiers);
            let wide = 0.074 * (1.0 - share) + 0.004;
            let [low, high] = [share, share + 0.82 / f32::from(tiers)].map(|up| 0.018 + up * 0.13);
            let x = -0.17;
            self.block(
                [x - wide * 1.3, x + wide * 1.3],
                [low, high],
                [-wide, wide],
                Steel,
            );
            let gap = 0.018 + (share + 1.0 / f32::from(tiers)) * 0.13;
            let inner = wide * 0.86;
            self.block(
                [x - inner * 1.3, x + inner * 1.3],
                [high, gap],
                [-inner, inner],
                Recess,
            );
        }
        self.block([-0.1, -0.066], [0.02, 0.05], [-0.008, 0.008], Fire);
        // An orb above it, held by two arms.
        self.body(
            &[
                (at(-0.17, 0.158, 0.0), [0.0005; 2]),
                (at(-0.17, 0.162, 0.0), [0.009; 2]),
                (at(-0.17, 0.172, 0.0), [0.013; 2]),
                (at(-0.17, 0.182, 0.0), [0.009; 2]),
                (at(-0.17, 0.186, 0.0), [0.0005; 2]),
            ],
            12,
            1.0,
            Fire,
        );
        for way in SIDES {
            self.horn(
                [
                    at(-0.17 + way * 0.035, 0.1, 0.0),
                    at(-0.17 + way * 0.06, 0.17, 0.0),
                    at(-0.17 + way * 0.016, 0.215, 0.0),
                ],
                [0.0075, 0.001],
                Brass,
            );
        }
        // Obelisks down the bow, each with a band in the colour of the fleet.
        for index in 0..if full { 5_u8 } else { 2 } {
            let x = -0.03 + f32::from(index) * 0.042;
            let tall = 0.05 - f32::from(index) * 0.006;
            self.bar(
                at(x, 0.01, 0.0),
                at(x, 0.012 + tall, 0.0),
                [0.0085, 0.005],
                Steel,
                4,
            );
            self.bar(
                at(x, 0.012 + tall, 0.0),
                at(x, 0.024 + tall, 0.0),
                [0.005, 0.0],
                Brass,
                4,
            );
            self.bar(
                at(x, 0.034, 0.0),
                at(x, 0.04, 0.0),
                [0.0084, 0.0078],
                Banner,
                4,
            );
        }
        for side in SIDES {
            self.block(
                [-0.24, -0.11],
                [0.02, 0.0225],
                [side * 0.076, side * 0.082],
                Banner,
            );
            self.clutter(
                90,
                [-0.4, 0.18],
                [0.007, 0.0016, 0.004],
                Steel,
                |x, across| at(x, 0.0195, side * (0.03 + 0.012 * across)),
            );
            self.clutter(
                120,
                [-0.4, 0.2],
                [0.009, 0.002, 0.004],
                Recess,
                |x, across| {
                    at(
                        x,
                        -0.0225 + (x - 0.05).max(0.0) * 0.06,
                        side * (0.02 + 0.018 * across),
                    )
                },
            );
        }
    }
}
