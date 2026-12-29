//! The land that players hold, as a map of colours from above: a small patch around each system
//! where someone holds planets, larger with every planet. Only whole systems reach further, to other
//! whole systems of the same player and to a front with those of others. Everything else is nobody's.

use glam::{DVec2, DVec3, Vec2, Vec3};

/// Points along each side of the map.
pub const GRID: usize = 192;
/// Colours that players can have. More players share them.
pub const COLOURS: usize = 8;
/// How far inside its border a place counts as safe, in reaches.
const SAFE: f32 = 2.0;
/// How much further the land of a whole system goes.
const WHOLE: f32 = 1.5;
/// How wide the land between two whole systems is, on each side of its middle, and how far apart
/// they can be, in reaches.
const BRIDGE: f32 = 0.9;
const APART: f32 = 10.0;

/// The planets that a player holds in one system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Land {
    pub place: DVec3,
    pub player: usize,
    pub planets: f32,
    /// Whether this is the whole system.
    pub whole: bool,
}

/// Where the map lies: flat, at the height of the systems that it is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Its corner in the north-west, and its width.
    pub low: DVec2,
    pub width: f64,
    pub height: f64,
    /// How far the land of one planet goes, unless another system is close.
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
        let reach = extent * 0.036;
        let width = extent + reach * 8.0;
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
    /// inside, and less is land of nobody. `places` are all systems of the war: the patch of a
    /// system leaves the others alone until it is a whole one.
    pub fn paint(&self, lands: &[Land], places: &[DVec3], colours: &[Vec3; COLOURS]) -> Vec<u8> {
        // Everything in reaches.
        let scale = (self.width / self.reach) as f32;
        let on_map = |place: DVec3| self.spot(place).as_vec2() * scale;
        let patches = lands.iter().map(|land| {
            let middle = on_map(land.place);
            let others = places.iter().filter(|place| **place != land.place);
            let closest = others.map(|place| on_map(*place).distance(middle));
            let room = closest.fold(f32::MAX, f32::min) / 2.0;
            let enemies = lands.iter().filter(|one| one.player != land.player);
            let enemies = enemies.filter(|one| one.place != land.place);
            let enemy = enemies.map(|one| on_map(one.place).distance(middle));
            let enemy = enemy.fold(f32::MAX, f32::min).max(1.0);
            let size = land.planets.sqrt();
            let size = match land.whole {
                // Up to a front with others, but not over them.
                true => (size * WHOLE).min(enemy * 0.6),
                false => size.min(room.max(0.6)),
            };
            // Players who share a system have a side of it each.
            let here = lands.iter().filter(|one| one.place == land.place);
            let aside = match here.count() {
                1 => Vec2::ZERO,
                _ => Vec2::from_angle(land.player as f32 * 2.4) * size * 0.6,
            };
            Patch {
                ends: [middle + aside; 2],
                size,
                player: land.player % COLOURS,
            }
        });
        let mut patches: Vec<_> = patches.collect();
        let whole: Vec<_> = lands.iter().filter(|land| land.whole).collect();
        for (index, one) in whole.iter().enumerate() {
            for other in &whole[..index] {
                let ends = [on_map(one.place), on_map(other.place)];
                if one.player == other.player && ends[0].distance(ends[1]) < APART {
                    patches.push(Patch {
                        ends,
                        size: BRIDGE,
                        player: one.player % COLOURS,
                    });
                }
            }
        }

        let mut picture = Vec::with_capacity(GRID * GRID * 4);
        for index in 0..GRID * GRID {
            let (x, z) = (index % GRID, index / GRID);
            let here = (Vec2::new(x as f32, z as f32) + 0.5) * scale / GRID as f32;
            let mut inside = [-SAFE; COLOURS];
            for patch in &patches {
                let own = &mut inside[patch.player];
                *own = own.max(patch.inside(here));
            }
            let (mut first, mut second, mut holder) = (-SAFE, -SAFE, 0);
            for (player, inside) in inside.into_iter().enumerate() {
                if inside > first {
                    (second, first, holder) = (first, inside, player);
                } else if inside > second {
                    second = inside;
                }
            }
            // The border is where nobody holds anything, or in the middle between two players.
            let hold = (first.min((first - second) / 2.0) / SAFE).clamp(-1.0, 1.0);
            let hold = if first < 0.0 { first / SAFE } else { hold };
            picture.extend((colours[holder] * 255.0).to_array().map(|part| part as u8));
            picture.push((128.0 + hold * 127.0) as u8);
        }
        picture
    }
}

