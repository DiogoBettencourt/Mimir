//! What the player sees and has selected, and how touches change it.

use glam::{Vec2, Vec3};

use crate::{
    camera::{Extent, Eye, FIELD_OF_VIEW, OrbitCamera},
    gesture::{Gesture, GestureTracker},
    scene::{Body, Galaxy},
};

/// Smallest area around a planet that reacts to a tap, in CSS pixels from its centre.
const TOUCH_RADIUS: f32 = 26.0;
/// The same for a star. It reaches to the name below it.
const STAR_TOUCH_RADIUS: f32 = 38.0;
/// Size of a star, for touches and for its name.
const STAR_SIZE: f32 = 0.8;
/// Seconds that the camera moves towards a star, or away from it, before the view changes.
const FLIGHT: f32 = 0.4;
/// Speed of the steady turn used for measurements, in radians per second.
const SPIN_SPEED: f32 = 0.5;

/// What a tap did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// It hit a star. The map does not go there by itself.
    Star(usize),
    /// It selected another planet, or none.
    Planet,
}

/// On the way into a system, or back to the galaxy.
struct Flight {
    to: Option<usize>,
    seconds: f32,
}

pub struct Map {
    pub galaxy: Galaxy,
    /// The planets of the system that was visited last.
    pub bodies: Vec<Body>,
    /// Whose planets those are.
    visited: Option<usize>,
    /// The system on the screen, or none for the galaxy.
    system: Option<usize>,
    flight: Option<Flight>,
    /// Whether the camera jumps instead of flying, for players who get sick from movement.
    pub calm: bool,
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
    /// Starts with a view of the galaxy, or of the only system.
    pub fn new(galaxy: Galaxy, screen: Vec2) -> Self {
        let aspect = screen.x / screen.y;
        let mut camera = OrbitCamera::overview(size_of(&galaxy), aspect);
        let mut map = Self {
            galaxy,
            bodies: Vec::new(),
            visited: None,
            system: None,
            flight: None,
            calm: false,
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
        };
        if let Some(only) = map.only() {
            map.enter(Some(only));
            map.flight = None;
            map.arrive(Some(only));
            map.camera.arrive();
            map.eye = map.camera.advance(0.0);
        }
        map
    }

    /// The system of a map that has just one. There is no galaxy to show then.
    pub fn only(&self) -> Option<usize> {
        (self.galaxy.stars.len() == 1).then_some(0)
    }

    /// The system on the screen, or none for the galaxy.
    pub fn system(&self) -> Option<usize> {
        self.system
    }

    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    /// Goes into a system, or without one back to the galaxy. Returns whether `bodies` changed.
    pub fn enter(&mut self, system: Option<usize>) -> bool {
        let system = system
            .filter(|index| *index < self.galaxy.stars.len())
            .or(self.only());
        let heading = self.flight.as_ref().map_or(self.system, |flight| flight.to);
        if system == heading {
            return false;
        }
        self.selection = None;
        match (self.system, system) {
            (None, Some(index)) => self.camera.approach(self.galaxy.stars[index].position),
            _ => self.camera.back_off(),
        }
        self.flight = Some(Flight {
            to: system,
            seconds: if self.calm { 0.0 } else { FLIGHT },
        });
        let new = system.is_some() && system != self.visited;
        if new {
            self.visited = system;
            self.bodies = system.map_or_else(Vec::new, |index| self.galaxy.bodies(index));
        }
        new
    }

    fn arrive(&mut self, system: Option<usize>) {
        let left = self.system;
        self.system = system;
        let (extent, aspect) = (self.extent(), self.aspect());
        self.camera = match (left, system) {
            (Some(left), None) => {
                OrbitCamera::leaving(self.galaxy.stars[left].position, extent, aspect)
            }
            _ => OrbitCamera::arriving(extent, aspect),
        };
    }

    fn extent(&self) -> Extent {
        match self.system {
            None => size_of(&self.galaxy),
            Some(_) => {
                let bodies = self.bodies.iter();
                Extent::of(bodies.map(|body| (body.position, body.radius)), true)
            }
        }
    }

