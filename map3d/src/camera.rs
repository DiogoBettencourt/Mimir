//! Where the player looks from, and how the view moves between the system and one planet.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::scene::Body;

/// How far the view is zoomed in: 1 divided by the tangent of half the angle that it covers.
const LENS: f32 = 2.6;
/// The distances that the overview can have.
const OVERVIEW: (f32, f32) = (20.0, 260.0);
/// Seconds that a flight takes.
const FLIGHT: f32 = 1.7;
/// Closer than this, or than one planet in view, only that planet matters. From `FAR` on, the whole
/// system does.
const CLOSE: f32 = 14.0;
const FAR: f32 = 54.0;

/// The edges of the canvas that something else covers, in CSS pixels. The view is centred in the
/// rest.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// The canvas, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub size: Vec2,
    pub insets: Insets,
}

impl Screen {
    /// The size of the part that nothing covers.
    pub fn free(&self) -> Vec2 {
        let Insets {
            top,
            right,
            bottom,
            left,
        } = self.insets;
        (self.size - Vec2::new(left + right, top + bottom)).max(Vec2::ONE)
    }

    /// The middle of the part that nothing covers.
    pub fn middle(&self) -> Vec2 {
        Vec2::new(self.insets.left, self.insets.top) + self.free() / 2.0
    }
}

/// What the view is turned around, from where, and from how far away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

/// Everything needed to put a place on the map onto the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    /// How much it enlarges across and upwards, and how far the middle is moved to the right and
    /// up.
    pub lens: [f32; 4],
    size: Vec2,
}

/// A place on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// In CSS pixels.
    pub place: Vec2,
    /// How far in front of the eye.
    pub depth: f32,
    /// CSS pixels for a length of 1 there.
    pub scale: f32,
}

impl Camera {
    pub fn new(view: &View, screen: &Screen) -> Self {
        let (sin, cos) = view.yaw.sin_cos();
        let (rise, flat) = view.pitch.sin_cos();
        let back = Vec3::new(sin * flat, rise, cos * flat);
        let ahead = -back;
        let right = ahead.cross(Vec3::Y).normalize();
        let Insets {
            top,
            right: covered_right,
            bottom,
            left,
        } = screen.insets;
        let size = screen.size;
        Self {
            position: view.target + back * view.distance,
            right,
            up: right.cross(ahead),
            ahead,
            lens: [
                LENS * size.y / size.x,
                LENS,
                (left - covered_right) / size.x,
                (bottom - top) / size.y,
            ],
            size,
        }
    }

    pub fn depth(&self, position: Vec3) -> f32 {
        (position - self.position).dot(self.ahead)
    }

    pub fn spot(&self, position: Vec3) -> Spot {
        let offset = position - self.position;
        let depth = offset.dot(self.ahead);
        let [across, upwards, right, up] = self.lens;
        let x = offset.dot(self.right) * across / depth + right;
        let y = offset.dot(self.up) * upwards / depth + up;
        Spot {
            place: Vec2::new(x * 0.5 + 0.5, 0.5 - y * 0.5) * self.size,
            depth,
            scale: upwards * self.size.y * 0.5 / depth,
        }
    }
}

/// The view of the whole system, as close as it fits. The planets stay in it wherever they are on
/// their orbits.
pub fn overview(bodies: &[Body], screen: &Screen) -> View {
    let free = screen.free();
    let mut view = View {
        target: Vec3::ZERO,
        yaw: 0.0,
        // A tall screen looks down more steeply, so that the system fills it.
        pitch: (1.3 - 0.42 * (free.x / free.y)).clamp(0.5, 0.84),
        distance: OVERVIEW.1,
    };
    let room = (free / 2.0 - Vec2::new(14.0, 16.0)).max(Vec2::ONE);
    for _ in 0..18 {
        let camera = Camera::new(&view, screen);
        let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for body in bodies {
            for place in body.orbit.places() {
                let spot = camera.spot(place);
                let reach = body.radius * spot.scale * body.reach();
                low = low.min(spot.place - reach);
                high = high.max(spot.place + reach);
            }
        }
        if !(low.is_finite() && high.is_finite()) {
            break;
        }
        // The near side looks larger, so the middle of the picture is not the star.
        let off = ((low + high) / 2.0 - screen.middle()) / camera.spot(view.target).scale;
        view.target += Vec3::new(off.x, 0.0, off.y / view.pitch.sin());
        let full = ((high - low) / 2.0 / room).max_element();
        view.distance = (view.distance * full).clamp(OVERVIEW.0, OVERVIEW.1);
    }
    view
}

/// The view of one planet. Fleets need some room around it.
pub fn close_up(body: &Body, fleets: bool, screen: &Screen) -> View {
    let fill = match body.reach() {
        reach if reach > 1.8 => 0.5,
        reach if reach > 1.0 => 0.62,
        _ if fleets => 0.68,
        _ => 0.8,
    };
    let tight = screen.free().min_element() * 0.5;
    View {
        target: body.position,
        yaw: side(body.position),
        pitch: 0.2,
        distance: body.radius * LENS * screen.size.y * 0.5 / (tight * fill),
    }
}

