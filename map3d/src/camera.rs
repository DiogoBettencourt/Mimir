//! The camera: orbiting, zooming and moving between everything and one planet.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec2Swizzles, Vec3};

use crate::gesture::Gesture;

pub const FIELD_OF_VIEW: f32 = 0.75;

const RADIANS_PER_PIXEL: f32 = 0.006;
const MAX_PITCH: f32 = 1.45;
const MIN_PITCH: f32 = -1.2;
/// How quickly the camera catches up with where it should be, per second.
const FOLLOW_SPEED: f32 = 9.0;

/// How far down the screen the near side may reach in the overview, from the middle (0) to the
/// bottom (1), and how far to the sides. The rest is for the names.
const NEAR_SIDE: f32 = 0.66;
const SIDES: f32 = 0.74;
const OVERVIEW_PITCH: f32 = 0.85;
/// How much closer the camera is when it leaves a star than in the overview, and how much further
/// away when it arrives.
const LEAVING: f32 = 0.3;
const ARRIVING: f32 = 1.9;
/// Share of the screen that a focused planet takes up, measured along the shorter side.
const FOCUS_FILL: f32 = 0.62;

#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    focus: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

/// How much there is to see in an overview, from the middle to the edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub x: f32,
    pub z: f32,
    /// Whether the camera may look along X, if that fits the screen better.
    pub turns: bool,
}

impl Extent {
    /// Of balls with a place and a radius.
    pub fn of(balls: impl Iterator<Item = (Vec3, f32)>, turns: bool) -> Self {
        // So that the star of an empty system does not fill the screen.
        let least = Self {
            x: 4.0,
            z: 4.0,
            turns,
        };
        balls.fold(least, |all, (place, radius)| Self {
            x: all.x.max(place.x.abs() + radius),
            z: all.z.max(place.z.abs() + radius),
            turns,
        })
    }
}

/// Where the player looks from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Eye {
    pub fn forward(self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// Turns places on the map into places as seen from here.
    pub fn view(self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position).inverse()
    }

    /// The direction through a point on a screen of this size.
    pub fn direction(self, point: Vec2, screen: Vec2) -> Vec3 {
        let half = (FIELD_OF_VIEW / 2.0).tan();
        let across = (point * 2.0 - screen) / screen.y * half;
        (self.rotation * Vec3::new(across.x, -across.y, -1.0)).normalize()
    }
}

/// Orbits a point. Changes go to `target`, and the camera glides after it.
#[derive(Debug)]
pub struct OrbitCamera {
    current: View,
    target: View,
    zoom_limits: (f32, f32),
}

impl OrbitCamera {
    /// A view of everything.
    pub fn overview(extent: Extent, aspect: f32) -> Self {
        let view = overview(extent, aspect);
        Self {
            current: view,
            target: view,
            zoom_limits: overview_limits(view.distance),
        }
    }

    /// An overview that starts further away.
    pub fn arriving(extent: Extent, aspect: f32) -> Self {
        let mut camera = Self::overview(extent, aspect);
        camera.current.distance *= ARRIVING;
        camera
    }

    /// An overview that starts close to one place.
    pub fn leaving(place: Vec3, extent: Extent, aspect: f32) -> Self {
        let mut camera = Self::overview(extent, aspect);
        camera.current.focus = place;
        camera.current.distance *= LEAVING;
        camera
    }

    /// Moves close to a place in the overview.
    pub fn approach(&mut self, place: Vec3) {
        self.target.focus = place;
        self.target.distance *= LEAVING * 0.5;
    }

    pub fn back_off(&mut self) {
        self.target.distance *= ARRIVING;
    }

    /// Goes where it should be at once.
    pub fn arrive(&mut self) {
        self.current = self.target;
    }

    pub fn show_all(&mut self, extent: Extent, aspect: f32) {
        let yaw = self.target.yaw;
        self.target = overview(extent, aspect);
        // Take the short way round instead of unwinding every turn the player has made.
        self.target.yaw = nearest_turn(self.target.yaw, yaw);
        self.zoom_limits = overview_limits(self.target.distance);
    }

    pub fn show_planet(&mut self, position: Vec3, radius: f32, aspect: f32) {
        let half_angle = (FIELD_OF_VIEW / 2.0).tan() * aspect.min(1.0);
        self.target.focus = position;
        self.target.distance = radius / (half_angle * FOCUS_FILL);
        self.target.pitch = 0.3;
        // Look from the side, so that both day and night can be seen.
        let outwards = position.x.atan2(position.z);
        self.target.yaw = nearest_turn(outwards + 1.9, self.target.yaw);
        self.zoom_limits = (radius * 1.6, self.target.distance * 2.5);
    }

