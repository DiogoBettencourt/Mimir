//! The terrain that the group owns, as simple shapes at their real size.
//!
//! The list belongs to all players and not to a campaign, because the same pieces are on the table
//! in every campaign.

use crate::team::{checked_line, checked_name};
use serde::{Deserialize, Serialize};

/// A length in hundredths of an inch, so that sizes stay exact.
pub type Length = i32;

/// An inch as a [`Length`].
pub const INCH: Length = 100;

/// A kind of piece that the group owns, with how many of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terrain {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::as_json")]
    pub content: TerrainContent,
    /// Counts the changes, so that nobody saves over a change that they have not seen.
    pub revision: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainContent {
    /// Where it came from, such as a box or a 3D print. Can be empty.
    #[serde(default)]
    pub origin: String,
    pub count: u8,
    pub shape: Shape,
    /// Nothing while nobody knows it.
    pub size: Option<Size>,
    /// Whether someone measured the size. Otherwise it only holds the place of the real one.
    #[serde(default)]
    pub is_measured: bool,
}

/// How large a piece is before it is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: Length,
    pub depth: Length,
    pub height: Length,
}

/// What a piece looks like from above.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    Rectangle,
    /// As wide as it is deep.
    Circle,
    /// Two walls that meet in the lower left corner.
    LShape {
        /// How thick its walls are.
        wall: Length,
    },
    /// Straight sides between corners. They count from the upper left of the piece.
    Outline {
        corners: Vec<Point>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: Length,
    pub y: Length,
}

/// What a player says about a piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainEdit {
    pub name: String,
    pub content: TerrainContent,
    /// The one that the player changed, or 0 for a new piece.
    #[serde(default)]
    pub revision: u32,
}

/// The largest size of a piece, which is more than any board has.
pub const LONGEST_SIDE: Length = 72 * INCH;
pub const MOST_CORNERS: usize = 24;
/// The most that the group can own of one piece.
pub const MOST_PIECES: u8 = 99;

impl TerrainEdit {
    /// The edit in the form in which it is kept, or what is wrong with it, for the player to read.
    pub fn checked(self) -> Result<Self, &'static str> {
        Ok(Self {
            name: checked_name(&self.name)?,
            content: self.content.checked()?,
            ..self
        })
    }
}

impl TerrainContent {
    fn checked(mut self) -> Result<Self, &'static str> {
        self.origin = checked_line(&self.origin)?;
        if self.count > MOST_PIECES {
            return Err("You can own at most 99 of a piece.");
        }
        if let Shape::Outline { corners } = &mut self.shape {
            let height = self.size.map_or(0, |size| size.height);
            self.size = Some(fit(corners, height)?);
        }
        let Some(size) = &mut self.size else {
            self.is_measured = false;
            return Ok(self);
        };
        if self.shape == Shape::Circle {
            size.depth = size.width;
        }
        let side = 1..=LONGEST_SIDE;
        if !side.contains(&size.width) || !side.contains(&size.depth) {
            return Err("A piece has to be wider and deeper than nothing, and at most 72 inches.");
        }
        if !(0..=LONGEST_SIDE).contains(&size.height) {
            return Err("A piece can be at most 72 inches high.");
        }
        if let Shape::LShape { wall } = self.shape
            && !(1..size.width.min(size.depth)).contains(&wall)
        {
            return Err(
                "The walls of an L-shape have to be thinner than the piece is wide and deep.",
            );
        }
        Ok(self)
    }
}

/// Moves corners so that they start at the upper left of the piece, and says how large it is.
fn fit(corners: &mut [Point], height: Length) -> Result<Size, &'static str> {
    const WRONG: &str = "An outline needs at least 3 corners that are not in one line.";
    if corners.len() > MOST_CORNERS {
        return Err("An outline can have at most 24 corners.");
    }
    let near = -LONGEST_SIDE..=LONGEST_SIDE;
    let far = |one: &Point| !near.contains(&one.x) || !near.contains(&one.y);
    if corners.iter().any(far) {
        return Err("An outline can be at most 72 inches wide and deep.");
    }
    let least = |of: fn(&Point) -> Length| corners.iter().map(of).min().ok_or(WRONG);
    let (left, top) = (least(|one| one.x)?, least(|one| one.y)?);
    for corner in corners.iter_mut() {
        *corner = Point {
            x: corner.x - left,
            y: corner.y - top,
        };
    }
    let after = corners.iter().cycle().skip(1);
    let area = corners.iter().zip(after).map(|(one, next)| {
        i64::from(one.x) * i64::from(next.y) - i64::from(next.x) * i64::from(one.y)
    });
    if corners.len() < 3 || area.sum::<i64>() == 0 {
        return Err(WRONG);
    }
    let most = |of: fn(&Point) -> Length| corners.iter().map(of).max().unwrap_or(0);
    Ok(Size {
        width: most(|one| one.x),
        depth: most(|one| one.y),
        height,
    })
}

impl Shape {
    /// The corners around the middle of a piece, or nothing for a circle.
    pub fn corners(&self, size: Size) -> Option<Vec<(f64, f64)>> {
        let (width, depth) = (size.width, size.depth);
        let corners = match self {
            Self::Circle => return None,
            Self::Rectangle => vec![(0, 0), (width, 0), (width, depth), (0, depth)],
            Self::LShape { wall } => vec![
                (0, 0),
                (*wall, 0),
                (*wall, depth - wall),
                (width, depth - wall),
                (width, depth),
                (0, depth),
            ],
            Self::Outline { corners } => corners.iter().map(|one| (one.x, one.y)).collect(),
        };
        let (middle_x, middle_y) = (f64::from(width) / 2.0, f64::from(depth) / 2.0);
        let around = |(x, y)| (f64::from(x) - middle_x, f64::from(y) - middle_y);
        Some(corners.into_iter().map(around).collect())
    }