    /// Where the names of the stars or planets on the screen go: below each, in CSS pixels.
    /// Nothing for those that are behind the camera, or while it flies.
    pub fn names(&self) -> impl Iterator<Item = Option<Vec2>> {
        let view = self.eye.view();
        let scale = self.screen.y / 2.0 / (FIELD_OF_VIEW / 2.0).tan();
        let flying = self.is_flying();
        self.balls().map(move |(place, size)| {
            let seen = view.transform_point3(place);
            let depth = -seen.z;
            (!flying && depth > 0.5).then(|| {
                let below = Vec2::new(seen.x, size - seen.y) / depth * scale;
                self.screen / 2.0 + below
            })
        })
    }

    /// The stars or planets on the screen.
    fn balls(&self) -> impl Iterator<Item = (Vec3, f32)> {
        let inside = self.system.is_some();
        let stars = self.galaxy.stars.iter().filter(move |_| !inside);
        let bodies = self.bodies.iter().filter(move |_| inside);
        stars
            .map(|star| (star.position, STAR_SIZE))
            .chain(bodies.map(|body| (body.position, body.radius)))
    }

    /// The planet in focus.
    pub fn selection(&self) -> Option<usize> {
        self.selection
    }

    /// Focuses on a planet, or on the whole system.
    pub fn select(&mut self, index: Option<usize>) {
        if self.system.is_none() || self.is_flying() {
            return;
        }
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
        if let Some(gesture) = self.tracker.move_to(id, position)
            && !self.is_flying()
        {
            self.camera.apply(gesture);
        }
    }

    /// Lifts a finger. Returns what that did, if anything.
    pub fn release(&mut self, id: u64) -> Option<Tap> {
        let Some(Gesture::Tap(position)) = self.tracker.release(id) else {
            return None;
        };
        if self.is_flying() {
            return None;
        }
        let pixel = 2.0 * (FIELD_OF_VIEW / 2.0).tan() / self.screen.y;
        let touch = match self.system {
            None => STAR_TOUCH_RADIUS,
            Some(_) => TOUCH_RADIUS,
        };
        let hit = pick(
            self.eye.position,
            self.eye.direction(position, self.screen),
            self.balls(),
            pixel * touch,
        );
        if self.system.is_none() {
            return hit.map(Tap::Star);
        }
        // A tap on empty space goes back to the whole system.
        let changed = hit != self.selection;
        changed.then(|| {
            self.select(hit);
            Tap::Planet
        })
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
        if let Some(flight) = &mut self.flight {
            flight.seconds -= seconds;
            if flight.seconds <= 0.0 {
                let to = flight.to;
                self.flight = None;
                self.arrive(to);
            }
        }
        if self.calm {
            self.camera.arrive();
        }
        self.eye = self.camera.advance(seconds);
    }

    pub fn aspect(&self) -> f32 {
        self.screen.x / self.screen.y
    }

    fn frame_selection(&mut self) {
        let (extent, aspect) = (self.extent(), self.aspect());
        match self.selection.map(|index| &self.bodies[index]) {
            Some(body) => self.camera.show_planet(body.position, body.radius, aspect),
            None => self.camera.show_all(extent, aspect),
        }
    }
}

