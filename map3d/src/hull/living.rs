//! A beast that swims between the stars: a shell of plates that overlap, a soft belly, tusks, and
//! tentacles where a mouth would be.

use super::{
    Made::{Fire, Flesh, Shell},
    SIDES, Yard, at,
};
use glam::Vec3;

/// The line of its back, from the tail (0) to the head (1).
fn spine(share: f32) -> Vec3 {
    at(
        -0.5 + 0.86 * share,
        0.05 * (share * 3.0).sin() - 0.03 * share,
        0.0,
    )
}

/// How thick the beast is there.
fn girth(share: f32) -> f32 {
    0.012 + 0.105 * (share.powf(1.25) * 3.0).sin().max(0.0).powf(0.8)
}

impl Yard {
    pub(super) fn living_ship(&mut self) {
        let full = self.full;
        let steps = if full { 40_u8 } else { 10 };
        let sides = if full { 20 } else { 8 };
        let shares = |steps: u8| (0..=steps).map(move |step| f32::from(step) / f32::from(steps));
        let line: Vec<_> = shares(steps)
            .map(|share| {
                let wide = girth(share) * 0.92;
                (spine(share) - Vec3::Y * wide * 0.12, [wide * 0.86, wide])
            })
            .collect();
        self.body(&line, sides, 1.0, Flesh);

        // Each plate starts under the one before it and flares out.
        let plates = if full { 13_u8 } else { 6 };
        for index in 0..plates {
            let start = 0.06 + 0.9 * f32::from(index) / f32::from(plates);
            let long = 1.45 / f32::from(plates);
            let rows: Vec<Vec<Vec3>> = shares(if full { 7 } else { 3 })
                .map(|share| {
                    let here = start + long * (1.0 - share) - 0.03;
                    let wide = girth(here.min(0.97)) * (0.9 + 0.24 * share.powf(0.7));
                    shares(if full { 18 } else { 6 })
                        .map(|across| {
                            // Over the back, down to a little below the sides, with a ridge on top.
                            let angle = (across - 0.5) * 3.9;
                            let ridge = 1.0 + 0.16 * (-(angle * 4.0).powi(2)).exp();
                            let tooth = (angle * 5.0).cos().abs() * 0.02 * share;
                            spine(here - tooth)
                                + at(0.0, angle.cos() * wide * 0.92 * ridge, angle.sin() * wide)
                        })
                        .collect()
                })
                .collect();
            self.sheet(&rows, Shell);
            // A thorn on the back of each, and one on both sides.
            let root = start + 0.03;
            let wide = girth(root.min(1.0));
            let foot = spine(root) + Vec3::Y * wide * 0.8;
            let tall = 0.035 + wide * 0.75;
            self.horn(
                [
                    foot,
                    foot + at(0.0, tall * 0.8, 0.0),
                    foot + at(-tall * 0.95, tall, 0.0),
                ],
                [wide * 0.17, 0.0004],
                Shell,
            );
            for side in SIDES {
                let foot = spine(root) + at(0.0, -wide * 0.1, side * wide * 0.85);
                self.horn(
                    [
                        foot,
                        foot + at(0.01, -0.01, side * tall * 0.7),
                        foot + at(-tall, -tall * 0.35, side * tall * 0.85),
                    ],
                    [wide * 0.14, 0.0004],
                    Shell,
                );
            }
        }
        self.head();
        self.vents();
    }

    fn head(&mut self) {
        let full = self.full;
        let neck = spine(0.97);
        self.body(
            &[
                (neck - Vec3::X * 0.05, [0.05, 0.058]),
                (neck + at(0.02, 0.012, 0.0), [0.05, 0.056]),
                (neck + at(0.08, 0.018, 0.0), [0.034, 0.042]),
                (neck + at(0.125, 0.008, 0.0), [0.014, 0.02]),
                (neck + at(0.14, 0.002, 0.0), [0.0005, 0.0005]),
            ],
            if full { 16 } else { 6 },
            1.0,
            Shell,
        );
        for side in SIDES {
            // Tusks that close in front.
            for [out, low, long, wide] in [[0.115, -0.03, 0.22, 0.013], [0.07, -0.085, 0.17, 0.009]]
            {
                self.horn(
                    [
                        neck + at(-0.02, -0.012, side * 0.045),
                        neck + at(long * 0.55, low, side * out * 1.5),
                        neck + at(long, low * 0.8, side * 0.012),
                    ],
                    [wide, 0.0005],
                    Shell,
                );
            }
            // Eyes.
            for index in 0..if full { 3_u8 } else { 0 } {
                let x = 0.035 + 0.016 * f32::from(index);
                let eye = neck + at(x, 0.022 - x * 0.1, side * (0.056 - x * 0.22));
                self.bar(
                    eye,
                    eye + at(0.002, 0.001, side * 0.0035),
                    [0.0035, 0.0018],
                    Fire,
                    6,
                );
            }
        }
        let arms = if full { 14_u8 } else { 4 };
        for index in 0..arms {
            let angle = (f32::from(index) + 0.5) / f32::from(arms) * 3.6 - 1.8;
            let foot = neck + at(0.015, -0.028, angle.sin() * 0.034);
            let long = 0.12 + 0.13 * self.chance();
            let drop = 0.05 + 0.09 * self.chance();
            let tip = foot
                + at(
                    long - 0.13 + 0.05 * self.chance(),
                    -drop * 1.5,
                    angle * 0.035,
                );
            let wide = 0.004 + 0.005 * self.chance();
            self.horn(
                [foot, foot + at(long, -drop * 0.35, angle * 0.055), tip],
                [wide, 0.0006],
                Flesh,
            );
        }
    }

    /// Openings along its sides that glow, and the end of its tail.
    fn vents(&mut self) {
        let vents = if self.full { 8_u8 } else { 0 };
        for index in 0..vents {
            let share = 0.24 + 0.075 * f32::from(index);
            let wide = girth(share);
            for side in SIDES {
                let place = spine(share) + at(0.0, -wide * 0.62, side * wide * 0.66);
                self.body(
                    &[
                        (place - Vec3::X * 0.012, [0.0003, 0.0003]),
                        (place, [0.0045, 0.0045]),
                        (place + Vec3::X * 0.012, [0.0003, 0.0003]),
                    ],
                    6,
                    1.0,
                    Fire,
                );
                // Legs that hang down.
                self.horn(
                    [
                        place,
                        place + at(0.0, -0.05, side * 0.03),
                        place + at(-0.06, -0.075, side * 0.012),
                    ],
                    [0.006, 0.0005],
                    Flesh,
                );
            }
        }
        for side in SIDES {
            self.horn(
                [
                    spine(0.03),
                    spine(0.03) + at(-0.03, 0.0, side * 0.05),
                    spine(0.03) + at(-0.05, 0.03 * side, side * 0.09),
                ],
                [0.01, 0.0005],
                Flesh,
            );
        }
    }
}
