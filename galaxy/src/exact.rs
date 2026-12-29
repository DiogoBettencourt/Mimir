//! Arithmetic that gives the same bits on every device.
//!
//! Each device has its own `exp` and `sin`, which differ in the last digits. A star at the edge of
//! a decision would then exist on a phone and not on a computer. Adding, multiplying, dividing and
//! square roots are exact by the IEEE standard, so everything here uses only those.

use std::f64::consts::{FRAC_PI_2, LN_2, SQRT_2};

/// Scrambles a number, so that neighbours have nothing in common. The end of SplitMix64.
#[inline(always)]
pub const fn mix(number: u64) -> u64 {
    let number = (number ^ (number >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let number = (number ^ (number >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    number ^ (number >> 31)
}

/// The highest 24 bits as a number from 0 up to 1.
#[inline(always)]
pub fn share(random: u64) -> f32 {
    (random >> 40) as f32 / 16_777_216.0
}

pub fn exp(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    let whole = (x / LN_2 + 0.5).floor();
    let rest = x - whole * LN_2;
    let mut sum = 1.0;
    for step in (1..=12).rev() {
        sum = 1.0 + sum * rest / f64::from(step);
    }
    sum * f64::from_bits(((whole as i64 + 1023) as u64) << 52)
}

/// Of a number above 0.
pub fn ln(x: f64) -> f64 {
    let bits = x.to_bits();
    let mut power = (bits >> 52) as i64 - 1023;
    let mut part = f64::from_bits((bits & ((1 << 52) - 1)) | (1023 << 52));
    if part > SQRT_2 {
        part /= 2.0;
        power += 1;
    }
    let ratio = (part - 1.0) / (part + 1.0);
    let square = ratio * ratio;
    let mut sum = 0.0;
    for step in (0..10).rev() {
        sum = sum * square + 1.0 / f64::from(2 * step + 1);
    }
    2.0 * ratio * sum + power as f64 * LN_2
}

pub fn sin_cos(angle: f64) -> (f64, f64) {
    let quarter = (angle / FRAC_PI_2 + 0.5).floor();
    let rest = angle - quarter * FRAC_PI_2;
    let square = rest * rest;
    let (mut sin, mut cos) = (1.0, 1.0);
    for step in (1..=8).rev() {
        let step = f64::from(2 * step);
        sin = 1.0 - sin * square / (step * (step + 1.0));
        cos = 1.0 - cos * square / (step * (step - 1.0));
    }
    sin *= rest;
    match (quarter as i64).rem_euclid(4) {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_agree_with_the_usual_functions() {
        for step in -400..400 {
            let x = f64::from(step) * 0.173;
            assert!((exp(x) / x.exp() - 1.0).abs() < 1e-12, "exp {x}");
            let (sin, cos) = sin_cos(x);
            assert!((sin - x.sin()).abs() < 1e-11, "sin {x}");
            assert!((cos - x.cos()).abs() < 1e-11, "cos {x}");
            let above = x.exp();
            assert!((ln(above) - x).abs() < 1e-11, "ln {above}");
        }
        assert_eq!(exp(-1e9), 0.0);
    }

    #[test]
    fn they_never_change_by_a_single_bit() {
        // These were written down on x86-64. The browser test checks the whole galaxy instead.
        let all = [exp(-1.7), ln(26_000.0), sin_cos(4.2).0, sin_cos(4.2).1];
        let sum = all.iter().fold(0, |sum, one| mix(sum ^ one.to_bits()));
        assert_eq!(sum, 14_702_249_450_675_423_194);
    }
}
