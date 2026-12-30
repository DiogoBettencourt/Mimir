//! What the player sees and has selected, and how touches change it.

use glam::{Vec2, Vec3};

use crate::{
    camera::{Camera, Flight, Insets, Screen, View, close_up, farness, overview, short_way, side},
    fleet::{Bombardment, Ship, War, bombard, ships},
    gesture::{Gesture, GestureTracker},
    scene::Body,
};

/// The time at which the map starts, in seconds. A calm map stays there.
pub const START: f32 = 40.0;

/// The light of a star like the sun, for a page that does not say which star it is.
const SUNLIGHT: Vec3 = Vec3::new(1.0, 0.84, 0.78);

/// Planets react to a tap this far from their middle, in CSS pixels, and this far from their edge.
const TOUCH_RADIUS: f32 = 24.0;
const TOUCH_EDGE: f32 = 6.0;
/// Radians that a drag across the whole canvas turns the view, sideways and up or down.
const TURN: Vec2 = Vec2::new(3.2, 2.0);
const MAX_PITCH: f32 = 1.35;
/// In the overview, the view stays above the system.
const MIN_PITCH: f32 = 0.3;
const MIN_PITCH_CLOSE: f32 = -0.9;
/// Share of the last movement that the view keeps after a drag, and how much of that is left after
/// each sixtieth of a second.
const MOMENTUM: f32 = 0.6;
const FRICTION: f32 = 0.94;
/// How close and how far the player can zoom, compared to where a flight ends.
const ZOOM: (f32, f32) = (0.4, 1.7);
/// The eye stays this far from the middle of a planet, compared to its radius.
const CLOSEST: f32 = 1.4;
/// Speed of the steady turn used for measurements, in radians per second.
const SPIN_SPEED: f32 = 0.5;

pub struct Map {
    pub bodies: Vec<Body>,
    /// The colour of the light of the star.
    pub star: Vec3,
    /// Jumps instead of flying, and nothing moves by itself.
    pub calm: bool,
    /// Turns the view steadily.
    pub spinning: bool,
    /// In seconds.
    pub time: f32,
    wars: Vec<War>,
    screen: Screen,
    /// Where the view is, without the player's zoom.
    view: View,
    zoom: f32,
    flight: Option<Flight>,
    momentum: f32,
    /// Distances of the overview, and of the planet that was selected last.
    overview: f32,
    close_up: f32,
    selection: Option<usize>,
    /// The planet that was selected before.
    leaving: Option<usize>,
    tracker: GestureTracker,
    changed: bool,
}

impl Map {
    pub fn new(bodies: Vec<Body>, size: Vec2, calm: bool) -> Self {
        let screen = Screen {
            size,
            insets: Insets::default(),
        };
        let view = overview(&bodies, &screen);
        Self {
            bodies,
            star: SUNLIGHT,
            calm,
            spinning: false,
            time: START,
            wars: Vec::new(),
            screen,
            view,
            zoom: 1.0,
            flight: None,
            momentum: 0.0,
            overview: view.distance,
            close_up: 0.0,
            selection: None,
            leaving: None,
            tracker: GestureTracker::default(),
            changed: true,
        }
    }

    pub fn selection(&self) -> Option<usize> {
        self.selection
    }

    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn camera(&self) -> Camera {
        let view = View {
            distance: self.view.distance * self.zoom,
            ..self.view
        };
        Camera::new(&view, &self.screen)
    }

    /// How much of the view is about the whole system, from 0 to 1.
    pub fn farness(&self) -> f32 {
        farness(self.view.distance, self.overview, self.close_up)
    }

    /// Flies to a planet, or back to the whole system. Returns whether that is somewhere else.
    pub fn select(&mut self, index: Option<usize>) -> bool {
        let index = index.filter(|index| *index < self.bodies.len());
        if index == self.selection {
            return false;
        }
        self.leaving = self.selection;
        self.selection = index;
        self.momentum = 0.0;
        let to = self.goal();
        self.view.distance *= self.zoom;
        self.zoom = 1.0;
        self.flight = Some(Flight::new(self.view, to));
        if self.calm {
            self.arrive(to);
        }
        true
    }

    /// Starts at a planet, for a page about it that has no system to come from.
    pub fn start_at(&mut self, index: usize) -> bool {
        let changed = self.select(Some(index));
        if let Some(flight) = self.flight.take() {
            self.arrive(flight.to);
        }
        changed
    }

    /// Sets which planets are fought over. The next game is on the first of them.
    pub fn set_wars(&mut self, wars: Vec<War>) {
        self.wars = wars;
        self.wars.retain(|war| war.planet < self.bodies.len());
        self.frame(false);
    }

