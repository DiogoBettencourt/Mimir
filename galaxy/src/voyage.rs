//! Moves the view through the galaxy: by hand, or on a flight from one star to another.

use std::f32::consts::{PI, TAU};

use glam::{DVec3, Vec2};

use crate::{
    address::{Address, WIDTH},
    camera::{Camera, Screen, View},
    gesture::Gesture,
    stars::position,
};

/// The closest and the furthest view, in light years.
const CLOSEST: f64 = 0.004;
const FURTHEST: f64 = 170_000.0;
/// The same for a war across the whole galaxy, on a narrow screen.
const FURTHEST_WAR: f64 = 260_000.0;
/// Without a star to go to, the view gets this close.
const CLOSEST_FREE: f64 = 14.0;
/// How far from a star a flight ends.
pub const ARRIVAL: f64 = 9.0;
const PITCH: (f32, f32) = (-1.45, 1.5);
/// Radians that a CSS pixel turns the view.
const TURN: f32 = 0.0055;
/// How much a flight prefers to go up and see more over flying low. From van Wijk and Nuij,
/// "Smooth and efficient zooming and panning", who found that people like about 1.4.
const CURVE: f64 = 1.3;
/// The closest that a view of several stars gets, so that the view does not take one of them for
/// the one to stay with.
const CLOSEST_MAP: f64 = 40.0;
/// Pixels between the stars of such a view and its edges. Names need more room at the sides.
const FRAME: Vec2 = Vec2::new(64.0, 44.0);
/// The longest flight from one of them to the next, in seconds.
const HOP: f64 = 1.9;

/// The way between two views that looks equally fast all the time, at any scale.
#[derive(Debug, Clone, Copy)]
struct Flight {
    from: View,
    to: View,
    /// How far apart they are, and the numbers that describe the curve between them.
    apart: f64,
    start: f64,
    length: f64,
    seconds: f64,
    duration: f64,
}

impl Flight {
    fn new(from: View, mut to: View) -> Self {
        to.yaw = from.yaw + (to.yaw - from.yaw + PI).rem_euclid(TAU) - PI;
        let apart = from.focus.distance(to.focus);
        let (low, high) = (from.distance, to.distance);
        let square = CURVE * CURVE;
        let bend = |sign: f64, width: f64| {
            let part = (high * high - low * low + sign * square * square * apart * apart)
                / (2.0 * width * square * apart);
            // The same as ln(sqrt(part² + 1) - part), but exact for large numbers.
            -part.asinh()
        };
        let still = apart < low.min(high) * 1e-6;
        let (start, length) = match still {
            true => (0.0, (high / low).ln() / CURVE),
            false => {
                let start = bend(1.0, low);
                (start, (bend(-1.0, high) - start) / CURVE)
            }
        };
        Self {
            from,
            to,
            apart: if still { 0.0 } else { apart },
            start,
            length,
            seconds: 0.0,
            duration: (0.7 + length.abs() * 0.27).min(6.5),
        }
    }

    fn advance(&mut self, seconds: f64) -> (View, bool) {
        self.seconds += seconds;
        let share = self.seconds / self.duration;
        if share >= 1.0 {
            return (self.to, true);
        }
        let soft = share * share * (3.0 - 2.0 * share);
        let way = soft * self.length;
        let (low, square) = (self.from.distance, CURVE * CURVE);
        let (gone, distance) = if self.apart == 0.0 {
            (soft, low * (CURVE * way).exp())
        } else {
            let here = CURVE * way + self.start;
            let gone = low / square * (self.start.cosh() * here.tanh() - self.start.sinh());
            (gone / self.apart, low * self.start.cosh() / here.cosh())
        };
        let mix = |from: f32, to: f32| from + (to - from) * soft as f32;
        let view = View {
            focus: self.from.focus.lerp(self.to.focus, gone.clamp(0.0, 1.0)),
            distance,
            yaw: mix(self.from.yaw, self.to.yaw),
            pitch: mix(self.from.pitch, self.to.pitch),
        };
        (view, false)
    }
}

