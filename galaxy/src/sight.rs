//! Finds the stars that can be seen, and leaves everything else unmade.
//!
//! It starts with the cube around the whole galaxy and opens a cube only if it is close enough for
//! the fainter stars inside to be seen, and if it is on the screen. Each level adds about the same
//! number of cubes, so the work grows with the depth of the zoom and not with the size of the
//! galaxy.

use glam::{DVec3, Vec2, Vec3};

use crate::{
    address::{Address, Cell, DEEPEST},
    camera::Camera,
    pool::{BLOCK, Pool},
    shape::Shape,
    stars::{Packed, address_of, expected, stars},
};

/// The nearest and furthest that a cube is opened, compared to its width.
const REACH: (f32, f32) = (0.5, 120.0);
/// The most cubes to look at. A view that rests needs up to 140,000. More only come up when it has
/// jumped far, and then the reach is much too long and most of them would not be needed.
const MOST_LOOKED: u32 = 250_000;
/// Cubes a little outside the screen are made too, so that they are there when the view turns.
const MARGIN: f32 = 1.12;

/// A block of stars to draw, as the graphics chip gets it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Batch {
    /// The corner of its cube, from the eye, in light years.
    pub corner: [f32; 3],
    pub side: f32,
    pub block: f32,
    pub level: f32,
}

/// What one look at the sky cost.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cost {
    /// Cubes that were looked at, that are in view, and that were made.
    pub looked: u32,
    pub cubes: u32,
    pub made: u32,
    /// Stars in the cubes that are in view.
    pub stars: u32,
    /// About how many more there are in the cubes that are still missing.
    pub expected: f32,
    /// Whether some cubes are still missing, because there was no time to make them.
    pub missing: bool,
}

pub struct Sight {
    /// A star can be seen from as far as this many times the width of its cube.
    pub reach: f32,
    /// How many stars to draw. The reach follows it.
    pub budget: u32,
    /// How boldly the reach changes, up to 1. It halves whenever the reach turns around, because
    /// far away a small step can bring in a whole new level of cubes, and the next one lose it.
    boldness: f32,
    grew: bool,
    pub batches: Vec<Batch>,
    /// The cubes in view.
    cells: Vec<Cell>,
    /// Cubes of one level to look at, and those of the next.
    here: Vec<Cell>,
    deeper: Vec<Cell>,
}

impl Sight {
    pub fn new(budget: u32) -> Self {
        Self {
            reach: 3.0,
            budget,
            boldness: 1.0,
            grew: true,
            batches: Vec::new(),
            cells: Vec::new(),
            here: Vec::new(),
            deeper: Vec::new(),
        }
    }

