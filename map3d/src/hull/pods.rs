//! Clean plates over round shapes: a broad head, a slim neck, and pods that can be swapped.

use super::{
    Made::{Banner, Fire, Recess, Smooth, Steel, Window},
    SIDES, Yard, at,
};
use glam::Vec3;

impl Yard {
    pub(super) fn pods_ship(&mut self) {
        let full = self.full;
        let sides = if full { 24 } else { 8 };
        let section = |x: f32, y: f32, high: f32, wide: f32| (at(x, y, 0.0), [high, wide]);
        // The stern, the neck, and the head.
        self.body(
            &[
                section(-0.47, 0.0, 0.001, 0.001),
                section(-0.469, 0.0, 0.034, 0.048),
                section(-0.44, 0.0, 0.043, 0.06),
                section(-0.27, 0.0, 0.045, 0.062),
                section(-0.2, 0.0, 0.03, 0.036),
                section(-0.17, 0.0, 0.021, 0.02),
                section(0.2, 0.0, 0.019, 0.018),
                section(0.24, 0.0, 0.024, 0.04),
            ],
            sides,
            0.6,
            Smooth,
        );
        self.body(
            &[
                section(0.215, 0.002, 0.001, 0.02),
                section(0.22, 0.002, 0.018, 0.06),
                section(0.28, 0.004, 0.03, 0.098),
                section(0.37, 0.004, 0.03, 0.098),
                section(0.47, 0.0, 0.021, 0.068),
                section(0.535, -0.004, 0.009, 0.034),
                section(0.55, -0.005, 0.0005, 0.008),
            ],
            sides,
            0.75,
            Smooth,
        );
        // The bridge on the head, and a stripe on both sides of it.
        self.body(
            &[
                section(0.27, 0.034, 0.0005, 0.004),
                section(0.285, 0.036, 0.011, 0.024),
                section(0.34, 0.036, 0.013, 0.026),
                section(0.4, 0.03, 0.0005, 0.012),
            ],
            if full { 14 } else { 6 },
            0.8,
            Banner,
        );
        self.block([0.352, 0.372], [0.04, 0.0425], [-0.02, 0.02], Window);
        for side in SIDES {
            self.block(
                [0.27, 0.38],
                [0.002, 0.0085],
                [side * 0.09, side * 0.0995],
                Recess,
            );
            self.block(
                [-0.43, -0.29],
                [-0.004, 0.004],
                [side * 0.055, side * 0.0635],
                Banner,
            );
        }

        // Pods in rows along the neck, on frames.
        let rows = if full { 6_u8 } else { 3 };
        for index in 0..rows {
            let x = -0.125 + 0.34 * f32::from(index) / f32::from(rows);
            let long = 0.42 / f32::from(rows) * 0.34;
            self.block(
                [x - 0.004, x + 0.004],
                [-0.05, 0.03],
                [-0.052, 0.052],
                Steel,
            );
            for [y, z] in [
                [-0.036, 0.034],
                [-0.036, -0.034],
                [0.022, 0.042],
                [0.022, -0.042],
            ] {
                let middle = at(x, y, z);
                let made = if index % 3 == 1 && y > 0.0 {
                    Banner
                } else {
                    Smooth
                };
                self.body(
                    &[
                        (middle - Vec3::X * long * 1.02, [0.0005; 2]),
                        (middle - Vec3::X * long, [0.0135, 0.0145]),
                        (middle - Vec3::X * long * 0.85, [0.0165, 0.0175]),
                        (middle + Vec3::X * long * 0.85, [0.0165, 0.0175]),
                        (middle + Vec3::X * long, [0.0135, 0.0145]),
                        (middle + Vec3::X * long * 1.02, [0.0005; 2]),
                    ],
                    if full { 16 } else { 5 },
                    0.55,
                    made,
                );
            }
        }

        for side in SIDES {
            // Engines on wings.
            self.loft(
                &[
                    [-0.43, 0.05, -0.006, 0.006],
                    [-0.33, 0.05, -0.007, 0.007],
                    [-0.27, 0.045, -0.002, 0.002],
                ],
                Smooth,
                side * 0.095,
                0.2,
            );
            let middle = at(-0.38, 0.0, side * 0.145);
            let part = |x: f32, wide: f32| (middle + Vec3::X * x, [wide; 2]);
            self.body(
                &[
                    part(-0.105, 0.021),
                    part(-0.08, 0.027),
                    part(0.05, 0.029),
                    part(0.09, 0.024),
                    part(0.105, 0.01),
                    part(0.107, 0.0005),
                ],
                if full { 20 } else { 8 },
                1.0,
                Smooth,
            );
            self.bar(
                middle - Vec3::X * 0.1,
                middle - Vec3::X * 0.107,
                [0.018; 2],
                Fire,
                16,
            );
            self.bar(
                middle + Vec3::X * 0.02,
                middle + Vec3::X * 0.034,
                [0.0298; 2],
                Banner,
                20,
            );
            // The long guns under the head.
            for z in [0.03, 0.062] {
                self.bar(
                    at(0.3, -0.03, side * z),
                    at(0.5, -0.03, side * z),
                    [0.0065, 0.0042],
                    Recess,
                    8,
                );
                self.bar(
                    at(0.28, -0.028, side * z),
                    at(0.37, -0.03, side * z),
                    [0.0105; 2],
                    Smooth,
                    8,
                );
            }
        }
        for [y, z] in [
            [0.018, 0.024],
            [0.018, -0.024],
            [-0.018, 0.024],
            [-0.018, -0.024],
        ] {
            self.bar(
                at(-0.466, y, z),
                at(-0.49, y, z),
                [0.012, 0.0165],
                Steel,
                14,
            );
            self.bar(at(-0.489, y, z), at(-0.4905, y, z), [0.0135; 2], Fire, 14);
        }
        // A fin with a mast, and what sticks out of clean plates.
        self.loft(
            &[
                [-0.42, 0.003, 0.03, 0.115],
                [-0.36, 0.004, 0.03, 0.105],
                [-0.3, 0.002, 0.03, 0.05],
            ],
            Smooth,
            0.0,
            0.1,
        );
        self.block([-0.41, -0.36], [0.085, 0.097], [-0.0045, 0.0045], Banner);
        for [x, y, tall] in [[-0.41, 0.11, 0.06], [0.3, 0.04, 0.045], [0.29, 0.04, 0.025]] {
            self.bar(
                at(x, y, 0.0),
                at(x, y + tall, 0.0),
                [0.0014, 0.0004],
                Steel,
                4,
            );
        }
        self.clutter(
            130,
            [-0.16, 0.2],
            [0.006, 0.003, 0.004],
            Recess,
            |x, across| at(x, 0.0185, across * 0.014),
        );
        self.clutter(
            60,
            [-0.44, -0.28],
            [0.009, 0.002, 0.005],
            Steel,
            |x, across| at(x, 0.0435, across * 0.03),
        );
        for side in SIDES {
            self.clutter(70, [-0.16, 0.2], [0.006, 0.004, 0.003], Recess, |x, up| {
                at(x, up * 0.014, side * 0.0185)
            });
        }
    }
}