    pub fn apply(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Orbit(delta) => self.orbit(-delta * RADIANS_PER_PIXEL),
            Gesture::Zoom(factor) => {
                let (min, max) = self.zoom_limits;
                self.target.distance = (self.target.distance * factor).clamp(min, max);
            }
            Gesture::Tap(_) => {}
        }
    }

    /// Turns by an angle around and above the focus.
    pub fn orbit(&mut self, angle: Vec2) {
        self.target.yaw += angle.x;
        self.target.pitch = (self.target.pitch - angle.y).clamp(MIN_PITCH, MAX_PITCH);
    }

    /// Moves towards the target and returns where the camera should be.
    pub fn advance(&mut self, seconds: f32) -> Eye {
        let t = 1.0 - (-FOLLOW_SPEED * seconds).exp();
        let (current, target) = (&mut self.current, &self.target);
        current.focus = current.focus.lerp(target.focus, t);
        current.yaw += (target.yaw - current.yaw) * t;
        current.pitch += (target.pitch - current.pitch) * t;
        current.distance += (target.distance - current.distance) * t;

        let rotation = Quat::from_euler(EulerRot::YXZ, current.yaw, -current.pitch, 0.0);
        Eye {
            position: current.focus + rotation * Vec3::Z * current.distance,
            rotation,
        }
    }
}

fn overview(extent: Extent, aspect: f32) -> View {
    let half_height = (FIELD_OF_VIEW / 2.0).tan();
    let half_width = half_height * aspect * SIDES;
    // Tall screens look along the longer side, and wide screens look across it.
    let turn = extent.turns && (aspect < 1.0) == (extent.x > extent.z);
    let (across, towards) = if turn {
        (extent.z, extent.x)
    } else {
        (extent.x, extent.z)
    };
    // The near side is closer to the camera, so it looks larger and sits lower on the screen.
    let (down, closer) = (Vec2::from_angle(OVERVIEW_PITCH) * towards).yx().into();
    let distance = (across / half_width).max(down / (half_height * NEAR_SIDE) + closer);
    View {
        focus: Vec3::ZERO,
        yaw: if turn { FRAC_PI_2 } else { 0.0 },
        pitch: OVERVIEW_PITCH,
        distance,
    }
}

fn overview_limits(distance: f32) -> (f32, f32) {
    (distance * 0.35, distance * 1.8)
}

/// The same angle as `angle`, whole turns added or removed to bring it closest to `reference`.
fn nearest_turn(angle: f32, reference: f32) -> f32 {
    angle + ((reference - angle) / TAU).round() * TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: Extent = Extent {
        x: 4.4,
        z: 9.5,
        turns: true,
    };

    fn settle(camera: &mut OrbitCamera) -> Eye {
        for _ in 0..200 {
            camera.advance(0.05);
        }
        camera.advance(0.05)
    }

    #[test]
    fn a_focused_planet_is_centred() {
        let planet = Vec3::new(3.0, 0.0, -4.0);
        let mut camera = OrbitCamera::overview(SYSTEM, 0.45);
        camera.show_planet(planet, 1.0, 0.45);
        let eye = settle(&mut camera);
        let towards = (planet - eye.position).normalize();
        assert!(eye.forward().dot(towards) > 0.999);
    }

    #[test]
    fn the_overview_shows_every_side() {
        for aspect in [0.45, 0.8, 1.2, 2.2] {
            for turns in [false, true] {
                let extent = Extent { turns, ..SYSTEM };
                let eye = settle(&mut OrbitCamera::overview(extent, aspect));
                let half = (FIELD_OF_VIEW / 2.0).tan();
                for side in [Vec3::X * extent.x, Vec3::Z * extent.z] {
                    for place in [side, -side] {
                        let seen = eye.view().transform_point3(place) / half;
                        let (x, y) = (seen.x / -seen.z / aspect, seen.y / -seen.z);
                        assert!(x.abs() < 0.9 && y.abs() < 0.8, "{aspect}: {x}, {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn zoom_stays_outside_the_planet() {
        let mut camera = OrbitCamera::overview(SYSTEM, 1.5);
        camera.show_planet(Vec3::ZERO, 1.0, 1.5);
        camera.apply(Gesture::Zoom(0.0001));
        assert!(settle(&mut camera).position.length() > 1.5);
    }

    #[test]
    fn returning_to_the_system_takes_the_short_way_round() {
        let mut camera = OrbitCamera::overview(SYSTEM, 0.45);
        camera.orbit(Vec2::new(TAU * 3.0 + 0.2, 0.0));
        let before = camera.target.yaw;
        camera.show_all(SYSTEM, 0.45);
        assert!((camera.target.yaw - before).abs() < 0.3);
    }
}
