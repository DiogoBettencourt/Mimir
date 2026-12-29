//! The land that players hold, as a map of colours from above: every planet pulls on the space
//! around it, and each place belongs to whoever pulls the hardest. So land of the same player grows
//! together, and where two meet there is a front.

use glam::{DVec2, DVec3, Vec3};

/// Points along each side of the map.
pub const GRID: usize = 160;
/// Colours that players can have. More players share them.
pub const COLOURS: usize = 8;
/// How hard someone has to pull on a place to hold it. One planet reaches this at the distance
/// `reach`, and more planets further out.
const LEAST: f32 = 0.25;
/// From this much more than anyone else on, a place counts as safe.
const SAFE: f32 = 0.5;

/// The planets that a player holds in one system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Land {
    pub place: DVec3,
    pub player: usize,
    pub planets: f32,
}

/// Where the map lies: flat, at the height of the systems that it is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Its corner in the north-west, and its width.
    pub low: DVec2,
    pub width: f64,
    pub height: f64,
    /// How far the land of one planet goes.
    pub reach: f64,
    /// How much higher and lower than each other the systems are, compared to the width.
    pub steep: f64,
}

impl Ground {
    /// Large enough for all of the places, or nothing without two of them.
    pub fn around(places: &[DVec3]) -> Option<Self> {
        let first = *places.first()?;
        let (mut low, mut high) = (first, first);
        for place in places {
            (low, high) = (low.min(*place), high.max(*place));
        }
        let size = high - low;
        let extent = size.x.max(size.z);
        if extent <= 0.0 {
            return None;
        }
        let reach = extent * 0.13;
        let width = extent + reach * 7.0;
        let middle = (low + high) / 2.0;
        Some(Self {
            low: DVec2::new(middle.x, middle.z) - width / 2.0,
            width,
            height: middle.y,
            reach,
            steep: size.y / extent,
        })
    }

    /// Where a place is on the map, from 0 to 1.
    pub fn spot(&self, place: DVec3) -> DVec2 {
        (DVec2::new(place.x, place.z) - self.low) / self.width
    }

    /// The map as red, green, blue and hold of each point. A hold of 128 is a border, more is
    /// inside, and less is land of nobody.
    pub fn paint(&self, lands: &[Land], colours: &[Vec3; COLOURS]) -> Vec<u8> {
        let reach = (self.reach / self.width) as f32;
        let spots = lands.iter().map(|land| {
            let spot = self.spot(land.place).as_vec2();
            (spot, land.player % COLOURS, land.planets)
        });
        let spots: Vec<_> = spots.collect();
        let mut picture = Vec::with_capacity(GRID * GRID * 4);
        for index in 0..GRID * GRID {
            let (x, z) = (index % GRID, index / GRID);
            let here = (glam::Vec2::new(x as f32, z as f32) + 0.5) / GRID as f32;
            let mut pull = [0.0_f32; COLOURS];
            for (spot, player, planets) in &spots {
                let near = 1.0 + spot.distance_squared(here) / (reach * reach);
                pull[*player] += planets / (near * near);
            }
            let (mut first, mut second, mut holder) = (0.0, 0.0, 0);
            for (player, pull) in pull.into_iter().enumerate() {
                if pull > first {
                    (second, first, holder) = (first, pull, player);
                } else if pull > second {
                    second = pull;
                }
            }
            let hold = ((first - LEAST.max(second)) / SAFE).clamp(-1.0, 1.0);
            let colour = if first > 0.0 {
                colours[holder]
            } else {
                Vec3::ZERO
            };
            picture.extend((colour * 255.0).to_array().map(|part| part as u8));
            picture.push((128.0 + hold * 127.0) as u8);
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ground: &Ground, picture: &[u8], place: DVec3) -> ([u8; 3], u8) {
        let spot = (ground.spot(place) * GRID as f64).as_uvec2();
        let index = (spot.x as usize + spot.y as usize * GRID) * 4;
        let point = &picture[index..index + 4];
        ([point[0], point[1], point[2]], point[3])
    }

    #[test]
    fn land_grows_together_and_meets_at_a_front() {
        let place = |x: f64| DVec3::new(x, 0.0, 0.0);
        let places = [place(0.0), place(2_000.0), place(10_000.0)];
        let ground = Ground::around(&places).unwrap();
        let mut colours = [Vec3::ZERO; COLOURS];
        (colours[1], colours[2]) = (Vec3::X, Vec3::Y);
        let (red, green) = ([255, 0, 0], [0, 255, 0]);
        let land = |place, player, planets| Land {
            place,
            player,
            planets,
        };
        let empty = ground.paint(&[], &colours);
        assert!(empty.iter().skip(3).step_by(4).all(|hold| *hold < 128));

        let mut lands = vec![land(places[0], 1, 1.0), land(places[1], 1, 1.0)];
        let picture = ground.paint(&lands, &colours);
        // Between two systems of the same player, but not far out.
        let (colour, hold) = at(&ground, &picture, place(1_000.0));
        assert!(colour == red && hold > 128);
        assert!(at(&ground, &picture, places[2]).1 < 128);

        lands.push(land(places[2], 2, 4.0));
        let picture = ground.paint(&lands, &colours);
        let line = (0..100).map(|step| at(&ground, &picture, place(f64::from(step) * 100.0)));
        let line: Vec<_> = line.collect();
        assert_eq!((line[0].0, line[99].0), (red, green));
        let changes = line.windows(2).filter(|two| two[0].0 != two[1].0);
        assert_eq!(changes.count(), 1, "one front");
        assert!(Ground::around(&places[..1]).is_none());
    }
}
