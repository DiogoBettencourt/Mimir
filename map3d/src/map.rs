//! What the player sees and has selected, and how touches change it.

use glam::{Vec2, Vec3};

use crate::{
    camera::{Eye, FIELD_OF_VIEW, OrbitCamera},
    gesture::{Gesture, GestureTracker},
    scene::Body,
};

/// Smallest area around a planet that reacts to a tap, in CSS pixels from its centre.
const TOUCH_RADIUS: f32 = 26.0;
/// Speed of the steady turn used for measurements, in radians per second.
const SPIN_SPEED: f32 = 0.5;

pub struct Map {
    pub bodies: Vec<Body>,
    /// Which parts of the sky are drawn. Both can be turned off to compare speed.
    pub air: bool,
    pub clouds: bool,
    /// Turns the camera steadily.
    pub spinning: bool,
    /// Seconds that the map has been moving.
    pub time: f32,
    pub eye: Eye,
    selection: Option<usize>,
    camera: OrbitCamera,
    tracker: GestureTracker,
    /// Size in CSS pixels.
    screen: Vec2,
    fitted_aspect: f32,
}

impl Map {
    pub fn new(bodies: Vec<Body>, screen: Vec2) -> Self {
        let aspect = screen.x / screen.y;
        let mut camera = OrbitCamera::overview(aspect);
        Self {
            bodies,
            air: true,
            clouds: true,
            spinning: false,
            time: 0.0,
            eye: camera.advance(0.0),
            selection: None,
            camera,
            tracker: GestureTracker::default(),
            screen,
            fitted_aspect: aspect,
        }
    }

    pub fn selection(&self) -> Option<usize> {
        self.selection
    }

    /// Focuses on a planet, or on the whole system.
    pub fn select(&mut self, index: Option<usize>) {
        self.selection = index.filter(|index| *index < self.bodies.len());
        self.frame_selection();
    }

    /// Frames the view again when the screen changes shape, such as when a phone is turned.
    pub fn resize(&mut self, screen: Vec2) {
        self.screen = screen;
        let aspect = self.aspect();
        // Small changes, such as a browser bar sliding away, must not undo the player's own view.
        if (aspect / self.fitted_aspect - 1.0).abs() >= 0.15 {
            self.fitted_aspect = aspect;
            self.frame_selection();
        }
    }

    pub fn press(&mut self, id: u64, position: Vec2) {
        self.tracker.press(id, position);
    }

    pub fn move_to(&mut self, id: u64, position: Vec2) {
        if let Some(gesture) = self.tracker.move_to(id, position) {
            self.camera.apply(gesture);
        }
    }

    /// Lifts a finger. Returns whether that selected something else.
    pub fn release(&mut self, id: u64) -> bool {
        let Some(Gesture::Tap(position)) = self.tracker.release(id) else {
            return false;
        };
        let pixel = 2.0 * (FIELD_OF_VIEW / 2.0).tan() / self.screen.y;
        // A tap on empty space goes back to the whole system.
        let hit = pick(
            self.eye.position,
            self.eye.direction(position, self.screen),
            self.bodies.iter().map(|body| (body.position, body.radius)),
            pixel * TOUCH_RADIUS,
        );
        let changed = hit != self.selection;
        if changed {
            self.select(hit);
        }
        changed
    }

    pub fn cancel(&mut self, id: u64) {
        self.tracker.cancel(id);
    }

    /// Zooms with a mouse wheel. Positive is away from the map.
    pub fn scroll(&mut self, lines: f32) {
        self.camera.apply(Gesture::Zoom(0.88_f32.powf(-lines)));
    }

    pub fn advance(&mut self, seconds: f32) {
        self.time += seconds;
        if self.spinning {
            self.camera.orbit(Vec2::X * SPIN_SPEED * seconds);
        }
        self.eye = self.camera.advance(seconds);
    }

    pub fn aspect(&self) -> f32 {
        self.screen.x / self.screen.y
    }

    fn frame_selection(&mut self) {
        let aspect = self.aspect();
        match self.selection.map(|index| &self.bodies[index]) {
            Some(body) => self.camera.show_planet(body.position, body.radius, aspect),
            None => self.camera.show_system(aspect),
        }
    }
}