pub struct Voyage {
    pub view: View,
    pub screen: Screen,
    /// Jumps instead of flying.
    pub calm: bool,
    /// Lets the view float a little all the time, for the replay.
    pub floats: bool,
    /// For how long it has.
    floated: f64,
    /// Turns the view steadily, to measure speed.
    pub spinning: bool,
    /// The star that the view stays with.
    star: Option<DVec3>,
    flight: Option<Flight>,
    changed: bool,
}

/// The whole galaxy, seen from above and from the side.
pub fn overview(screen: Screen) -> View {
    let [top, right, bottom, left] = screen.covered;
    let free = (screen.size - Vec2::new(left + right, top + bottom)).max(Vec2::ONE);
    // The disc is 100,000 light years wide, and looks flatter than that from the side.
    let wide = 104_000.0 / f64::from(free.x);
    let tall = 78_000.0 / f64::from(free.y);
    let distance = wide.max(tall) * f64::from(screen.size.y) * f64::from(crate::camera::LENS) / 2.0;
    View {
        focus: DVec3::ZERO,
        distance: distance.min(FURTHEST),
        yaw: 0.5,
        pitch: 0.85,
    }
}

/// The closest view from above in which all of the places can be seen, turned like `view`. With a
/// `middle`, the view is about that place, and otherwise about what is between them.
pub fn around(places: &[DVec3], middle: Option<DVec3>, view: &View, screen: Screen) -> View {
    let camera = Camera::new(view, screen);
    let axes = [camera.right, camera.up, camera.ahead].map(|axis| axis.as_dvec3());
    let [top, right, bottom, left] = screen.covered;
    let free = screen.size - Vec2::new(left + right, top + bottom);
    let half = (free / 2.0 - FRAME).max(FRAME) / camera.scale();
    let (wide, tall) = (f64::from(half.x), f64::from(half.y));

    let average = places.iter().sum::<DVec3>() / places.len().max(1) as f64;
    let mut focus = middle.unwrap_or(average);
    let mut distance = CLOSEST_MAP;
    // Along the disc, so that the view stays about the disc.
    let along = DVec3::new(axes[2].x, 0.0, axes[2].z).normalize();
    let along = along / along.dot(axes[1]);
    // What is closer to the eye looks further from the middle, so the best middle is not the
    // average. A few steps come close enough.
    for _ in 0..12 {
        let seen = |place: &DVec3| DVec3::from_array(axes.map(|axis| (*place - focus).dot(axis)));
        distance = CLOSEST_MAP;
        for spot in places.iter().map(seen) {
            let needed = (spot.x.abs() / wide).max(spot.y.abs() / tall) - spot.z;
            distance = distance.max(needed);
        }
        if middle.is_some() || places.is_empty() {
            break;
        }
        let (mut low, mut high) = (DVec3::MAX, DVec3::MIN);
        for spot in places.iter().map(seen) {
            let spot = spot * distance / (distance + spot.z);
            (low, high) = (low.min(spot), high.max(spot));
        }
        let between = (low + high) / 2.0;
        focus += axes[0] * between.x + along * between.y;
    }
    View {
        focus,
        distance,
        ..*view
    }
}

impl Voyage {
    pub fn new(screen: Screen, calm: bool) -> Self {
        Self {
            view: overview(screen),
            screen,
            calm,
            floats: false,
            floated: 0.0,
            spinning: false,
            star: None,
            flight: None,
            changed: true,
        }
    }

    pub fn camera(&self) -> Camera {
        Camera::new(&self.view, self.screen)
    }

    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    /// Whether the view stays with a star.
    pub fn is_at_star(&self) -> bool {
        self.star.is_some()
    }

    pub fn resize(&mut self, screen: Screen) {
        if screen != self.screen {
            self.screen = screen;
            self.changed = true;
        }
    }

    /// Draws the next picture even if nothing moves.
    pub fn touch(&mut self) {
        self.changed = true;
    }

    /// Flies to a star, and stays with it.
    pub fn visit(&mut self, address: Address, distance: f64) {
        let focus = position(address);
        self.star = Some(focus);
        self.fly(View {
            focus,
            distance,
            pitch: self.view.pitch.clamp(0.05, 0.32),
            ..self.view
        });
    }

    /// Shows the whole galaxy.
    pub fn home(&mut self) {
        self.star = None;
        self.fly(overview(self.screen));
    }

