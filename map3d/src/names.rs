//! Finds room for the names of the planets.

use glam::Vec2;

use crate::{
    camera::{Camera, Screen},
    look::Ring,
    scene::{Body, SUN},
};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    low: Vec2,
    high: Vec2,
}

impl Area {
    fn around(middle: Vec2, half: f32) -> Self {
        Self {
            low: middle - half,
            high: middle + half,
        }
    }

    fn touches(&self, other: &Self) -> bool {
        // Names may be closer above each other than side by side.
        let space = Vec2::new(3.0, 1.0);
        self.low.cmplt(other.high + space).all() && self.high.cmpgt(other.low - space).all()
    }
}

/// Where the top left corner of each name goes, in CSS pixels. A name that would cover another name
/// or a planet moves to another side of its planet, or has no place at all. `sizes` has the size of
/// each name. The one in `first` chooses first, and then those closest to the eye.
///
/// `sides` remembers where each name was. Names that had a place choose before those that had none,
/// and stay on the same side while they can, so that they do not jump around as the planets move.
pub fn place(
    bodies: &[Body],
    sizes: &[Vec2],
    first: Option<usize>,
    sides: &mut Vec<Option<usize>>,
    camera: &Camera,
    screen: &Screen,
) -> Vec<Option<Vec2>> {
    let spots: Vec<_> = bodies
        .iter()
        .map(|body| camera.spot(body.position))
        .collect();
    let discs: Vec<_> = bodies
        .iter()
        .zip(&spots)
        .map(|(body, spot)| Area::around(spot.place, body.radius * spot.scale * 0.86))
        .collect();
    let star = camera.spot(glam::Vec3::ZERO);
    let mut taken = vec![Area::around(star.place, SUN * star.scale)];
    let insets = screen.insets;
    let low = Vec2::new(insets.left + 6.0, insets.top - 4.0);
    let high = screen.size - Vec2::new(insets.right + 6.0, insets.bottom - 8.0);

    sides.resize(bodies.len(), None);
    let mut order: Vec<_> = (0..bodies.len().min(sizes.len())).collect();
    order.sort_by(|&a, &b| {
        let later = |index: usize| (Some(index) != first, sides[index].is_none());
        let by_depth = spots[a].depth.total_cmp(&spots[b].depth);
        later(a).cmp(&later(b)).then(by_depth)
    });
    let mut places = vec![None; bodies.len()];
    for index in order {
        let (spot, size) = (spots[index], sizes[index]);
        let old = sides[index].take();
        if spot.depth <= 0.0 {
            continue;
        }
        let radius = bodies[index].radius * spot.scale;
        let gap = match bodies[index].look.ring {
            Some(Ring::Ice) => radius * 0.35,
            _ => 0.0,
        };
        let below = spot.place + Vec2::new(-size.x / 2.0, radius + 4.0 + gap);
        let above = spot.place - Vec2::new(size.x / 2.0, radius + 4.0 + gap + size.y);
        let aside = radius + 7.0 + gap * 3.0;
        let right = spot.place + Vec2::new(aside, -size.y / 2.0);
        let left = spot.place - Vec2::new(aside + size.x, size.y / 2.0);
        let corners = [below, right, left, above];
        let side = old.into_iter().chain(0..corners.len()).find(|&side| {
            let corner = corners[side];
            let area = Area {
                low: corner,
                high: corner + size,
            };
            let others = discs
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index);
            area.low.cmpgt(low).all()
                && area.high.cmplt(high).all()
                && !taken
                    .iter()
                    .chain(others.map(|(_, disc)| disc))
                    .any(|other| area.touches(other))
        });
        sides[index] = side;
        places[index] = side.map(|side| corners[side]);
        if let Some(corner) = places[index] {
            taken.push(Area {
                low: corner,
                high: corner + size,
            });
        }
    }
    places
}

