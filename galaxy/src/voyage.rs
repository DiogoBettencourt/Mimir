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

impl Voyage {
    pub fn new(screen: Screen, calm: bool) -> Self {
        Self {
            view: overview(screen),
            screen,
            calm,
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