    /// How far a turned piece reaches from its middle: to the left, up, to the right and down.
    pub fn reach(&self, size: Size, turn: u16) -> [f64; 4] {
        let Some(corners) = self.corners(size) else {
            let radius = f64::from(size.width) / 2.0;
            return [radius; 4];
        };
        corners.into_iter().fold([0.0; 4], |reach, corner| {
            let (x, y) = turned(corner, turn);
            [
                reach[0].max(-x),
                reach[1].max(-y),
                reach[2].max(x),
                reach[3].max(y),
            ]
        })
    }

    /// How far a point is from a piece, both around its middle before it is turned. Nothing is
    /// inside of it.
    pub fn distance(&self, size: Size, (x, y): (f64, f64)) -> f64 {
        let Some(corners) = self.corners(size) else {
            return (x.hypot(y) - f64::from(size.width) / 2.0).max(0.0);
        };
        let after = corners.iter().cycle().skip(1);
        let mut inside = false;
        let mut nearest = f64::INFINITY;
        for (&(ax, ay), &(bx, by)) in corners.iter().zip(after) {
            if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                inside = !inside;
            }
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let along = match length > 0.0 {
                true => (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0),
                false => 0.0,
            };
            nearest = nearest.min((x - ax - along * dx).hypot(y - ay - along * dy));
        }
        if inside { 0.0 } else { nearest }
    }
}

/// Turns a point around the middle, by degrees in the direction of a clock.
pub fn turned((x, y): (f64, f64), turn: u16) -> (f64, f64) {
    let (sin, cos) = f64::from(turn).to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size {
        width: 6 * INCH,
        depth: 4 * INCH,
        height: 3 * INCH,
    };

    fn check(shape: Shape, size: Option<Size>) -> Result<TerrainContent, &'static str> {
        let content = TerrainContent {
            origin: " A box ".into(),
            count: 2,
            shape,
            size,
            is_measured: true,
        };
        let edit = TerrainEdit {
            name: " Bunker ".into(),
            content,
            revision: 0,
        };
        edit.checked().map(|edit| {
            assert_eq!(edit.name, "Bunker");
            edit.content
        })
    }

    fn outline(corners: &[(Length, Length)]) -> Shape {
        let corners = corners.iter().map(|&(x, y)| Point { x, y }).collect();
        Shape::Outline { corners }
    }

    #[test]
    fn a_piece_can_be_listed_before_it_is_measured() {
        let content = check(Shape::Rectangle, None).unwrap();
        assert_eq!(content.origin, "A box");
        assert!(!content.is_measured);
    }

    #[test]
    fn a_size_has_to_make_sense() {
        assert!(check(Shape::Rectangle, Some(SIZE)).is_ok());
        assert!(check(Shape::LShape { wall: 100 }, Some(SIZE)).is_ok());
        for (shape, size) in [
            (Shape::Rectangle, Size { width: 0, ..SIZE }),
            (
                Shape::Rectangle,
                Size {
                    depth: LONGEST_SIDE + 1,
                    ..SIZE
                },
            ),
            (Shape::Rectangle, Size { height: -1, ..SIZE }),
            (Shape::LShape { wall: 0 }, SIZE),
            (Shape::LShape { wall: 400 }, SIZE),
        ] {
            assert!(
                check(shape.clone(), Some(size)).is_err(),
                "{shape:?} {size:?}"
            );
        }
        let round = check(Shape::Circle, Some(SIZE)).unwrap().size.unwrap();
        assert_eq!(round.depth, round.width);
    }

    #[test]
    fn an_outline_has_the_size_of_its_corners() {
        let content = check(outline(&[(100, 200), (500, 200), (100, 500)]), Some(SIZE)).unwrap();
        assert_eq!(content.shape, outline(&[(0, 0), (400, 0), (0, 300)]));
        let size = content.size.unwrap();
        assert_eq!((size.width, size.depth, size.height), (400, 300, 300));
        assert!(check(outline(&[(0, 0), (100, 100)]), None).is_err());
        assert!(check(outline(&[(0, 0), (100, 100), (200, 200)]), None).is_err());
        assert!(check(outline(&[(0, 0), (Length::MIN, 0), (0, 100)]), None).is_err());
        assert!(check(outline(&[(0, 0); MOST_CORNERS + 1]), None).is_err());
    }

    #[test]
    fn a_turned_piece_reaches_as_far_as_its_corners() {
        let reach = |shape: &Shape, turn| shape.reach(SIZE, turn).map(|side| side.round() as i32);
        assert_eq!(reach(&Shape::Rectangle, 0), [300, 200, 300, 200]);
        assert_eq!(reach(&Shape::Rectangle, 90), [200, 300, 200, 300]);
        assert_eq!(reach(&Shape::Circle, 45), [300; 4]);
        // A quarter turn puts the right side at the bottom.
        let (x, y) = turned((1.0, 0.0), 90);
        assert!(x.abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_point_is_as_far_as_the_nearest_side() {
        let wall = Shape::LShape { wall: 100 };
        // In the wall at the left, and in the empty corner.
        assert_eq!(wall.distance(SIZE, (-250.0, 0.0)), 0.0);
        assert_eq!(wall.distance(SIZE, (0.0, 0.0)), 100.0);
        assert_eq!(Shape::Rectangle.distance(SIZE, (0.0, 0.0)), 0.0);
        assert_eq!(Shape::Rectangle.distance(SIZE, (310.0, 0.0)), 10.0);
        assert_eq!(Shape::Circle.distance(SIZE, (0.0, 320.0)), 20.0);
    }
}
