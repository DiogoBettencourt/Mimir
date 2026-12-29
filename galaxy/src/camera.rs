//! Where the player looks from. Places are exact to far less than the size of a star system, on
//! the other side of the galaxy too, because only differences to the eye are rounded.

use glam::{DVec3, Vec2, Vec3};

/// How much a view enlarges: 1 divided by the tangent of half the angle that it covers upwards.
pub const LENS: f32 = 2.0;

/// The canvas in CSS pixels, and the edges of it that something else covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub size: Vec2,
    /// At the top, right, bottom and left.
    pub covered: [f32; 4],
}

impl Screen {
    pub fn middle(&self) -> Vec2 {
        let [top, right, bottom, left] = self.covered;
        self.size / 2.0 + Vec2::new(left - right, top - bottom) / 2.0
    }
}

/// What the view is turned around, from where, and from how many light years away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub focus: DVec3,
    pub distance: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub eye: DVec3,
    pub right: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    pub screen: Screen,
}

impl Camera {
    pub fn new(view: &View, screen: Screen) -> Self {
        let (sin, cos) = view.yaw.sin_cos();
        let (rise, flat) = view.pitch.sin_cos();
        let back = Vec3::new(sin * flat, rise, cos * flat);
        let right = Vec3::new(cos, 0.0, -sin);
        Self {
            eye: view.focus + back.as_dvec3() * view.distance,
            right,
            up: back.cross(right),
            ahead: -back,
            screen,
        }
    }

    /// CSS pixels for something as wide as it is far away.
    pub fn scale(&self) -> f32 {
        LENS * self.screen.size.y / 2.0
    }

    /// Where an offset from the eye is on the screen, if it is in front.
    #[inline(always)]
    pub fn place(&self, offset: Vec3) -> Option<Vec2> {
        let depth = offset.dot(self.ahead);
        let across = Vec2::new(offset.dot(self.right), -offset.dot(self.up));
        (depth > 0.0).then(|| self.screen.middle() + across / depth * self.scale())
    }

    /// The direction behind a place on the screen. Its length ahead is 1.
    pub fn ray(&self, place: Vec2) -> Vec3 {
        let across = (place - self.screen.middle()) / self.scale();
        self.ahead + self.right * across.x - self.up * across.y
    }

    /// The angles that the whole screen covers to each side of straight ahead, as tangents: left,
    /// right, down and up.
    pub fn edges(&self) -> [f32; 4] {
        let (middle, size, scale) = (self.screen.middle(), self.screen.size, self.scale());
        [
            middle.x / scale,
            (size.x - middle.x) / scale,
            (size.y - middle.y) / scale,
            middle.y / scale,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_leads_back_to_its_place_on_the_screen() {
        let screen = Screen {
            size: Vec2::new(400.0, 800.0),
            covered: [60.0, 0.0, 200.0, 0.0],
        };
        let view = View {
            focus: DVec3::new(30_000.0, 12.0, -7000.0),
            distance: 3.0,
            yaw: 0.7,
            pitch: 0.4,
        };
        let camera = Camera::new(&view, screen);
        let focus = (view.focus - camera.eye).as_vec3();
        let middle = camera.place(focus).unwrap();
        assert!(middle.distance(Vec2::new(200.0, 330.0)) < 0.01, "{middle}");
        for place in [Vec2::new(3.0, 700.0), Vec2::new(390.0, 20.0)] {
            let back = camera.place(camera.ray(place) * 55.0).unwrap();
            assert!(back.distance(place) < 0.01);
        }
    }
}