/// Finds the sphere under a ray. When none is hit directly, takes the closest one within `slack`,
/// given as a distance across the view one unit away from the camera.
fn pick(
    origin: Vec3,
    direction: Vec3,
    spheres: impl Iterator<Item = (Vec3, f32)>,
    slack: f32,
) -> Option<usize> {
    spheres
        .enumerate()
        .filter_map(|(index, (centre, radius))| {
            let along = (centre - origin).dot(direction);
            let miss = (origin + direction * along).distance(centre);
            let reach = radius.max(slack * along);
            let direct = miss <= radius;
            // Direct hits win over near misses. Among direct hits the nearest sphere wins.
            let rank = if direct { along } else { miss / along };
            (along > 0.0 && miss <= reach).then_some((index, !direct, rank))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|(index, ..)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;

    const PHONE: Vec2 = Vec2::new(412.0, 915.0);

    fn settled() -> Map {
        let mut map = Map::new(scene::bodies(), PHONE);
        settle(&mut map);
        map
    }

    fn settle(map: &mut Map) {
        for _ in 0..200 {
            map.advance(0.05);
        }
    }

    /// Where a planet appears on the screen.
    fn on_screen(map: &Map, index: usize) -> Vec2 {
        let seen = map.eye.view().transform_point3(map.bodies[index].position);
        let half = (FIELD_OF_VIEW / 2.0).tan();
        let across = Vec2::new(seen.x, -seen.y) / -seen.z / half;
        (map.screen + across * map.screen.y) / 2.0
    }

    #[test]
    fn a_tap_selects_the_planet_under_it() {
        for index in 0..scene::bodies().len() {
            let mut map = settled();
            let place = on_screen(&map, index);
            map.press(1, place);
            assert!(map.release(1));
            assert_eq!(map.selection(), Some(index));
        }
    }

    #[test]
    fn a_tap_on_empty_space_shows_the_system_again() {
        let mut map = settled();
        map.select(Some(1));
        settle(&mut map);
        map.press(1, Vec2::new(5.0, 5.0));
        assert!(map.release(1));
        assert_eq!(map.selection(), None);
    }

    #[test]
    fn a_drag_from_a_planet_selects_nothing() {
        let mut map = settled();
        let place = on_screen(&map, 0);
        map.press(1, place);
        map.move_to(1, place + Vec2::X * 40.0);
        map.move_to(1, place);
        assert!(!map.release(1));
        assert_eq!(map.selection(), None);
    }

    #[test]
    fn planets_outside_the_list_cannot_be_selected() {
        let mut map = settled();
        map.select(Some(99));
        assert_eq!(map.selection(), None);
    }

    fn look_along(x: f32, spheres: &[(Vec3, f32)], slack: f32) -> Option<usize> {
        let origin = Vec3::new(x, 0.0, 10.0);
        pick(origin, Vec3::NEG_Z, spheres.iter().copied(), slack)
    }

    #[test]
    fn the_nearer_planet_is_picked() {
        let spheres = [(Vec3::ZERO, 1.0), (Vec3::Z * 5.0, 1.0)];
        assert_eq!(look_along(0.0, &spheres, 0.0), Some(1));
    }

    #[test]
    fn a_near_miss_counts_only_within_the_slack() {
        let spheres = [(Vec3::ZERO, 1.0)];
        assert_eq!(look_along(1.5, &spheres, 0.0), None);
        assert_eq!(look_along(1.5, &spheres, 0.2), Some(0));
    }

    #[test]
    fn a_direct_hit_beats_a_near_miss_in_front() {
        let spheres = [(Vec3::ZERO, 1.0), (Vec3::new(1.6, 0.0, 5.0), 0.5)];
        assert_eq!(look_along(0.9, &spheres, 0.3), Some(0));
    }

    #[test]
    fn planets_behind_the_camera_are_ignored() {
        assert_eq!(look_along(0.0, &[(Vec3::Z * 20.0, 1.0)], 1.0), None);
    }
}