    /// Finds what `camera` sees, and makes stars that are missing, for up to `allowance` of work.
    /// Returns what that took, and whether another look would find something else.
    pub fn look(
        &mut self,
        camera: &Camera,
        shape: &Shape,
        pool: &mut Pool,
        allowance: u64,
    ) -> (Cost, bool) {
        pool.begin();
        let mut cost = Cost::default();
        self.batches.clear();
        self.cells.clear();
        self.here.clear();
        self.here.push(Cell::ALL);
        let end = pool.work + allowance;
        let window = Window::new(camera);

        'all: while !self.here.is_empty() {
            self.deeper.clear();
            for &cell in &self.here {
                if cost.looked >= MOST_LOOKED {
                    cost.missing = true;
                    break 'all;
                }
                cost.looked += 1;
                let side = cell.side() as f32;
                let corner = (cell.corner() - camera.eye).as_vec3();
                if !window.shows(corner, side, self.reach) {
                    continue;
                }
                let entry = match pool.known(cell) {
                    Some(entry) => Some(entry),
                    // Asked last, because it takes the longest.
                    None if shape.most(cell) <= 0.0 => continue,
                    // Large cubes come first, so the brightest stars are never missing for long.
                    None if pool.work >= end => None,
                    None => {
                        cost.made += 1;
                        pool.make(shape, cell)
                    }
                };
                if let Some(entry) = entry {
                    cost.cubes += 1;
                    cost.stars += entry.count;
                    self.cells.push(cell);
                    self.batches.extend(pool.blocks(entry).map(|block| Batch {
                        corner: corner.to_array(),
                        side,
                        block: f32::from(block),
                        level: f32::from(cell.level()),
                    }));
                } else {
                    cost.missing = true;
                    cost.expected += expected(shape, cell);
                }
                if cell.level() < DEEPEST {
                    self.deeper.extend(cell.parts());
                }
            }
            std::mem::swap(&mut self.here, &mut self.deeper);
        }
        let settled = self.follow(&cost, pool);
        (cost, cost.missing || !settled)
    }

    /// Changes the reach so that the next look has about as many stars as the budget. The number
    /// grows with the volume, so with the third power of the reach. Returns whether it is right.
    fn follow(&mut self, cost: &Cost, pool: &Pool) -> bool {
        let room = |most: usize, used: usize| used as f32 / (most as f32 * 0.8);
        // The missing ones count too, so that none are made only to turn out to be too many.
        let full = ((cost.stars as f32 + cost.expected) / self.budget as f32)
            .max(room(pool.stars.len() / BLOCK, self.batches.len()))
            .max(room(pool.most_cubes(), self.cells.len()))
            .max(room(MOST_LOOKED as usize, cost.looked as usize));
        // While stars are missing, there are not too few.
        if (0.93..1.07).contains(&full) || (cost.missing && full < 1.0) {
            return true;
        }
        let before = self.reach;
        let grows = full < 1.0;
        self.boldness = match grows == self.grew {
            true => (self.boldness * 1.15).min(1.0),
            false => self.boldness * 0.4,
        };
        self.grew = grows;
        let step = full
            .max(0.05)
            .powf(-1.0 / 3.0)
            .clamp(if cost.missing { 0.7 } else { 0.85 }, 1.08);
        let step = 1.0 + (step - 1.0) * self.boldness;
        self.reach = (before * step).clamp(REACH.0, REACH.1);
        if self.boldness < 0.02 && !grows {
            // As close as it gets. The next change of the view starts over.
            self.boldness = 1.0;
            return true;
        }
        (self.reach / before - 1.0).abs() < 1e-3
    }

    /// How bright a star looks: 1 at the edge of what can be seen, and 4 at half the distance.
    #[inline(always)]
    fn strength(&self, light: u8, side: f32, square: f32) -> f32 {
        let near = side * self.reach;
        near * near / square.max(1e-12) * glow(light)
    }

    /// Calls `each` with every star in view that `wanted` may be interested in, by the middle of
    /// its cube from the eye and half of its width.
    fn visit(
        &self,
        camera: &Camera,
        pool: &Pool,
        wanted: impl Fn(Vec3, f32) -> bool,
        mut each: impl FnMut((Cell, Packed), Vec3, f32),
    ) {
        for &cell in &self.cells {
            let side = cell.side() as f32;
            let corner = (cell.corner() - camera.eye).as_vec3();
            if !wanted(corner + side / 2.0, side / 2.0) {
                continue;
            }
            for star in pool.stars_of(cell) {
                let offset = corner + Vec3::from_array(star.share()) * side;
                let strength = self.strength(star.light(), side, offset.length_squared());
                if strength > 1.0 {
                    each((cell, star), offset, strength);
                }
            }
        }
    }

    /// The stars under a finger, the most likely one first, each with a score. Bright ones are
    /// easier to hit. `within` is how many CSS pixels away from it they may be.
    pub fn pick(
        &self,
        camera: &Camera,
        shape: &Shape,
        pool: &Pool,
        place: Vec2,
        within: f32,
        count: usize,
    ) -> Vec<(Address, f32)> {
        let ray = camera.ray(place).normalize();
        let slack = within / camera.scale();
        let near_ray = |middle: Vec3, half: f32| {
            let along = middle.dot(ray).max(0.0);
            (middle - ray * along).length() < half * 1.74 + along * slack
        };
        let mut found = Vec::with_capacity(count + 1);
        self.visit(camera, pool, near_ray, |star, offset, strength| {
            let Some(spot) = camera.place(offset) else {
                return;
            };
            let score = score(spot.distance(place) / within, strength);
            let least = found.get(count - 1).map_or(0.0, |(_, least)| *least);
            if score > least {
                let after = found.partition_point(|(_, one)| *one > score);
                found.insert(after, (star, score));
                found.truncate(count);
            }
        });
        addresses(shape, found)
    }

    /// The brightest stars on the screen that are stronger than `least`, brightest first.
    pub fn brightest(
        &self,
        camera: &Camera,
        shape: &Shape,
        pool: &Pool,
        count: usize,
        least: f32,
    ) -> Vec<(Address, f32)> {
        let mut found = Vec::with_capacity(count + 1);
        let least = std::cell::Cell::new(least.max(1.0));
        // Nearly all cubes are too far away for any of their stars, however bright, so those stars
        // are not made.
        let strong = |middle: Vec3, half: f32| {
            let closest = (middle.abs() - half).max(Vec3::ZERO).length_squared();
            self.strength(u8::MAX, half * 2.0, closest) > least.get()
        };
        self.visit(camera, pool, strong, |star, offset, strength| {
            if strength <= least.get() {
                return;
            }
            let inside = camera.place(offset).is_some_and(|spot| {
                spot.cmpgt(Vec2::splat(8.0)).all() && spot.cmplt(camera.screen.size - 8.0).all()
            });
            if inside {
                let after = found.partition_point(|(_, one)| *one > strength);
                found.insert(after, (star, strength));
                found.truncate(count);
                if found.len() == count {
                    least.set(found[count - 1].1);
                }
            }
        });
        addresses(shape, found)
    }
}

