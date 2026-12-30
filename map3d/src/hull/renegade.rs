//! What was a cathedral once: the bow is a beak between horns, and blades grow where the spires were.

use super::{
    Made::{Banner, Brass, Fire, Recess, Shell, Steel, Window},
    SIDES, Yard, at,
};

impl Yard {
    pub(super) fn renegade_ship(&mut self) {
        self.hull();
        self.broadside();
        self.turrets();
        self.engines();
        self.fittings();
        self.beak();
        self.citadel();
    }

    fn beak(&mut self) {
        self.loft(
            &[
                [0.31, 0.044, -0.05, 0.036],
                [0.335, 0.046, -0.054, 0.038],
                [0.35, 0.036, -0.05, 0.03],
            ],
            Brass,
            0.0,
            0.32,
        );
        // Two jaws with a fire between them.
        for [root, tip, tall] in [[0.012, 0.004, 0.022], [-0.034, -0.03, 0.016]] {
            self.loft(
                &[
                    [0.34, 0.036, root - tall, root + tall],
                    [0.42, 0.024, root - tall * 0.8 + 0.004, root + tall * 0.7],
                    [0.55, 0.001, tip - 0.002, tip + 0.002],
                ],
                Steel,
                0.0,
                0.3,
            );
        }
        self.block([0.34, 0.4], [-0.02, -0.004], [-0.018, 0.018], Fire);
        for side in SIDES {
            self.loft(
                &[
                    [0.345, 0.004, -0.004, 0.026],
                    [0.42, 0.003, 0.0, 0.02],
                    [0.46, 0.001, 0.006, 0.01],
                ],
                Banner,
                side * 0.034,
                0.2,
            );
            self.horn(
                [
                    at(0.31, 0.01, side * 0.04),
                    at(0.36, 0.05, side * 0.12),
                    at(0.5, 0.025, side * 0.085),
                ],
                [0.011, 0.0005],
                Shell,
            );
            self.horn(
                [
                    at(0.3, -0.03, side * 0.036),
                    at(0.33, -0.09, side * 0.09),
                    at(0.44, -0.095, side * 0.06),
                ],
                [0.008, 0.0005],
                Shell,
            );
        }
    }

    /// A keep with a crown of blades, which lean towards the stern.
    fn citadel(&mut self) {
        let full = self.full;
        self.loft(
            &[
                [-0.43, 0.026, 0.04, 0.12],
                [-0.36, 0.028, 0.04, 0.14],
                [-0.24, 0.022, 0.04, 0.095],
                [-0.1, 0.01, 0.045, 0.066],
            ],
            Steel,
            0.0,
            0.25,
        );
        self.block([-0.345, -0.325], [0.106, 0.118], [-0.0255, 0.0255], Window);
        self.block([-0.42, -0.33], [0.099, 0.103], [-0.031, 0.031], Brass);
        let blades = if full { 9_u8 } else { 3 };
        for index in 0..blades {
            let share = f32::from(index) / f32::from(blades - 1);
            let x = -0.4 + share * 0.31;
            let tall = 0.2 * (1.0 - share).powf(0.8) + 0.05;
            let root = 0.125 - share * 0.07;
            self.horn(
                [
                    at(x, root - 0.02, 0.0),
                    at(x + 0.02, root + tall * 0.6, 0.0),
                    at(x - 0.07, root + tall, 0.0),
                ],
                [0.0105 - share * 0.004, 0.0004],
                Steel,
            );
            for side in SIDES {
                self.horn(
                    [
                        at(x, 0.05, side * 0.03),
                        at(x + 0.01, 0.07 + tall * 0.35, side * 0.075),
                        at(x - 0.05, 0.06 + tall * 0.6, side * 0.05),
                    ],
                    [0.006, 0.0004],
                    if index % 2 == 0 { Brass } else { Steel },
                );
            }
        }
        for side in SIDES {
            // Fins at the stern.
            self.horn(
                [
                    at(-0.36, -0.03, side * 0.05),
                    at(-0.38, -0.05, side * 0.15),
                    at(-0.55, -0.09, side * 0.17),
                ],
                [0.013, 0.0005],
                Steel,
            );
            if !full {
                continue;
            }
            // Chains between the guns.
            for index in 0..6_u8 {
                let x = -0.22 + f32::from(index) * 0.068;
                self.horn(
                    [
                        at(x, 0.03, side * 0.062),
                        at(x + 0.034, -0.03, side * 0.084),
                        at(x + 0.068, 0.03, side * 0.062),
                    ],
                    [0.0014; 2],
                    Recess,
                );
                self.horn(
                    [
                        at(x, -0.045, side * 0.055),
                        at(x, -0.06, side * 0.085),
                        at(x + 0.03, -0.085, side * 0.085),
                    ],
                    [0.0045, 0.0003],
                    Shell,
                );
            }
        }
    }
}