/// From the side, so that both day and night can be seen.
pub fn side(position: Vec3) -> f32 {
    f32::atan2(-position.x, -position.z) + 1.25
}

/// How much of the view is about the whole system, from 0 to 1. `overview` and `close_up` are the
/// distances of those views.
pub fn farness(distance: f32, overview: f32, close_up: f32) -> f32 {
    let close = CLOSE.max(close_up);
    let far = FAR.min(overview).max(close + 1.0);
    ((distance - close) / (far - close)).clamp(0.0, 1.0)
}

/// Moves the view from one place to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    from: View,
    pub to: View,
    seconds: f32,
}

impl Flight {
    pub fn new(from: View, to: View) -> Self {
        Self {
            from,
            to: short_way(from.yaw, to),
            seconds: 0.0,
        }
    }

    /// Returns where the view is now, and whether it has arrived.
    pub fn advance(&mut self, seconds: f32) -> (View, bool) {
        self.seconds += seconds;
        let share = (self.seconds / FLIGHT).min(1.0);
        if share >= 1.0 {
            return (self.to, true);
        }
        let eased = match share {
            early if early < 0.5 => 4.0 * early.powi(3),
            late => 1.0 - (2.0 - 2.0 * late).powi(3) / 2.0,
        };
        let mix = |from: f32, to: f32| from + (to - from) * eased;
        let (from, to) = (&self.from, &self.to);
        let view = View {
            target: from.target.lerp(to.target, eased),
            yaw: mix(from.yaw, to.yaw),
            pitch: mix(from.pitch, to.pitch),
            distance: mix(from.distance.ln(), to.distance.ln()).exp(),
        };
        (view, false)
    }
}

/// The same view, whole turns added or removed to bring it closest to `yaw`.
pub fn short_way(yaw: f32, mut view: View) -> View {
    view.yaw = yaw + (view.yaw - yaw + PI).rem_euclid(TAU) - PI;
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{bodies, tests::starter};

    const PHONE: Screen = Screen {
        size: Vec2::new(390.0, 394.0),
        insets: Insets {
            top: 56.0,
            right: 0.0,
            bottom: 26.0,
            left: 0.0,
        },
    };
    const DESKTOP: Screen = Screen {
        size: Vec2::new(835.0, 900.0),
        insets: Insets {
            top: 72.0,
            right: 70.0,
            bottom: 120.0,
            left: 0.0,
        },
    };

    #[test]
    fn the_overview_shows_every_planet_wherever_it_is() {
        let mut bodies = bodies(starter(), 0);
        for screen in [PHONE, DESKTOP] {
            let camera = Camera::new(&overview(&bodies, &screen), &screen);
            let (low, high) = (
                Vec2::new(screen.insets.left, screen.insets.top),
                screen.size - Vec2::new(screen.insets.right, screen.insets.bottom),
            );
            for body in &mut bodies {
                for step in 0..40_u8 {
                    body.travel(f32::from(step) * 90.0);
                    let spot = camera.spot(body.position);
                    let radius = body.radius * spot.scale;
                    assert!((spot.place - radius).cmpgt(low).all(), "{spot:?}");
                    assert!((spot.place + radius).cmplt(high).all(), "{spot:?}");
                }
            }
        }
    }

    #[test]
    fn a_planet_up_close_is_in_the_free_middle() {
        for body in &bodies(starter(), 0) {
            let camera = Camera::new(&close_up(body, false, &PHONE), &PHONE);
            let spot = camera.spot(body.position);
            assert!(spot.place.distance(PHONE.middle()) < 0.5);
            let size = 2.0 * body.radius * spot.scale;
            assert!((0.45..0.85).contains(&(size / PHONE.free().min_element())));
        }
    }

    #[test]
    fn a_flight_takes_the_short_way_and_arrives() {
        let from = View {
            target: Vec3::ZERO,
            yaw: 0.2 + 3.0 * TAU,
            pitch: 0.5,
            distance: 60.0,
        };
        let to = View {
            yaw: -0.1,
            distance: 10.0,
            ..from
        };
        let mut flight = Flight::new(from, to);
        assert!((flight.to.yaw - from.yaw).abs() < 0.31);
        let mut last = from.distance;
        loop {
            let (view, arrived) = flight.advance(0.1);
            assert!(view.distance <= last);
            last = view.distance;
            if arrived {
                assert_eq!(view, flight.to);
                break;
            }
        }
    }

    #[test]
    fn a_small_system_is_still_seen_as_a_whole() {
        assert_eq!(farness(30.0, 30.0, 0.0), 1.0);
        assert_eq!(farness(60.0, 60.0, 0.0), 1.0);
        assert_eq!(farness(10.0, 60.0, 0.0), 0.0);
        assert_eq!(farness(34.0, 60.0, 0.0), 0.5);
    }
}