/// Everything within `size` of the line between two places, which may be the same.
struct Patch {
    ends: [Vec2; 2],
    size: f32,
    player: usize,
}

impl Patch {
    /// How far a place is inside, or outside if this is negative.
    fn inside(&self, place: Vec2) -> f32 {
        let [from, to] = self.ends;
        let line = to - from;
        let along = (place - from).dot(line) / line.length_squared().max(f32::MIN_POSITIVE);
        self.size - place.distance(from + line * along.clamp(0.0, 1.0))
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
    fn land_is_small_until_whole_systems_join() {
        let place = |x: f64| DVec3::new(x, 0.0, 0.0);
        let places = [place(0.0), place(2_000.0), place(10_000.0)];
        let ground = Ground::around(&places).unwrap();
        let mut colours = [Vec3::ZERO; COLOURS];
        (colours[1], colours[2]) = (Vec3::X, Vec3::Y);
        let (red, green) = ([255, 0, 0], [0, 255, 0]);
        let land = |place, player, planets, whole| Land {
            place,
            player,
            planets,
            whole,
        };
        let paint = |lands: &[Land]| ground.paint(lands, &places, &colours);
        let share = |picture: &[u8]| {
            let held = picture
                .iter()
                .skip(3)
                .step_by(4)
                .filter(|hold| **hold > 128);
            held.count() as f64 / (GRID * GRID) as f64
        };
        assert_eq!(share(&paint(&[])), 0.0);

        // A planet is a foothold, and more of them in the same system take more space.
        let one = paint(&[land(places[0], 1, 1.0, false)]);
        assert_eq!(at(&ground, &one, places[0]).0, red);
        assert!(
            share(&one) > 0.001 && share(&one) < 0.004,
            "{}",
            share(&one)
        );
        let more = paint(&[land(places[0], 1, 4.0, false)]);
        assert!(share(&more) > share(&one) * 2.0 && share(&more) < 0.015);

        // Two systems only join once both are whole, and not across half of the war.
        let two = |whole| {
            paint(&[
                land(places[0], 1, 4.0, true),
                land(places[1], 1, 4.0, whole),
            ])
        };
        assert!(at(&ground, &two(false), place(1_150.0)).1 < 128);
        let (colour, hold) = at(&ground, &two(true), place(1_000.0));
        assert!(colour == red && hold > 128);
        let far = paint(&[land(places[1], 1, 4.0, true), land(places[2], 1, 4.0, true)]);
        assert!(at(&ground, &far, place(6_000.0)).1 < 128);

        // A foothold next to a whole system of someone else is still there.
        let next = paint(&[
            land(places[0], 1, 9.0, true),
            land(places[1], 2, 1.0, false),
        ]);
        assert_eq!(at(&ground, &next, places[1]).0, green);

        // Players who share a system both show, with one front between them.
        let both = paint(&[
            land(places[2], 1, 2.0, false),
            land(places[2], 2, 2.0, false),
        ]);
        let held = |colour: [u8; 3]| {
            let points = both.chunks(4);
            points
                .filter(|one| one[..3] == colour && one[3] > 128)
                .count()
        };
        assert!(held(red) > 20 && held(green) > 20);
        assert!(Ground::around(&places[..1]).is_none());
    }
}