    /// Shows several stars at once, from the side where they fill the screen best. With one `at` which
    /// something happens, flies there, and stays so far away that the closest of the others and
    /// some space around it can be seen too. The flatter the stars lie, the lower the view can be.
    pub fn show(&mut self, all: &[Address], at: Option<Address>, steep: f64) {
        let middle = at.map(position);
        let turned = |yaw: f32, pitch: f32| View {
            yaw,
            pitch,
            ..self.view
        };
        let level = (steep * 2.5).min(1.0) as f32;
        let places: Vec<_> = all.iter().map(|one| position(*one)).collect();
        let pitch = 0.95 + 0.45 * level;
        let sides = (0..16).map(|side| turned(side as f32 * TAU / 16.0, pitch));
        let views = sides.map(|view| around(&places, None, &view, self.screen));
        let wide = views.min_by(|one, other| one.distance.total_cmp(&other.distance));
        let mut wide = wide.unwrap_or(self.view);
        wide.distance = wide.distance.min(FURTHEST_WAR);
        let view = match middle {
            None => wide,
            Some(middle) => {
                let others = all.iter().filter(|one| Some(**one) != at);
                let others = others.map(|one| position(*one));
                let away = |place: &DVec3| place.distance_squared(middle);
                let closest = others.min_by(|one, other| away(one).total_cmp(&away(other)));
                let view = turned(self.view.yaw + 0.35, 0.62 + 0.75 * level);
                let view = around(closest.as_slice(), Some(middle), &view, self.screen);
                View {
                    // Clearly closer than the view of all of them, even if it is far to the next.
                    distance: (view.distance * 1.6).min(wide.distance * 0.6),
                    ..view
                }
            }
        };
        self.star = middle;
        self.fly(view);
        if let Some(flight) = &mut self.flight {
            flight.duration = flight.duration.min(HOP);
        }
    }

    fn fly(&mut self, to: View) {
        if self.calm {
            self.view = to;
        } else {
            self.flight = Some(Flight::new(self.view, to));
        }
        self.changed = true;
    }

    /// The place on the map under a place on the screen: at the height of what the view is about,
    /// or straight behind it when that is too far away.
    fn ground(&self, place: Vec2) -> DVec3 {
        let camera = self.camera();
        let ray = camera.ray(place).as_dvec3();
        let down = self.view.focus.y - camera.eye.y;
        let steps = down / ray.y;
        let distance = self.view.distance;
        if steps.is_finite() && steps > 0.0 && steps < distance * 3.0 {
            camera.eye + ray * steps
        } else {
            camera.eye + ray * distance
        }
    }