    /// The planet of the next game.
    pub fn next(&self) -> Option<usize> {
        self.wars.first().map(|war| war.planet)
    }

    pub fn is_fought_over(&self, planet: usize) -> bool {
        self.wars.iter().any(|war| war.planet == planet)
    }

    /// The ships that can be seen. Up close, only those of the planets that the view is about.
    pub fn ships(&self) -> Vec<Ship> {
        let seen = |war: &&War| self.farness() > 0.0 || self.is_in_focus(war.planet);
        let wars = self.wars.iter().filter(seen);
        wars.flat_map(|war| ships(war, &self.bodies[war.planet], self.time))
            .collect()
    }

    pub fn bombardment(&self, ships: &[Ship], camera: &Camera) -> Bombardment {
        if self.calm {
            return Bombardment::default();
        }
        bombard(ships, &self.bodies, camera, self.time, self.farness())
    }

    fn is_in_focus(&self, planet: usize) -> bool {
        self.selection == Some(planet) || self.leaving == Some(planet)
    }

    /// Fits the view to a canvas that has changed.
    pub fn resize(&mut self, size: Vec2, insets: Insets) {
        let before = self.screen;
        self.screen = Screen { size, insets };
        if self.screen == before {
            return;
        }
        // Small changes, such as a browser bar sliding away, must not undo the player's own view.
        let aspect = |screen: &Screen| screen.free().x / screen.free().y;
        let turned = (aspect(&self.screen) / aspect(&before) - 1.0).abs() >= 0.15;
        self.frame(turned);
    }

    /// Frames the planet or the system again, and turns the view back if `straight`.
    fn frame(&mut self, straight: bool) {
        self.changed = true;
        self.overview = overview(&self.bodies, &self.screen).distance;
        let goal = self.goal();
        if let Some(flight) = &mut self.flight {
            flight.to = View {
                yaw: flight.to.yaw,
                ..goal
            };
        } else if straight {
            self.arrive(goal);
        } else {
            self.view.distance = goal.distance;
        }
    }

    fn goal(&mut self) -> View {
        let Some(index) = self.selection else {
            return overview(&self.bodies, &self.screen);
        };
        let fleets = self.is_fought_over(index);
        let view = close_up(&self.bodies[index], fleets, &self.screen);
        self.close_up = view.distance;
        view
    }

    fn arrive(&mut self, view: View) {
        self.view = view;
        self.zoom = 1.0;
        self.flight = None;
        self.changed = true;
    }

    pub fn press(&mut self, id: u64, position: Vec2) {
        self.momentum = 0.0;
        self.tracker.press(id, position);
    }

    pub fn move_to(&mut self, id: u64, position: Vec2) {
        match self.tracker.move_to(id, position) {
            Some(Gesture::Orbit(slip)) => self.orbit(slip),
            Some(Gesture::Zoom(factor)) => self.zoom(factor),
            Some(Gesture::Tap(_)) | None => {}
        }
    }

    /// Lifts a finger. Returns whether that selected something else.
    pub fn release(&mut self, id: u64) -> bool {
        let Some(Gesture::Tap(position)) = self.tracker.release(id) else {
            return false;
        };
        // A tap on empty space goes back to the whole system.
        self.select(self.pick(position))
    }

    pub fn cancel(&mut self, id: u64) {
        self.tracker.cancel(id);
    }

    /// Zooms with a mouse wheel. Positive is away from the map.
    pub fn scroll(&mut self, lines: f32) {
        self.zoom(0.88_f32.powf(-lines));
    }

    fn orbit(&mut self, slip: Vec2) {
        self.flight = None;
        let turn = slip / self.screen.size * TURN;
        self.view.yaw -= turn.x;
        self.momentum = if self.calm { 0.0 } else { -turn.x * MOMENTUM };
        let lowest = match self.selection {
            Some(_) => MIN_PITCH_CLOSE,
            None => MIN_PITCH,
        };
        self.view.pitch = (self.view.pitch + turn.y).clamp(lowest, MAX_PITCH);
        self.changed = true;
    }

    fn zoom(&mut self, factor: f32) {
        if self.flight.is_some() {
            return;
        }
        let nearest = match self.selection {
            Some(index) => self.bodies[index].radius * CLOSEST / self.view.distance,
            None => 0.0,
        };
        let (min, max) = ZOOM;
        self.zoom = (self.zoom * factor).clamp(min.max(nearest).min(1.0), max);
        self.changed = true;
    }

