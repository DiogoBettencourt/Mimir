//! Turns fingers and mouse buttons into map gestures.

use glam::Vec2;

/// How far a finger may slip, in logical pixels, before a tap becomes a drag.
const TAP_SLOP: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// A drag by this many logical pixels.
    Orbit(Vec2),
    /// The distance to the map should be multiplied by this.
    Zoom(f32),
    /// A press and release in one place.
    Tap(Vec2),
}

#[derive(Debug, Clone, Copy)]
struct Pointer {
    id: u64,
    start: Vec2,
    position: Vec2,
}

/// Follows every finger that is down. A mouse with its button held counts as one finger.
#[derive(Debug, Default)]
pub struct GestureTracker {
    pointers: Vec<Pointer>,
    /// Set once the current touch can no longer be a tap, until every finger is lifted.
    dragging: bool,
}

impl GestureTracker {
    /// Whether a finger is down.
    pub fn is_down(&self) -> bool {
        !self.pointers.is_empty()
    }

    pub fn press(&mut self, id: u64, position: Vec2) {
        self.pointers.retain(|pointer| pointer.id != id);
        self.pointers.push(Pointer {
            id,
            start: position,
            position,
        });
        // A second finger means a pinch, so lifting either one must not select a planet.
        self.dragging |= self.pointers.len() > 1;
    }

    pub fn move_to(&mut self, id: u64, position: Vec2) -> Option<Gesture> {
        let index = self.pointers.iter().position(|pointer| pointer.id == id)?;
        let before = self.pointers[index].position;

        if !self.dragging {
            if position.distance(self.pointers[index].start) <= TAP_SLOP {
                return None;
            }
            // Start from here, so that the view does not jump by the distance already covered.
            self.dragging = true;
            self.pointers[index].position = position;
            return None;
        }

        self.pointers[index].position = position;
        match self.pointers[..] {
            [_] => Some(Gesture::Orbit(position - before)),
            [a, b] => {
                let other = if index == 0 { b } else { a }.position;
                let (old, new) = (before.distance(other), position.distance(other));
                (old > 1.0 && new > 1.0).then(|| Gesture::Zoom(old / new))
            }
            _ => None,
        }
    }

    pub fn release(&mut self, id: u64) -> Option<Gesture> {
        let index = self.pointers.iter().position(|pointer| pointer.id == id)?;
        let pointer = self.pointers.remove(index);
        let tap = !self.dragging;
        if self.pointers.is_empty() {
            self.dragging = false;
        }
        tap.then_some(Gesture::Tap(pointer.start))
    }

    /// Forgets a finger without treating it as a tap.
    pub fn cancel(&mut self, id: u64) {
        self.pointers.retain(|pointer| pointer.id != id);
        self.dragging = !self.pointers.is_empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Vec2 = Vec2::new(100.0, 100.0);

    #[test]
    fn a_still_press_is_a_tap() {
        let mut tracker = GestureTracker::default();
        tracker.press(1, START);
        assert_eq!(tracker.move_to(1, START + Vec2::new(4.0, -3.0)), None);
        assert_eq!(tracker.release(1), Some(Gesture::Tap(START)));
    }

    #[test]
    fn a_drag_orbits_and_never_taps() {
        let mut tracker = GestureTracker::default();
        tracker.press(1, START);
        assert_eq!(tracker.move_to(1, START + Vec2::X * 20.0), None);
        assert_eq!(
            tracker.move_to(1, START + Vec2::X * 25.0),
            Some(Gesture::Orbit(Vec2::X * 5.0))
        );
        // Even when the finger comes back to where it started.
        tracker.move_to(1, START);
        assert_eq!(tracker.release(1), None);
    }

    #[test]
    fn spreading_two_fingers_zooms_in_and_never_taps() {
        let mut tracker = GestureTracker::default();
        tracker.press(1, START);
        tracker.press(2, START + Vec2::X * 100.0);
        assert_eq!(
            tracker.move_to(2, START + Vec2::X * 200.0),
            Some(Gesture::Zoom(0.5))
        );
        assert_eq!(tracker.release(1), None);
        assert_eq!(tracker.release(2), None);
    }

    #[test]
    fn the_next_touch_after_a_drag_can_tap() {
        let mut tracker = GestureTracker::default();
        tracker.press(1, START);
        tracker.move_to(1, START + Vec2::X * 50.0);
        tracker.release(1);
        tracker.press(2, START);
        assert_eq!(tracker.release(2), Some(Gesture::Tap(START)));
    }

    #[test]
    fn a_cancelled_touch_does_nothing() {
        let mut tracker = GestureTracker::default();
        tracker.press(1, START);
        tracker.cancel(1);
        assert_eq!(tracker.release(1), None);
    }
}