    /// Moves the view by hand.
    pub fn follow(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Move(from, to) => {
                self.flight = None;
                self.star = None;
                let moved = self.ground(from) - self.ground(to);
                self.view.focus += moved.clamp_length_max(self.view.distance);
                self.keep_inside();
            }
            Gesture::Turn(slip) => self.turn(slip),
            Gesture::Pinch {
                place,
                factor,
                twist,
                tilt,
            } => {
                self.zoom(f64::from(factor), place);
                self.view.yaw += twist;
                self.view.pitch = (self.view.pitch + tilt * TURN).clamp(PITCH.0, PITCH.1);
            }
            Gesture::Tap(_) => return,
        }
        self.changed = true;
    }

    pub fn turn(&mut self, slip: Vec2) {
        self.view.yaw -= slip.x * TURN;
        self.view.pitch = (self.view.pitch + slip.y * TURN).clamp(PITCH.0, PITCH.1);
        self.changed = true;
    }

    /// Multiplies the distance, and keeps `place` on the screen where it is.
    pub fn zoom(&mut self, factor: f64, place: Vec2) {
        self.flight = None;
        let closest = match self.star {
            Some(_) => CLOSEST,
            None => CLOSEST_FREE.min(self.view.distance),
        };
        let distance = (self.view.distance * factor).clamp(closest, FURTHEST);
        let real = distance / self.view.distance;
        if self.star.is_none() {
            let under = self.ground(place);
            self.view.focus = under + (self.view.focus - under) * real;
        } else if distance > 4000.0 {
            // From this far away, the star is one of many again.
            self.star = None;
        }
        self.view.distance = distance;
        self.keep_inside();
        self.changed = true;
    }

    /// Far away, the view is about the disc and not about something above or below it.
    fn keep_inside(&mut self) {
        let height = 2600.0_f64.min(5.0e6 / self.view.distance);
        let edge = WIDTH * 0.42;
        let limit = DVec3::new(edge, height, edge);
        self.view.focus = self.view.focus.clamp(-limit, limit);
    }

    /// Whether the view is so close that it should stay with the nearest star.
    pub fn wants_star(&self) -> bool {
        self.star.is_none() && self.flight.is_none() && self.view.distance <= CLOSEST_FREE * 1.6
    }

    /// Stays with a star from now on. The view slides to it.
    pub fn settle(&mut self, address: Address) {
        self.star = Some(position(address));
        self.changed = true;
    }

    /// Moves everything on. Returns whether the picture is different from the last one.
    pub fn advance(&mut self, seconds: f64) -> bool {
        if let Some(flight) = &mut self.flight {
            let (view, arrived) = flight.advance(seconds);
            self.view = view;
            if arrived {
                self.flight = None;
            }
            self.changed = true;
        } else if let Some(star) = self.star
            && star != self.view.focus
        {
            let away = star - self.view.focus;
            self.view.focus = match self.calm || away.length() < self.view.distance * 1e-5 {
                true => star,
                false => star - away * (-seconds * 7.0).exp(),
            };
            self.changed = true;
        }
        if self.floats && !self.calm {
            self.floated += seconds;
            let (turn, closer) = (
                0.016 * (self.floated * 0.14).cos() * seconds,
                (-0.008 * seconds).exp(),
            );
            if let Some(flight) = &mut self.flight {
                flight.from.yaw += turn as f32;
                flight.to.yaw += turn as f32;
            } else {
                self.view.distance = (self.view.distance * closer).max(CLOSEST_MAP);
            }
            self.view.yaw += turn as f32;
            self.changed = true;
        }
        if self.spinning {
            self.view.yaw += 0.5 * seconds as f32;
            self.changed = true;
        }
        std::mem::take(&mut self.changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shape::Shape, sight::nearest};

    const SCREEN: Screen = Screen {
        size: Vec2::new(400.0, 800.0),
        covered: [0.0; 4],
    };

    fn star() -> Address {
        nearest(&Shape::new(), DVec3::new(-20_000.0, 5.0, 9_000.0)).unwrap()
    }

    #[test]
    fn a_flight_goes_up_and_comes_down_at_the_star() {
        let mut voyage = Voyage::new(SCREEN, false);
        voyage.view.distance = 10.0;
        voyage.visit(star(), ARRIVAL);
        let (mut most, mut before) = (0.0_f64, 0.0);
        for _ in 0..2000 {
            assert!(voyage.view.distance.is_finite() && voyage.view.focus.is_finite());
            most = most.max(voyage.view.distance);
            let gone = voyage.view.focus.length();
            assert!(gone >= before - 1e-6, "it never turns back");
            before = gone;
            voyage.advance(1.0 / 60.0);
        }
        assert!(!voyage.is_flying());
        assert!((5_000.0..100_000.0).contains(&most), "{most}");
        assert_eq!(voyage.view.focus, position(star()));
        assert_eq!(voyage.view.distance, ARRIVAL);
        voyage.home();
        for _ in 0..500 {
            voyage.advance(1.0 / 60.0);
        }
        assert_eq!(voyage.view.focus, DVec3::ZERO);
        assert!(!voyage.advance(0.1), "it rests");
    }

    #[test]
    fn a_view_around_places_shows_all_of_them_and_little_else() {
        let near = DVec3::new(-19_000.0, 20.0, 14_000.0);
        let far = [
            near,
            near + DVec3::new(900.0, -40.0, 300.0),
            DVec3::new(30_000.0, 0.0, -8_000.0),
            DVec3::new(2_000.0, 300.0, 41_000.0),
        ];
        let close = far.map(|place| near + (place - near) / 100.0);
        let wide = Screen {
            size: Vec2::new(1400.0, 900.0),
            covered: [72.0, 600.0, 20.0, 0.0],
        };
        for (screen, places) in [(SCREEN, far), (SCREEN, close), (wide, far), (wide, close)] {
            for yaw in [0.0, 0.5, 2.0, 4.4] {
                let view = View {
                    yaw,
                    ..overview(screen)
                };
                let view = around(&places, None, &view, screen);
                let camera = Camera::new(&view, screen);
                let spots =
                    places.map(|place| camera.place((place - camera.eye).as_vec3()).unwrap());
                let [top, right, bottom, left] = screen.covered;
                let low = Vec2::new(left, top) + FRAME;
                let high = screen.size - Vec2::new(right, bottom) - FRAME;
                let slack = Vec2::splat(3.0);
                assert!(
                    spots.iter().all(|spot| spot.cmpge(low - slack).all()
                        && spot.cmple(high + slack).all()),
                    "{spots:?} {view:?}"
                );
                let least = spots.into_iter().reduce(Vec2::min).unwrap();
                let most = spots.into_iter().reduce(Vec2::max).unwrap();
                let filled = (most - least) / (high - low);
                assert!(filled.max_element() > 0.97, "{filled} {view:?}");
            }
        }
    }

    #[test]
    fn a_view_of_one_event_shows_the_closest_other_place() {
        let shape = Shape::new();
        let stars = [
            DVec3::new(-20_000.0, 5.0, 9_000.0),
            DVec3::new(-20_300.0, 5.0, 9_100.0),
            DVec3::new(25_000.0, 5.0, -9_000.0),
        ];
        let stars = stars.map(|place| nearest(&shape, place).unwrap());
        let mut voyage = Voyage::new(SCREEN, false);
        voyage.show(&stars, Some(stars[0]), 0.0);
        for _ in 0..(HOP * 60.0) as usize + 2 {
            voyage.advance(1.0 / 60.0);
        }
        assert!(!voyage.is_flying());
        let camera = voyage.camera();
        let spot = |star| camera.place((position(star) - camera.eye).as_vec3());
        assert!(spot(stars[0]).unwrap().distance(SCREEN.middle()) < 0.1);
        let other = spot(stars[1]).unwrap();
        assert!(other.cmpgt(Vec2::ZERO).all() && other.cmplt(SCREEN.size).all());
        assert!(voyage.view.distance < 5_000.0, "{}", voyage.view.distance);
        assert!(!voyage.wants_star());
        // Nothing breaks when there is only one place, or none.
        voyage.show(&stars[..1], Some(stars[0]), 1.0);
        voyage.show(&stars[..1], None, 0.0);
        voyage.show(&[], None, 0.0);
        voyage.advance(9.0);
        assert!(voyage.view.focus.is_finite() && !voyage.wants_star());
    }

    #[test]
    fn the_map_stays_under_the_finger() {
        for distance in [80_000.0, 700.0, 40.0] {
            let mut voyage = Voyage::new(SCREEN, false);
            voyage.view.distance = distance;
            let (from, to) = (Vec2::new(150.0, 500.0), Vec2::new(210.0, 430.0));
            let held = voyage.ground(from);
            voyage.follow(Gesture::Move(from, to));
            assert!(voyage.ground(to).distance(held) < distance * 1e-3);
            let held = voyage.ground(to);
            voyage.zoom(0.7, to);
            assert!(voyage.ground(to).distance(held) < distance * 1e-3);
        }
    }

    #[test]
    fn only_a_star_can_be_seen_up_close() {
        let mut voyage = Voyage::new(SCREEN, false);
        for _ in 0..200 {
            voyage.zoom(0.8, SCREEN.middle());
        }
        assert_eq!(voyage.view.distance, CLOSEST_FREE);
        assert!(voyage.wants_star());
        voyage.settle(star());
        assert!(!voyage.wants_star());
        for _ in 0..200 {
            voyage.zoom(0.8, SCREEN.middle());
        }
        assert_eq!(voyage.view.distance, CLOSEST);
        for _ in 0..200 {
            voyage.zoom(1.3, SCREEN.middle());
        }
        assert!(!voyage.is_at_star());
        assert_eq!(voyage.view.distance, FURTHEST);
    }
}