    /// The planet under a finger or the mouse, or close to it. One in front hides those behind it.
    pub fn pick(&self, position: Vec2) -> Option<usize> {
        let camera = self.camera();
        let near = self.bodies.iter().enumerate().filter_map(|(index, body)| {
            let spot = camera.spot(body.position);
            let away = spot.place.distance(position);
            let radius = body.radius * spot.scale;
            let beside = away / (radius + TOUCH_EDGE).max(TOUCH_RADIUS);
            let order = if away < radius {
                (false, spot.depth)
            } else {
                (true, beside)
            };
            (spot.depth > 0.0 && beside < 1.0).then_some((index, order))
        });
        near.min_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(index, _)| index)
    }

    /// Moves everything on. Returns whether the picture is different from the last one.
    pub fn advance(&mut self, seconds: f32) -> bool {
        if !self.calm {
            self.time += seconds;
            self.travel();
        }
        if let Some(flight) = &mut self.flight {
            let (view, arrived) = flight.advance(seconds);
            self.view = view;
            if arrived {
                self.flight = None;
            }
            self.changed = true;
        }
        if self.spinning {
            self.view.yaw += SPIN_SPEED * seconds;
            self.changed = true;
        }
        if self.momentum.abs() > 1e-4 && !self.tracker.is_down() {
            let frames = seconds * 60.0;
            self.view.yaw += self.momentum * frames;
            self.momentum *= FRICTION.powf(frames);
            self.changed = true;
        }
        std::mem::take(&mut self.changed) || !self.calm
    }

    /// Moves the planets along their orbits, and the view with the one that is selected. It turns
    /// with that planet, so that the light keeps coming from the same side.
    fn travel(&mut self) {
        let before = self.selection.map(|index| self.bodies[index].position);
        for body in &mut self.bodies {
            body.travel(self.time);
        }
        let (Some(index), Some(before)) = (self.selection, before) else {
            return;
        };
        let now = self.bodies[index].position;
        let follow = |view: View| {
            let yaw = view.yaw + side(now) - side(before);
            let target = now;
            short_way(
                view.yaw,
                View {
                    target,
                    yaw,
                    ..view
                },
            )
        };
        match &mut self.flight {
            Some(flight) => flight.to = follow(flight.to),
            None => self.view = follow(self.view),
        }
    }

    /// Says that the picture has to be drawn again.
    pub fn touch(&mut self) {
        self.changed = true;
    }

    /// Direction of the light on a planet. From afar, it leans a little towards the player, so that
    /// no planet in front is only a dark disc.
    pub fn sunlight(&self, planet: usize, eye: Vec3) -> Vec3 {
        let position = self.bodies[planet].position;
        let towards_eye = (eye - position).normalize();
        let light = -position.normalize_or(Vec3::X) + towards_eye * 0.62 * self.farness();
        (light + Vec3::Y * 0.12).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull::Class;
    use crate::scene::tests::sample;

    const PHONE: Vec2 = Vec2::new(412.0, 915.0);

    fn map() -> Map {
        Map::new(sample(), PHONE, false)
    }

    fn settle(map: &mut Map) {
        for _ in 0..60 {
            map.advance(0.05);
        }
    }

    fn on_screen(map: &Map, index: usize) -> Vec2 {
        map.camera().spot(map.bodies[index].position).place
    }

    fn tap(map: &mut Map, place: Vec2) -> bool {
        map.press(1, place);
        map.release(1)
    }

    #[test]
    fn a_tap_selects_the_planet_under_it() {
        for index in 0..12 {
            let mut map = map();
            let place = on_screen(&map, index);
            assert!(tap(&mut map, place));
            assert_eq!(map.selection(), Some(index));
            settle(&mut map);
            assert!(on_screen(&map, index).distance(PHONE / 2.0) < 1.0);
        }
    }

    #[test]
    fn the_view_stays_with_a_planet_that_moves_on() {
        let mut map = map();
        map.select(Some(0));
        settle(&mut map);
        let light = |map: &Map| {
            let camera = map.camera();
            let sun = map.sunlight(0, camera.position);
            [camera.right, camera.up, camera.ahead].map(|axis| sun.dot(axis))
        };
        let (start, before) = (map.bodies[0].position, light(&map));
        for _ in 0..600 {
            map.advance(0.1);
            assert!(on_screen(&map, 0).distance(PHONE / 2.0) < 1.0);
            for (now, before) in light(&map).into_iter().zip(before) {
                assert!((now - before).abs() < 0.1, "the light comes from elsewhere");
            }
        }
        assert!(map.bodies[0].position.distance(start) > 3.0);
        // The way back is short, however far the planet has taken the view around.
        map.select(None);
        settle(&mut map);
        assert_eq!(map.farness(), 1.0);
    }

    #[test]
    fn planets_can_be_tapped_wherever_they_are() {
        for minute in 1..20_u16 {
            let mut map = map();
            map.advance(f32::from(minute) * 60.0);
            let place = on_screen(&map, 0);
            map.press(1, place);
            // A slow tap.
            map.advance(0.3);
            map.release(1);
            assert_eq!(map.selection(), Some(0));
        }
    }

    #[test]
    fn a_tap_on_empty_space_shows_the_system_again() {
        let mut map = map();
        let before = map.view;
        map.select(Some(1));
        settle(&mut map);
        assert_eq!(map.farness(), 0.0);
        assert!(tap(&mut map, Vec2::splat(5.0)));
        assert_eq!(map.selection(), None);
        settle(&mut map);
        assert!((map.view.distance - before.distance).abs() < 0.01);
        assert!(!tap(&mut map, Vec2::splat(5.0)));
    }

    #[test]
    fn a_planet_hides_those_behind_it_from_a_tap() {
        let mut map = map();
        map.select(Some(0));
        settle(&mut map);
        let (camera, front) = (map.camera(), map.bodies[0].position);
        // Off the middle of the planet in front, and right on the other one.
        let behind = front + camera.ahead * 20.0 + camera.right * 0.4;
        map.bodies[1].position = behind;
        let place = camera.spot(behind).place;
        assert!(place.distance(camera.spot(front).place) > 5.0);
        assert_eq!(map.pick(place), Some(0));
    }

    #[test]
    fn a_drag_from_a_planet_turns_the_view_and_selects_nothing() {
        let mut map = map();
        let (place, yaw) = (on_screen(&map, 0), map.view.yaw);
        map.press(1, place);
        map.move_to(1, place + Vec2::X * 40.0);
        map.move_to(1, place + Vec2::X * 80.0);
        assert!(!map.release(1));
        assert_eq!(map.selection(), None);
        let dragged = map.view.yaw;
        assert!(dragged < yaw);
        settle(&mut map);
        assert!(map.view.yaw < dragged, "it keeps some momentum");
    }

    #[test]
    fn planets_outside_the_list_cannot_be_selected() {
        let mut map = map();
        assert!(!map.select(Some(99)));
        map.set_wars(vec![War {
            planet: 99,
            colours: [Vec3::X; 2],
            classes: [Class::Cathedral; 2],
        }]);
        assert_eq!(map.next(), None);
    }

    #[test]
    fn zoom_stays_outside_the_planet() {
        let mut map = map();
        map.select(Some(2));
        settle(&mut map);
        map.scroll(-100.0);
        let distance = map.camera().position.distance(map.bodies[2].position);
        assert!(distance > map.bodies[2].radius * 1.3);
        map.scroll(200.0);
        // The other planets do not grow or shrink with it.
        assert_eq!(map.farness(), 0.0);
    }

    #[test]
    fn a_calm_map_jumps_and_then_rests() {
        let mut map = map();
        map.calm = true;
        assert!(map.advance(0.0));
        assert!(!map.advance(1.0));
        map.select(Some(3));
        assert!(on_screen(&map, 3).distance(PHONE / 2.0) < 1.0);
        assert!(map.advance(0.1));
        assert!(!map.advance(0.1));
        assert_eq!(map.time, START);
    }

    #[test]
    fn a_browser_bar_that_slides_away_keeps_the_players_view() {
        let mut map = map();
        map.press(1, Vec2::splat(100.0));
        map.move_to(1, Vec2::splat(150.0));
        map.move_to(1, Vec2::splat(200.0));
        map.release(1);
        let yaw = map.view.yaw;
        map.resize(PHONE - Vec2::Y * 56.0, Insets::default());
        assert_eq!(map.view.yaw, yaw);
        // Turning the phone starts over.
        map.resize(Vec2::new(915.0, 412.0), Insets::default());
        assert_eq!(map.view.yaw, 0.0);
    }

    #[test]
    fn fleets_are_only_over_planets_in_view() {
        let mut map = map();
        let war = |planet| War {
            planet,
            colours: [Vec3::X, Vec3::Z],
            classes: [Class::Cathedral; 2],
        };
        map.set_wars(vec![war(5), war(7)]);
        assert_eq!((map.next(), map.ships().len()), (Some(5), 12));
        map.select(Some(7));
        settle(&mut map);
        let ships = map.ships();
        assert!(ships.len() == 6 && ships.iter().all(|ship| ship.planet == 7));
        map.select(Some(1));
        settle(&mut map);
        map.select(Some(2));
        settle(&mut map);
        assert_eq!(map.ships().len(), 0);
    }
}
