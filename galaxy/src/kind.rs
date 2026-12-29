//! What kind of star a system has, from its level and one random byte.

use crate::stars::Packed;

/// What a star is, for people.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kind {
    pub label: &'static str,
    /// The temperature of its surface in kelvin.
    pub heat: f32,
    /// How much light it gives, compared to our sun.
    pub light: f32,
}

/// The share of a level that a kind makes up, out of 256. Then its name, the lowest and highest
/// heat in kelvin, and the light of the faintest one.
type Row = (u16, &'static str, f32, f32, f32);

const FAINT: &[Row] = &[
    (232, "Red dwarf", 2500.0, 3800.0, 0.02),
    (14, "White dwarf", 6500.0, 16_000.0, 0.01),
    (10, "Brown dwarf", 1300.0, 2300.0, 0.001),
];
const SMALL: &[Row] = &[
    (230, "Orange dwarf", 3900.0, 5200.0, 0.1),
    (26, "White dwarf", 9000.0, 24_000.0, 0.03),
];
const MIDDLING: &[Row] = &[
    (196, "Yellow dwarf", 5200.0, 6000.0, 0.5),
    (60, "Orange dwarf", 4700.0, 5200.0, 0.4),
];
const BRIGHT: &[Row] = &[
    (206, "Yellow-white star", 6000.0, 7500.0, 1.8),
    (50, "Orange subgiant", 4600.0, 5400.0, 3.0),
];
const WHITE: &[Row] = &[
    (150, "White star", 7500.0, 10_000.0, 8.0),
    (98, "Orange giant", 4000.0, 5000.0, 20.0),
    (8, "Neutron star", 60_000.0, 90_000.0, 0.1),
];
const GIANT: &[Row] = &[
    (110, "Blue-white star", 10_000.0, 16_000.0, 60.0),
    (140, "Red giant", 3200.0, 4300.0, 120.0),
    (6, "Black hole with a companion", 12_000.0, 30_000.0, 100.0),
];
const HOT: &[Row] = &[
    (170, "Blue star", 15_000.0, 28_000.0, 600.0),
    (86, "Red giant", 3000.0, 3900.0, 700.0),
];
const GREAT: &[Row] = &[
    (170, "Blue giant", 20_000.0, 36_000.0, 8000.0),
    (86, "Red supergiant", 3000.0, 3800.0, 9000.0),
];
const GREATEST: &[Row] = &[
    (176, "Blue supergiant", 18_000.0, 45_000.0, 100_000.0),
    (80, "Red hypergiant", 3100.0, 4000.0, 150_000.0),
];

fn rows(level: u8) -> &'static [Row] {
    match level {
        13.. => FAINT,
        12 => SMALL,
        11 => MIDDLING,
        10 => BRIGHT,
        9 => WHITE,
        8 => GIANT,
        7 => HOT,
        4..=6 => GREAT,
        _ => GREATEST,
    }
}

impl Kind {
    pub fn of(level: u8, star: Packed) -> Self {
        let mut roll = u16::from(star.kind());
        let rows = rows(level);
        let row = rows.iter().find(|row| {
            let here = roll < row.0;
            if !here {
                roll -= row.0;
            }
            here
        });
        let &(size, label, low, high, light) = row.unwrap_or(&rows[0]);
        Self {
            label,
            heat: low + (high - low) * f32::from(roll) / f32::from(size),
            light: light * (1.0 + 3.0 * f32::from(star.light()) / 255.0),
        }
    }
}

/// The colour of a glowing body, as the light of its red, green and blue. The strongest is 1.
pub fn colour(heat: f32) -> [f32; 3] {
    // Close to the colours of a black body between 1,000 and 40,000 kelvin.
    let warm = (heat.clamp(1000.0, 40_000.0) / 6600.0).min(1.0);
    let cold = (6600.0 / heat.clamp(6600.0, 40_000.0)).min(1.0);
    let red = 0.35 + 0.65 * cold;
    let green = if heat < 6600.0 {
        warm.powf(1.15)
    } else {
        0.52 + 0.48 * cold
    };
    let blue = (warm * 1.28 - 0.28).max(0.02).powf(1.5);
    [red, green, blue]
}

/// The colours of all stars, as red, green, blue and nothing for each random byte, level after
/// level.
pub fn palette() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(14 * 256 * 4);
    for level in 0..14 {
        for roll in 0..256_u32 {
            let kind = Kind::of(level, Packed([0, roll << 24]));
            let [r, g, b] = colour(kind.heat).map(|part| (part * 255.0) as u8);
            pixels.extend([r, g, b, 255]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shares_of_each_level_add_up() {
        for level in 0..14 {
            let sum: u16 = rows(level).iter().map(|row| row.0).sum();
            assert_eq!(sum, 256, "level {level}");
        }
        assert_eq!(palette().len(), 14 * 256 * 4);
    }

    #[test]
    fn cool_stars_are_red_and_hot_stars_are_blue() {
        let [red, _, blue] = colour(3000.0);
        assert!(red > blue * 3.0);
        let [red, _, blue] = colour(25_000.0);
        assert!(blue > red * 1.5);
    }
}