fn size_of(galaxy: &Galaxy) -> Extent {
    let stars = galaxy.stars.iter();
    // It always has the same side in front, like a map on paper.
    Extent::of(stars.map(|star| (star.position, STAR_SIZE)), false)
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

    fn galaxy() -> Map {
        let mut map = Map::new(scene::sample(), PHONE);
        settle(&mut map);
        map
    }

    /// In a system with three planets.
    fn settled() -> Map {
        let mut map = galaxy();
        assert!(map.enter(Some(8)));
        settle(&mut map);
        map
    }

    fn settle(map: &mut Map) {
        for _ in 0..200 {
            map.advance(0.05);
        }
    }

    /// Where something appears on the screen.
    fn on_screen(map: &Map, place: Vec3) -> Vec2 {
        let seen = map.eye.view().transform_point3(place);
        let half = (FIELD_OF_VIEW / 2.0).tan();
        let across = Vec2::new(seen.x, -seen.y) / -seen.z / half;
        (map.screen + across * map.screen.y) / 2.0
    }

    fn tap(map: &mut Map, place: Vec2) -> Option<Tap> {
        map.press(1, place);
        map.release(1)
    }

    #[test]
    fn a_tap_on_a_star_or_its_name_finds_the_star() {
        let mut map = galaxy();
        let names: Vec<_> = map.names().collect();
        for (index, name) in names.into_iter().enumerate() {
            let star = on_screen(&map, map.galaxy.stars[index].position);
            assert_eq!(tap(&mut map, star), Some(Tap::Star(index)));
            let name = name.unwrap() + Vec2::Y * 10.0;
            assert_eq!(tap(&mut map, name), Some(Tap::Star(index)));
        }
        assert_eq!(tap(&mut map, Vec2::new(5.0, 5.0)), None);
    }

    #[test]
    fn a_visit_leads_into_a_system_and_back() {
        let mut map = galaxy();
        assert!(map.enter(Some(0)));
        assert!(map.is_flying() && map.system().is_none());
        assert!(map.names().all(|name| name.is_none()));
        settle(&mut map);
        assert_eq!((map.system(), map.names().count()), (Some(0), 2));
        assert!(!map.enter(Some(0)));
        map.select(Some(1));
        assert!(!map.enter(None));
        settle(&mut map);
        assert_eq!((map.system(), map.selection()), (None, None));
        assert_eq!(map.names().count(), 9);
        // Its planets are still there, but not those of others.
        assert!(!map.enter(Some(0)));
        assert!(map.enter(Some(3)));
        assert!(!map.enter(Some(99)));
    }

    #[test]
    fn a_map_with_one_system_stays_there() {
        let mut map = Map::new(scene::starter(), PHONE);
        assert_eq!((map.system(), map.is_flying()), (Some(0), false));
        assert_eq!(map.names().flatten().count(), 12);
        assert!(!map.enter(None));
        assert!(!map.is_flying());
        let places: Vec<_> = map.bodies.iter().map(|body| body.position).collect();
        for (index, place) in places.into_iter().enumerate() {
            let place = on_screen(&map, place);
            assert_eq!(tap(&mut map, place), Some(Tap::Planet));
            assert_eq!(map.selection(), Some(index));
            map.select(None);
            settle(&mut map);
        }
    }

    #[test]
    fn a_calm_map_does_not_fly() {
        let mut map = galaxy();
        map.calm = true;
        map.enter(Some(0));
        map.advance(0.02);
        let eye = map.eye;
        assert_eq!(map.system(), Some(0));
        map.advance(0.02);
        assert_eq!(map.eye, eye);
    }

    #[test]
    fn every_name_is_on_the_screen() {
        for screen in [PHONE, Vec2::new(360.0, 340.0), Vec2::new(900.0, 560.0)] {
            for system in [None, Some(0), Some(5), Some(8)] {
                let mut map = Map::new(scene::sample(), screen);
                map.enter(system);
                settle(&mut map);
                for name in map.names() {
                    let name = name.unwrap();
                    assert!(name.cmpgt(Vec2::splat(20.0)).all(), "{screen} {name}");
                    assert!(name.cmplt(screen - 20.0).all(), "{screen} {name}");
                }
            }
        }
    }

    #[test]
    fn a_tap_selects_the_planet_under_it() {
        for index in 0..3 {
            let mut map = settled();
            let place = on_screen(&map, map.bodies[index].position);
            assert_eq!(tap(&mut map, place), Some(Tap::Planet));
            assert_eq!(map.selection(), Some(index));
        }
    }

    #[test]
    fn a_tap_on_empty_space_shows_the_system_again() {
        let mut map = settled();
        map.select(Some(1));
        settle(&mut map);
        assert_eq!(tap(&mut map, Vec2::new(5.0, 5.0)), Some(Tap::Planet));
        assert_eq!(map.selection(), None);
    }

    #[test]
    fn a_drag_from_a_planet_selects_nothing() {
        let mut map = settled();
        let place = on_screen(&map, map.bodies[0].position);
        map.press(1, place);
        map.move_to(1, place + Vec2::X * 40.0);
        map.move_to(1, place);
        assert_eq!(map.release(1), None);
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