/// The addresses of stars that were found in their cubes.
fn addresses(shape: &Shape, found: Vec<((Cell, Packed), f32)>) -> Vec<(Address, f32)> {
    let address = |((cell, star), score)| Some((address_of(shape, cell, star)?, score));
    found.into_iter().filter_map(address).collect()
}

/// How likely it is that a finger means a star, by how far away it is, as a share of how far it may
/// be, and by how strong it looks. 0 or less for one that is too far away.
pub fn score(away: f32, strength: f32) -> f32 {
    (1.0 - away * away) * (0.5 + strength.log2())
}

/// How much light a star gives for its level, up to 1.
pub fn glow(light: u8) -> f32 {
    0.25 + 0.75 * f32::from(light) / 255.0
}

/// The star that is closest to a place, however faint it is.
pub fn nearest(shape: &Shape, place: DVec3) -> Option<Address> {
    let mut best = (f64::MAX, None);
    // Every level can have the closest one. Only cubes around the place matter.
    for level in 7..=DEEPEST {
        let side = Cell::around(level, place)?.side();
        for step in 0..27 {
            let step = DVec3::new(
                f64::from(step % 3 - 1),
                f64::from(step / 3 % 3 - 1),
                f64::from(step / 9 - 1),
            );
            let Some(cell) = Cell::around(level, place + step * side) else {
                continue;
            };
            let middle = cell.corner() + side / 2.0;
            let outside = ((middle - place).abs() - side / 2.0).max(DVec3::ZERO);
            if outside.length() > best.0 || outside.length() > 64.0 {
                continue;
            }
            stars(shape, cell, |index, star| {
                let away = star.position(cell).distance(place);
                if away < best.0 {
                    best = (away, Some(Address { cell, index }));
                }
            });
        }
    }
    best.1
}

/// The part of space that is on the screen.
struct Window {
    ahead: Vec3,
    /// The directions that point into the view from its four sides.
    sides: [Vec3; 4],
}

impl Window {
    fn new(camera: &Camera) -> Self {
        let [left, right, down, up] = camera.edges().map(|edge| edge * MARGIN);
        let Camera {
            ahead,
            right: x,
            up: y,
            ..
        } = *camera;
        let sides = [
            ahead * left + x,
            ahead * right - x,
            ahead * down + y,
            ahead * up - y,
        ];
        Self {
            ahead,
            sides: sides.map(Vec3::normalize),
        }
    }

    /// Whether stars of a cube can be seen, by its corner from the eye.
    #[inline(always)]
    fn shows(&self, corner: Vec3, side: f32, reach: f32) -> bool {
        let half = side / 2.0;
        let middle = corner + half;
        let outside = (middle.abs() - half).max(Vec3::ZERO);
        let furthest = side * reach;
        if outside.length_squared() > furthest * furthest {
            return false;
        }
        // Half of the cube's diagonal.
        let around = half * 1.7321;
        middle.dot(self.ahead) > -around
            && self.sides.iter().all(|side| middle.dot(*side) > -around)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Screen, View};
    use crate::stars::position;

    const SCREEN: Screen = Screen {
        size: Vec2::new(1280.0, 800.0),
        covered: [0.0; 4],
    };

    fn camera(focus: DVec3, distance: f64) -> Camera {
        let view = View {
            focus,
            distance,
            yaw: 0.6,
            pitch: 0.7,
        };
        Camera::new(&view, SCREEN)
    }

    /// Looks until nothing changes any more.
    fn settle(sight: &mut Sight, camera: &Camera, shape: &Shape, pool: &mut Pool) -> Cost {
        for _ in 0..200 {
            let (cost, again) = sight.look(camera, shape, pool, 100_000);
            if !again {
                return cost;
            }
        }
        panic!("it never settles");
    }