/// Where the name of the planet goes that the view flies to: below it, or nowhere once it is too
/// close for that.
pub fn below(body: &Body, size: Vec2, camera: &Camera, screen: &Screen) -> Option<Vec2> {
    let spot = camera.spot(body.position);
    let radius = body.radius * spot.scale * body.reach();
    let corner = spot.place + Vec2::new(-size.x / 2.0, radius + 6.0);
    let insets = screen.insets;
    let low = Vec2::new(insets.left, insets.top);
    let high = screen.size - Vec2::new(insets.right, insets.bottom);
    let fits = corner.cmpgt(low).all() && (corner + size).cmplt(high).all();
    (spot.depth > 0.0 && fits).then_some(corner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::{Insets, overview},
        scene::{bodies, tests::starter},
    };

    fn placed(size: Vec2, name: Vec2, first: Option<usize>) -> Vec<Option<Vec2>> {
        let screen = Screen {
            size,
            insets: Insets::default(),
        };
        let bodies = bodies(starter(), 0);
        let camera = Camera::new(&overview(&bodies, &screen), &screen);
        let sizes = vec![name; bodies.len()];
        place(&bodies, &sizes, first, &mut Vec::new(), &camera, &screen)
    }

    #[test]
    fn names_do_not_cover_each_other() {
        let name = Vec2::new(90.0, 18.0);
        let places = placed(Vec2::new(390.0, 400.0), name, None);
        let shown: Vec<_> = places.iter().flatten().collect();
        assert!(shown.len() >= 8, "{places:?}");
        for (index, one) in shown.iter().enumerate() {
            for other in &shown[..index] {
                assert!((*one - *other).abs().cmpge(name).any(), "{one} and {other}");
            }
        }
    }

    #[test]
    fn the_name_of_a_planet_that_fills_the_view_has_no_place() {
        let screen = Screen {
            size: Vec2::new(390.0, 400.0),
            insets: Insets::default(),
        };
        let bodies = bodies(starter(), 0);
        let mut view = overview(&bodies, &screen);
        view.target = bodies[5].position;
        let name = Vec2::new(90.0, 18.0);
        let far = below(&bodies[5], name, &Camera::new(&view, &screen), &screen).unwrap();
        assert!((far.x + 45.0 - 195.0).abs() < 0.5 && far.y > 200.0);
        view.distance = bodies[5].radius * 2.5;
        let close = below(&bodies[5], name, &Camera::new(&view, &screen), &screen);
        assert_eq!(close, None);
    }

    #[test]
    fn a_large_screen_has_room_for_every_name() {
        let places = placed(Vec2::new(900.0, 800.0), Vec2::new(110.0, 20.0), None);
        assert!(places.iter().all(Option::is_some), "{places:?}");
    }

    #[test]
    fn the_first_name_chooses_before_the_others() {
        let places = |first| placed(Vec2::new(300.0, 260.0), Vec2::new(70.0, 16.0), first);
        let without = places(None);
        let with: Vec<_> = (0..without.len())
            .map(|index| places(Some(index))[index])
            .collect();
        for (without, with) in without.iter().zip(&with) {
            assert!(without.is_none() || with.is_some());
        }
        assert_ne!(without, with);
    }

    #[test]
    fn names_rarely_jump_while_the_planets_move() {
        let screen = Screen {
            size: Vec2::new(390.0, 400.0),
            insets: Insets::default(),
        };
        let mut bodies = bodies(starter(), 0);
        let camera = Camera::new(&overview(&bodies, &screen), &screen);
        let sizes = vec![Vec2::new(80.0, 16.0); bodies.len()];
        let (mut sides, mut jumps, mut hidden) = (Vec::new(), 0, 0);
        // Ten minutes.
        for tick in 0..6000_u16 {
            for body in &mut bodies {
                body.travel(f32::from(tick) * 0.1);
            }
            let before = sides.clone();
            place(&bodies, &sizes, None, &mut sides, &camera, &screen);
            hidden += sides.iter().filter(|side| side.is_none()).count();
            let changed = before.iter().zip(&sides).filter(|(old, new)| old != new);
            jumps += changed.count();
        }
        assert!(jumps < 150, "{jumps}");
        assert!(hidden < 6000 * 4, "{hidden}");
    }
}
