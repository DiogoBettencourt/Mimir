//! A small cube of noise that repeats in every direction. It adds detail to the ground and the clouds
//! that is finer than their pictures.

/// Points along each side.
pub const SIZE: usize = 64;

/// How many squares of noise fit along a side, and how strong they are.
const LAYERS: [(usize, f32); 4] = [(5, 0.42), (10, 0.3), (20, 0.2), (32, 0.12)];

fn chance(x: usize, y: usize, z: usize, layer: usize) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ (layer as u32 + 1).wrapping_mul(0x9e37_79b9);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x7feb_352d);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x846c_a68b);
    ((hash ^ (hash >> 16)) & 0xffff) as f32 / 65535.0
}

/// How high the noise is everywhere, from 0 to about 1.
fn heights() -> Vec<f32> {
    let mut heights = vec![0.0; SIZE * SIZE * SIZE];
    for (layer, (cells, strength)) in LAYERS.into_iter().enumerate() {
        let corners: Vec<f32> = (0..cells * cells * cells)
            .map(|at| chance(at % cells, at / cells % cells, at / cells / cells, layer))
            .collect();
        // The corners on both sides of a point, and how close it is to the second.
        let between: Vec<_> = (0..SIZE)
            .map(|at| {
                let place = (at * cells) as f32 / SIZE as f32;
                let (first, share) = (place as usize, place.fract());
                let share = share * share * (3.0 - 2.0 * share);
                (first, (first + 1) % cells, share)
            })
            .collect();
        for (at, height) in heights.iter_mut().enumerate() {
            let (x0, x1, x) = between[at % SIZE];
            let (y0, y1, y) = between[at / SIZE % SIZE];
            let (z0, z1, z) = between[at / SIZE / SIZE];
            let mix = |one: f32, other: f32, share: f32| one + (other - one) * share;
            let row = |y: usize, z: usize| {
                let start = (z * cells + y) * cells;
                mix(corners[start + x0], corners[start + x1], x)
            };
            let side = |z| mix(row(y0, z), row(y1, z), y);
            *height += strength * mix(side(z0), side(z1), z);
        }
    }
    heights
}

/// Four bytes for each point: which way the noise rises, and how high it is.
pub fn pixels() -> Vec<u8> {
    let heights = heights();
    let height =
        |x: usize, y: usize, z: usize| heights[((z % SIZE) * SIZE + y % SIZE) * SIZE + x % SIZE];
    let byte = |share: f32| (share.clamp(0.0, 1.0) * 255.0) as u8;
    let before = SIZE - 1;
    let mut pixels = Vec::with_capacity(heights.len() * 4);
    for z in 0..SIZE {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let rise = [
                    height(x + 1, y, z) - height(x + before, y, z),
                    height(x, y + 1, z) - height(x, y + before, z),
                    height(x, y, z + 1) - height(x, y, z + before),
                ];
                pixels.extend(rise.map(|rise| byte(rise * 1.6 + 0.5)));
                pixels.push(byte((height(x, y, z) / 1.04 - 0.5) * 1.8 + 0.5));
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_is_even_and_repeats_without_a_seam() {
        let pixels = pixels();
        assert_eq!(pixels.len(), SIZE * SIZE * SIZE * 4);
        for part in 0..4 {
            let sum: usize = pixels
                .iter()
                .skip(part)
                .step_by(4)
                .map(|&byte| usize::from(byte))
                .sum();
            let average = sum / (pixels.len() / 4);
            assert!((115..=140).contains(&average), "part {part} is {average}");
        }
        let heights = heights();
        let step = |one: usize, other: usize| (heights[one] - heights[other]).abs();
        let rows = || (0..heights.len()).step_by(SIZE);
        let inside = rows().map(|row| step(row, row + 1)).fold(0.0, f32::max);
        let seam = rows()
            .map(|row| step(row, row + SIZE - 1))
            .fold(0.0, f32::max);
        assert!(seam < inside * 1.5, "{seam} at the seam, {inside} inside");
    }
}
