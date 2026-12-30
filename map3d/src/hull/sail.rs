//! A slender hull that was grown rather than built, under tall sails that catch the light of the star.

use super::{
    Made::{Banner, Brass, Cloth, Fire, Recess, Smooth, Window},
    SIDES, Yard, at,
};
use std::f32::consts::PI;

use glam::Vec3;

impl Yard {
    pub(super) fn sail_ship(&mut self) {
        let full = self.full;
        let (steps, sides) = if full { (44_u8, 20) } else { (10, 6) };
        // A long needle that rises a little towards both ends.
        let line: Vec<_> = (0..=steps)
            .map(|step| {
                let share = f32::from(step) / f32::from(steps);
                let x = -0.48 + 1.05 * share;
                let y = 0.05 * (share - 0.42).powi(2) * 2.0 - 0.01;
                let wide =
                    0.043 * (share * 0.93 + 0.07).powf(0.55) * (1.0 - share).powf(0.62) * 1.75;
                (at(x, y, 0.0), [wide * 0.72 + 0.0004, wide + 0.0004])
            })
            .collect();
        self.body(&line, sides, 1.0, Smooth);
        for side in SIDES {
            // A blade on both sides of the bow, open at the back.
            self.horn(
                [
                    at(-0.12, -0.016, side * 0.04),
                    at(0.12, -0.03, side * 0.115),
                    at(0.43, -0.004, side * 0.034),
                ],
                [0.011, 0.0006],
                Smooth,
            );
            self.horn(
                [
                    at(-0.1, 0.008, side * 0.046),
                    at(0.14, 0.016, side * 0.05),
                    at(0.34, 0.012, side * 0.02),
                ],
                [0.0045, 0.0006],
                Banner,
            );
            // Engines on arms.
            self.pod(at(-0.36, -0.03, side * 0.088), 0.13, 0.016);
            self.horn(
                [
                    at(-0.24, 0.0, side * 0.03),
                    at(-0.28, -0.005, side * 0.075),
                    at(-0.36, -0.03, side * 0.088),
                ],
                [0.01, 0.006],
                Smooth,
            );
        }
        self.pod(at(-0.41, 0.004, 0.0), 0.12, 0.021);

        // The great sail, a smaller one behind it, and one on each side.
        self.sail(at(-0.02, 0.016, 0.0), at(-0.2, 0.33, 0.0), 0.2);
        self.sail(at(-0.24, 0.016, 0.0), at(-0.37, 0.2, 0.0), 0.11);
        for side in SIDES {
            self.sail(
                at(-0.1, -0.012, side * 0.03),
                at(-0.26, -0.13, side * 0.18),
                0.13,
            );
        }
        if !full {
            return;
        }
        // Gems along the back, and guns below.
        for index in 0..9_u8 {
            let x = 0.04 + f32::from(index) * 0.045;
            let place = at(x, 0.031 - (x - 0.04) * 0.028, 0.0);
            self.body(
                &[
                    (place - Vec3::X * 0.009, [0.0002; 2]),
                    (place, [0.0045, 0.0055]),
                    (place + Vec3::X * 0.009, [0.0002; 2]),
                ],
                8,
                1.0,
                if index % 3 == 0 { Window } else { Banner },
            );
        }
        for side in SIDES {
            for index in 0..5_u8 {
                let x = -0.06 + f32::from(index) * 0.05;
                let z = side * (0.036 - x * 0.03);
                self.horn(
                    [
                        at(x, -0.018, z),
                        at(x + 0.02, -0.036, z * 1.2),
                        at(x + 0.075, -0.032, z * 1.15),
                    ],
                    [0.004, 0.0011],
                    if index % 2 == 0 { Recess } else { Brass },
                );
            }
        }
    }

    fn pod(&mut self, middle: Vec3, long: f32, wide: f32) {
        let part = |x: f32, share: f32| (middle + Vec3::X * x * long, [wide * share; 2]);
        self.body(
            &[
                part(-0.6, 0.66),
                part(-0.45, 0.92),
                part(-0.15, 1.0),
                part(0.25, 0.7),
                part(0.6, 0.02),
            ],
            if self.full { 14 } else { 6 },
            1.0,
            Smooth,
        );
        let end = middle - Vec3::X * 0.6 * long;
        self.bar(
            end + Vec3::X * 0.002,
            end - Vec3::X * 0.001,
            [wide * 0.6; 2],
            Fire,
            12,
        );
    }

    /// A curved sail from its foot to its tip, on a mast along its front.
    fn sail(&mut self, foot: Vec3, tip: Vec3, wide: f32) {
        let steps = if self.full { 14_u8 } else { 4 };
        let mast = |share: f32| foot.lerp(tip, share) + Vec3::X * (share * PI).sin() * wide * 0.3;
        // It bulges to one side of the mast.
        let side = (tip - foot).cross(Vec3::X).normalize_or(Vec3::Z);
        let share = |step: u8| f32::from(step) / f32::from(steps);
        let rows: Vec<Vec<Vec3>> = (0..=steps)
            .map(|row| {
                let up = share(row);
                let long = wide * (0.5 + 0.8 * up) * (1.0 - up.powi(3)).max(0.0) + 0.0005;
                (0..=steps)
                    .map(|step| {
                        let back = share(step);
                        mast(up) - Vec3::X * back * long
                            + (tip - foot) * back * up * 0.12
                            + side * (back * PI).sin() * (up * PI).sin() * wide * 0.09
                    })
                    .collect()
            })
            .collect();
        self.sheet(&rows, Cloth);
        for step in 0..steps {
            let [from, to] = [share(step), share(step + 1)];
            let size = |share: f32| 0.0046 * (1.0 - share * 0.8);
            self.bar(mast(from), mast(to), [size(from), size(to)], Smooth, 6);
        }
        // Ribs that hold the cloth.
        if self.full {
            for row in [3, 6, 9, 12] {
                for pair in rows[row].windows(2) {
                    self.bar(pair[0], pair[1], [0.0011; 2], Brass, 4);
                }
            }
        }
    }
}
