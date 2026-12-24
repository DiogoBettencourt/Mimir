//! The camera: orbiting, zooming and moving between the system and one planet.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec2Swizzles, Vec3};

use crate::gesture::Gesture;

pub const FIELD_OF_VIEW: f32 = 0.75;

const RADIANS_PER_PIXEL: f32 = 0.006;
const MAX_PITCH: f32 = 1.45;
const MIN_PITCH: f32 = -1.2;
/// How quickly the camera catches up with where it should be, per second.
const FOLLOW_SPEED: f32 = 9.0;

/// Half the size of the system as seen in the overview, along its long and short sides.
const SYSTEM_HALF_LENGTH: f32 = 9.5;
const SYSTEM_HALF_WIDTH: f32 = 4.4;
/// How far down the screen the near side of the system may reach, from the middle (0) to the
/// bottom (1). The rest is for the buttons, which take up more of a wide, short screen.
const NEAR_SIDE_TALL: f32 = 0.8;
const NEAR_SIDE_WIDE: f32 = 0.55;
const OVERVIEW_PITCH: f32 = 0.85;
/// Share of the screen that a focused planet takes up, measured along the shorter side.
const FOCUS_FILL: f32 = 0.62;

#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    focus: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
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
    /// A view of the whole system. The system is longer than it is wide, so tall screens look
    /// along it and wide screens look across it.
    pub fn overview(aspect: f32) -> Self {
        let view = overview(aspect);
        Self {
            current: view,
            target: view,
            zoom_limits: overview_limits(view.distance),
        }
    }

    pub fn show_system(&mut self, aspect: f32) {
        let yaw = self.target.yaw;
        self.target = overview(aspect);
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

fn overview(aspect: f32) -> View {
    let tall = aspect < 1.0;
    let half_height = (FIELD_OF_VIEW / 2.0).tan();
    let half_width = half_height * aspect;
    let (across, towards, near_side) = if tall {
        (SYSTEM_HALF_WIDTH, SYSTEM_HALF_LENGTH, NEAR_SIDE_TALL)
    } else {
        (SYSTEM_HALF_LENGTH, SYSTEM_HALF_WIDTH, NEAR_SIDE_WIDE)
    };
    // The near side is closer to the camera, so it looks larger and sits lower on the screen.
    let (down, closer) = (Vec2::from_angle(OVERVIEW_PITCH) * towards).yx().into();
    let distance = (across / half_width).max(down / (half_height * near_side) + closer);
    View {
        focus: Vec3::ZERO,
        yaw: if tall { 0.0 } else { FRAC_PI_2 },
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

    fn settle(camera: &mut OrbitCamera) -> Eye {
        for _ in 0..200 {
            camera.advance(0.05);
        }
        camera.advance(0.05)
    }

    #[test]
    fn a_focused_planet_is_centred() {
        let planet = Vec3::new(3.0, 0.0, -4.0);
        let mut camera = OrbitCamera::overview(0.45);
        camera.show_planet(planet, 1.0, 0.45);
        let eye = settle(&mut camera);
        let towards = (planet - eye.position).normalize();
        assert!(eye.forward().dot(towards) > 0.999);
    }

    #[test]
    fn the_overview_leaves_room_for_the_buttons() {
        for (aspect, near_side, limit) in [
            (0.45, Vec3::Z * SYSTEM_HALF_LENGTH, NEAR_SIDE_TALL),
            (2.2, Vec3::X * SYSTEM_HALF_WIDTH, NEAR_SIDE_WIDE),
        ] {
            let view = settle(&mut OrbitCamera::overview(aspect));
            let point = view.view().transform_point3(near_side);
            let height = point.y / -point.z / (FIELD_OF_VIEW / 2.0).tan();
            assert!((-limit - 0.01..0.0).contains(&height), "{aspect}: {height}");
        }
    }

    #[test]
    fn zoom_stays_outside_the_planet() {
        let mut camera = OrbitCamera::overview(1.5);
        camera.show_planet(Vec3::ZERO, 1.0, 1.5);
        camera.apply(Gesture::Zoom(0.0001));
        assert!(settle(&mut camera).position.length() > 1.5);
    }

    #[test]
    fn returning_to_the_system_takes_the_short_way_round() {
        let mut camera = OrbitCamera::overview(0.45);
        camera.orbit(Vec2::new(TAU * 3.0 + 0.2, 0.0));
        let before = camera.target.yaw;
        camera.show_system(0.45);
        assert!((camera.target.yaw - before).abs() < 0.3);
    }
}