    #[test]
    fn the_number_of_stars_stays_in_the_budget_from_the_galaxy_to_one_star() {
        let shape = Shape::new();
        let mut pool = Pool::new(8192);
        let mut sight = Sight::new(150_000);
        for focus in [DVec3::ZERO, DVec3::new(-20_000.0, 0.0, 9_000.0)] {
            let mut distance = 120_000.0;
            while distance > 0.05 {
                let camera = camera(focus, distance);
                let cost = settle(&mut sight, &camera, &shape, &mut pool);
                assert!(cost.stars < 200_000, "{distance}: {cost:?}");
                assert!(cost.stars > 20_000, "{distance}: {cost:?}, {}", sight.reach);
                assert!(cost.looked < 200_000, "{distance}: {cost:?}");
                assert!(sight.batches.len() < 8192);
                distance /= 4.0;
            }
        }
    }

    #[test]
    fn it_comes_to_rest_with_little_room_too() {
        let shape = Shape::new();
        let mut pool = Pool::new(4096);
        let mut sight = Sight::new(90_000);
        let screen = Screen {
            size: Vec2::new(412.0, 860.0),
            covered: [20.0, 0.0, 60.0, 0.0],
        };
        let mut voyage = crate::voyage::Voyage::new(screen, true);
        for _ in 0..120 {
            settle(&mut sight, &voyage.camera(), &shape, &mut pool);
            assert!(sight.batches.len() <= 4096);
            voyage.zoom(0.9, Vec2::new(120.0, 400.0));
        }
    }

    #[test]
    fn no_star_that_can_be_seen_is_missing() {
        let shape = Shape::new();
        let mut pool = Pool::new(8192);
        let mut sight = Sight::new(60_000);
        let camera = camera(DVec3::new(-20_000.0, 0.0, 9_000.0), 30.0);
        settle(&mut sight, &camera, &shape, &mut pool);
        let seen: std::collections::HashSet<_> = sight.cells.iter().copied().collect();
        for level in 0..=DEEPEST {
            for step in 0..60_u8 {
                // Just inside the furthest place from which a star of this level shows.
                let side = 131_072.0 / f64::from(1_u32 << level);
                let away = side * f64::from(sight.reach) * f64::from(step) / 60.0;
                let place = camera.eye + camera.ahead.as_dvec3() * away * 0.999;
                if let Some(cell) = Cell::around(level, place) {
                    let empty = shape.most(cell) <= 0.0;
                    assert!(empty || seen.contains(&cell), "level {level}, {away}");
                }
            }
        }
    }

    #[test]
    fn a_star_can_be_picked_where_it_is_drawn() {
        let shape = Shape::new();
        let mut pool = Pool::new(8192);
        let mut sight = Sight::new(60_000);
        for distance in [50_000.0, 900.0, 20.0] {
            let camera = camera(DVec3::new(-20_000.0, 0.0, 9_000.0), distance);
            settle(&mut sight, &camera, &shape, &mut pool);
            let brightest = sight.brightest(&camera, &shape, &pool, 5, 0.0);
            assert_eq!(brightest.len(), 5);
            assert!(brightest.windows(2).all(|two| two[0].1 >= two[1].1));
            // Leaving out cubes that are too far away leaves out no star.
            let least = brightest[2].1;
            let strong = sight.brightest(&camera, &shape, &pool, 5, least);
            assert_eq!(strong, brightest[..2]);
            let mut all = Vec::new();
            sight.visit(
                &camera,
                &pool,
                |_, _| true,
                |star, offset, strength| {
                    let spot = camera.place(offset).unwrap_or(Vec2::ZERO);
                    let inside = spot.cmpgt(Vec2::splat(8.0)) & spot.cmplt(SCREEN.size - 8.0);
                    if inside.all() && strength >= least {
                        all.push(star);
                    }
                },
            );
            assert_eq!(all.len(), 3);
            let (address, _) = brightest[0];
            let offset = (position(address) - camera.eye).as_vec3();
            let place = camera.place(offset).unwrap();
            let picked = sight.pick(&camera, &shape, &pool, place, 3.0, 5);
            assert_eq!(picked[0].0, address);
            assert!(picked.is_sorted_by(|one, other| one.1 >= other.1));
        }
    }

    #[test]
    fn the_nearest_star_is_near() {
        let shape = Shape::new();
        let place = DVec3::new(-20_000.0, 5.0, 9_000.0);
        let address = nearest(&shape, place).unwrap();
        assert!(position(address).distance(place) < 16.0);
        assert_eq!(nearest(&shape, position(address)), Some(address));
        // Between the arms and far above the disc, there is nothing.
        assert_eq!(nearest(&shape, DVec3::new(0.0, 40_000.0, 0.0)), None);
    }
}
