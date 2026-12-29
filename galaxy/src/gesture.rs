//! Turns fingers and mouse buttons into movements of the view.

use glam::Vec2;

/// How far a finger may slip, in CSS pixels, before a tap becomes a drag.
const SLIP: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Take hold of the map at the first place and move it to the second.
    Move(Vec2, Vec2),
    /// Turn the view by this many CSS pixels.
    Turn(Vec2),
    /// Multiply the distance by the number, towards the place. Fingers also turn the view: around,
    /// in radians, and up or down in CSS pixels.
    Pinch {
        place: Vec2,
        factor: f32,
        twist: f32,
        tilt: f32,
    },
    Tap(Vec2),
}

#[derive(Debug, Clone, Copy)]
struct Pointer {
    id: u64,
    start: Vec2,
    place: Vec2,
    turns: bool,
}

/// Follows every finger that is down. A mouse with a button held counts as one.
#[derive(Debug, Default)]
pub struct Hand {
    pointers: Vec<Pointer>,
    dragging: bool,
}

impl Hand {
    pub fn is_down(&self) -> bool {
        !self.pointers.is_empty()
    }

    /// `turns` for the mouse buttons that turn the view instead of moving it.
    pub fn press(&mut self, id: u64, place: Vec2, turns: bool) {
        self.cancel(id);
        self.pointers.push(Pointer {
            id,
            start: place,
            place,
            turns,
        });
        self.dragging |= self.pointers.len() > 1;
    }

    pub fn slide(&mut self, id: u64, place: Vec2) -> Option<Gesture> {
        let index = self.pointers.iter().position(|one| one.id == id)?;
        let before = self.pointers[index];
        if !self.dragging && place.distance(before.start) <= SLIP {
            return None;
        }
        self.pointers[index].place = place;
        if !self.dragging {
            // From here on, so that the view does not jump.
            self.dragging = true;
            return None;
        }
        match self.pointers[..] {
            [one] if one.turns => Some(Gesture::Turn(place - before.place)),
            [_] => Some(Gesture::Move(before.place, place)),
            [one, two] => {
                let other = if index == 0 { two } else { one }.place;
                let (old, new) = (before.place - other, place - other);
                (old.length() > 1.0 && new.length() > 1.0).then(|| Gesture::Pinch {
                    place: (place + other) / 2.0,
                    factor: old.length() / new.length(),
                    twist: old.angle_to(new),
                    // Two fingers that slide up or down together do so half each.
                    tilt: (place.y - before.place.y) / 2.0,
                })
            }
            _ => None,
        }
    }

    pub fn release(&mut self, id: u64) -> Option<Gesture> {
        let index = self.pointers.iter().position(|one| one.id == id)?;
        let pointer = self.pointers.remove(index);
        let tap = !self.dragging && !pointer.turns;
        self.dragging &= self.is_down();
        tap.then_some(Gesture::Tap(pointer.start))
    }

    /// Forgets a finger without treating it as a tap.
    pub fn cancel(&mut self, id: u64) {
        self.pointers.retain(|one| one.id != id);
        self.dragging = self.is_down();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Vec2 = Vec2::new(100.0, 100.0);

    #[test]
    fn a_still_finger_taps_and_a_moving_one_drags() {
        let mut hand = Hand::default();
        hand.press(1, PLACE, false);
        assert_eq!(hand.slide(1, PLACE + 3.0), None);
        assert_eq!(hand.release(1), Some(Gesture::Tap(PLACE)));

        hand.press(1, PLACE, false);
        let (first, second) = (PLACE + Vec2::X * 20.0, PLACE + Vec2::X * 25.0);
        assert_eq!(hand.slide(1, first), None);
        assert_eq!(hand.slide(1, second), Some(Gesture::Move(first, second)));
        assert_eq!(hand.release(1), None);
        assert!(!hand.is_down());
    }

    #[test]
    fn two_fingers_zoom_and_turn_and_never_tap() {
        let mut hand = Hand::default();
        hand.press(1, PLACE, false);
        hand.press(2, PLACE + Vec2::X * 100.0, false);
        let Some(Gesture::Pinch { factor, twist, .. }) = hand.slide(2, PLACE + Vec2::X * 200.0)
        else {
            panic!("no pinch");
        };
        assert_eq!((factor, twist), (0.5, 0.0));
        assert_eq!(hand.release(1), None);
        assert_eq!(hand.release(2), None);
    }

    #[test]
    fn the_other_mouse_button_turns_the_view() {
        let mut hand = Hand::default();
        hand.press(1, PLACE, true);
        hand.slide(1, PLACE + 20.0);
        assert_eq!(
            hand.slide(1, PLACE + 30.0),
            Some(Gesture::Turn(Vec2::splat(10.0)))
        );
        hand.cancel(1);
        hand.press(1, PLACE, true);
        assert_eq!(hand.release(1), None);
    }
}
