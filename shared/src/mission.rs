//! Missions for the tabletop: the board with its terrain, and what the players agree on.
//!
//! A mission has no rules that Mimir applies. Players write them in their own words.

use crate::team::{checked_line, checked_name};
use crate::terrain::{INCH, Length, Shape, Size, Terrain};
use crate::{ChangeAction, Point};
use serde::{Deserialize, Serialize};

/// A mission that every player can see, change and play in every campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mission {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::as_json")]
    pub content: MissionContent,
    /// Counts the changes, so that nobody saves over a change that they have not seen.
    pub revision: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A mission as it was when a game was played with it, with the pieces on its board. It changes with
/// neither the missions nor the terrain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayedMission {
    pub mission: Mission,
    pub terrain: Vec<Terrain>,
}

impl PlayedMission {
    /// Keeps a mission with only the terrain that it uses.
    pub fn new(mission: Mission, mut terrain: Vec<Terrain>) -> Self {
        terrain.retain(|one| mission.content.layout.uses(&one.id) > 0);
        Self { mission, terrain }
    }
}

/// A mission in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionSummary {
    pub id: String,
    pub name: String,
    pub kind: Option<MissionKind>,
    /// How many pieces of terrain are on its board.
    pub pieces: u32,
}

/// What a player says about a mission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionEdit {
    pub name: String,
    pub content: MissionContent,
    /// The one that the player changed, or 0 for a new mission.
    #[serde(default)]
    pub revision: u32,
}

/// The mission that a game is played with, or nothing for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionChoice {
    pub mission_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionContent {
    #[serde(default)]
    pub kind: Option<MissionKind>,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub terms: Terms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionKind {
    Assassination,
    Sabotage,
    Rescue,
    Extraction,
    Defence,
    BoardingAction,
    BossFight,
}

impl MissionKind {
    pub const ALL: [Self; 7] = [
        Self::Assassination,
        Self::Sabotage,
        Self::Rescue,
        Self::Extraction,
        Self::Defence,
        Self::BoardingAction,
        Self::BossFight,
    ];
}

/// What the players agree on, in their own words. Everything can stay empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terms {
    pub killzone: String,
    pub turns: Option<u8>,
    pub briefing: String,
    pub scoring: String,
    /// One on each line, and the event cards too.
    pub twists: String,
    pub events: String,
    pub consequences: String,
}

/// The board and what is on it. Everything is placed by its middle, from the upper left corner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub width: Length,
    pub depth: Length,
    pub pieces: Vec<Placed>,
    pub zones: Vec<Zone>,
    pub objectives: Vec<Point>,
}

impl Default for Layout {
    /// An empty board of the usual size.
    fn default() -> Self {
        Self {
            width: 30 * INCH,
            depth: 22 * INCH,
            pieces: Vec::new(),
            zones: Vec::new(),
            objectives: Vec::new(),
        }
    }
}

/// A piece of terrain on the board. Its shape and size come from the list of terrain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub terrain_id: String,
    pub x: Length,
    pub y: Length,
    /// By how many degrees it is turned in the direction of a clock.
    #[serde(default)]
    pub turn: u16,
}

/// Where a side starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub side: ZoneSide,
    pub x: Length,
    pub y: Length,
    pub width: Length,
    pub depth: Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneSide {
    A,
    B,
}

/// How many letters a longer text of a mission can have.
pub const LONGEST_TERM: usize = 2000;
pub const MOST_TURNS: u8 = 20;
pub const SMALLEST_BOARD: Length = 6 * INCH;
pub const LARGEST_BOARD: Length = 72 * INCH;
pub const MOST_PLACED: usize = 100;
pub const MOST_ZONES: usize = 8;
pub const MOST_OBJECTIVES: usize = 12;

impl MissionEdit {
    /// The edit in the form in which it is kept, or what is wrong with it, for the player to read.
    /// Whether the group has the pieces is for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        let MissionContent {
            kind,
            layout,
            terms,
        } = self.content;
        layout.check()?;
        let content = MissionContent {
            kind,
            layout,
            terms: terms.checked()?,
        };
        Ok(Self {
            name: checked_name(&self.name)?,
            content,
            ..self
        })
    }
}

impl Terms {
    fn checked(self) -> Result<Self, &'static str> {
        if self
            .turns
            .is_some_and(|turns| turns == 0 || turns > MOST_TURNS)
        {
            return Err("A mission can have 1 to 20 turns.");
        }
        let text = |text: String| match text.trim() {
            text if text.chars().count() > LONGEST_TERM => {
                Err("Each text of a mission can have at most 2000 letters.")
            }
            text => Ok(text.to_owned()),
        };
        Ok(Self {
            killzone: checked_line(&self.killzone)?,
            turns: self.turns,
            briefing: text(self.briefing)?,
            scoring: text(self.scoring)?,
            twists: text(self.twists)?,
            events: text(self.events)?,
            consequences: text(self.consequences)?,
        })
    }
}

impl Layout {
    fn check(&self) -> Result<(), &'static str> {
        let side = SMALLEST_BOARD..=LARGEST_BOARD;
        if !side.contains(&self.width) || !side.contains(&self.depth) {
            return Err("A board can have sides of 6 to 72 inches.");
        }
        if self.pieces.len() > MOST_PLACED
            || self.zones.len() > MOST_ZONES
            || self.objectives.len() > MOST_OBJECTIVES
        {
            return Err("A board has room for 100 pieces, 8 zones and 12 objectives.");
        }
        let on_board = |x, y| (0..=self.width).contains(&x) && (0..=self.depth).contains(&y);
        let fits = self.pieces.iter().all(|one| on_board(one.x, one.y))
            && self.objectives.iter().all(|one| on_board(one.x, one.y))
            && self.zones.iter().all(|one| {
                on_board(one.x, one.y)
                    && (1..=self.width).contains(&one.width)
                    && (1..=self.depth).contains(&one.depth)
            });
        match fits && self.pieces.iter().all(|one| one.turn < 360) {
            true => Ok(()),
            false => Err("Something is not on the board."),
        }
    }

    /// How many of a piece are on the board.
    pub fn uses(&self, terrain_id: &str) -> usize {
        let pieces = self.pieces.iter();
        pieces.filter(|one| one.terrain_id == terrain_id).count()
    }

    /// The terrain on the board and how many of each, in the order of the list.
    pub fn needs<'a>(&self, terrain: &'a [Terrain]) -> Vec<(&'a Terrain, usize)> {
        let all = terrain.iter().map(|one| (one, self.uses(&one.id)));
        all.filter(|(_, uses)| *uses > 0).collect()
    }

    /// The nearest place to `x` and `y` where all of a piece is on the board. If it is too large
    /// for that, its middle is.
    pub fn keep_on(&self, x: f64, y: f64, reach: [f64; 4]) -> (Length, Length) {
        let keep = |at: f64, before: f64, after: f64, side: Length| {
            let side = f64::from(side);
            let (first, last) = (before.ceil(), (side - after).floor());
            match first <= last {
                true => at.clamp(first, last),
                false => side / 2.0,
            }
        };
        (
            keep(x, reach[0], reach[2], self.width).round() as Length,
            keep(y, reach[1], reach[3], self.depth).round() as Length,
        )
    }

    /// A place for a new piece, as near to the middle as there is room.
    pub fn free_place(&self, reach: [f64; 4], terrain: &[Terrain]) -> (Length, Length) {
        let taken: Vec<[f64; 4]> = self
            .pieces
            .iter()
            .filter_map(|piece| {
                let known = terrain.iter().find(|one| one.id == piece.terrain_id)?;
                let [left, up, right, down] = known.reach(piece.turn)?;
                let (x, y) = (f64::from(piece.x), f64::from(piece.y));
                Some([x - left, y - up, x + right, y + down])
            })
            .collect();
        let is_free = |(x, y): (Length, Length)| {
            let (x, y) = (f64::from(x), f64::from(y));
            taken.iter().all(|[left, up, right, down]| {
                x + reach[2] <= *left
                    || x - reach[0] >= *right
                    || y + reach[3] <= *up
                    || y - reach[1] >= *down
            })
        };
        let middle = (self.width / 2, self.depth / 2);
        let mut places = Vec::new();
        for x in (0..=self.width).step_by(INCH as usize) {
            for y in (0..=self.depth).step_by(INCH as usize) {
                places.push(self.keep_on(f64::from(x), f64::from(y), reach));
            }
        }
        places.sort_by_key(|(x, y)| (x - middle.0).pow(2) + (y - middle.1).pow(2));
        let middle = self.keep_on(f64::from(middle.0), f64::from(middle.1), reach);
        let mut all = [middle].into_iter().chain(places);
        all.find(|place| is_free(*place)).unwrap_or(middle)
    }

    /// Brings everything back that would not be on the board, such as after the board became
    /// smaller.
    pub fn tidy(&mut self, terrain: &[Terrain]) {
        let board = Self {
            pieces: Vec::new(),
            zones: Vec::new(),
            objectives: Vec::new(),
            ..*self
        };
        for piece in &mut self.pieces {
            let known = terrain.iter().find(|one| one.id == piece.terrain_id);
            let reach = known.and_then(|one| one.reach(piece.turn));
            let (x, y) = (f64::from(piece.x), f64::from(piece.y));
            (piece.x, piece.y) = board.keep_on(x, y, reach.unwrap_or_default());
        }
        for zone in &mut self.zones {
            zone.width = zone.width.clamp(INCH, board.width);
            zone.depth = zone.depth.clamp(INCH, board.depth);
            let (x, y) = (f64::from(zone.x), f64::from(zone.y));
            (zone.x, zone.y) = board.keep_on(x, y, zone.reach());
        }
        for one in &mut self.objectives {
            let (x, y) = (f64::from(one.x), f64::from(one.y));
            (one.x, one.y) = board.keep_on(x, y, [0.0; 4]);
        }
    }
}

impl Zone {
    /// How far it reaches from its middle.
    pub fn reach(&self) -> [f64; 4] {
        let (x, y) = (f64::from(self.width) / 2.0, f64::from(self.depth) / 2.0);
        [x, y, x, y]
    }

    /// How far a point on the board is from it.
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        let size = Size {
            width: self.width,
            depth: self.depth,
            height: 0,
        };
        Shape::Rectangle.distance(size, (x - f64::from(self.x), y - f64::from(self.y)))
    }
}

impl Terrain {
    /// How far it reaches from its middle once it is turned, or nothing if nobody knows its size.
    pub fn reach(&self, turn: u16) -> Option<[f64; 4]> {
        Some(self.content.shape.reach(self.content.size?, turn))
    }
}

/// A change of the terrain or of the missions, which belong to no campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryChange {
    pub id: String,
    pub player: String,
    pub made_at: i64,
    pub name: String,
    pub action: ChangeAction,
    pub is_undo: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TerrainContent;

    fn edit(layout: Layout, terms: Terms) -> MissionEdit {
        MissionEdit {
            name: " The last lamp ".into(),
            content: MissionContent {
                kind: Some(MissionKind::Rescue),
                layout,
                terms,
            },
            revision: 0,
        }
    }

    fn piece(id: &str, x: Length, y: Length) -> Placed {
        Placed {
            terrain_id: id.into(),
            x,
            y,
            turn: 0,
        }
    }

    fn terrain(id: &str) -> Terrain {
        Terrain {
            id: id.into(),
            name: id.into(),
            content: TerrainContent {
                origin: String::new(),
                count: 1,
                shape: Shape::Rectangle,
                size: Some(Size {
                    width: 600,
                    depth: 200,
                    height: 100,
                }),
                is_measured: false,
            },
            revision: 1,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn an_empty_mission_only_needs_a_name() {
        let done = edit(Layout::default(), Terms::default()).checked().unwrap();
        assert_eq!(done.name, "The last lamp");
        let nameless = MissionEdit {
            name: " ".into(),
            ..edit(Layout::default(), Terms::default())
        };
        assert!(nameless.checked().is_err());
        // What later versions add can be missing.
        let empty: MissionContent = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, MissionContent::default());
    }

    #[test]
    fn a_mission_has_to_make_sense() {
        let board = Layout::default;
        let zone = Zone {
            side: ZoneSide::A,
            x: 100,
            y: 100,
            width: 200,
            depth: 0,
        };
        let turned = Placed {
            turn: 360,
            ..piece("a", 0, 0)
        };
        for layout in [
            Layout {
                width: 100,
                ..board()
            },
            Layout {
                pieces: vec![piece("a", -1, 0)],
                ..board()
            },
            Layout {
                pieces: vec![turned],
                ..board()
            },
            Layout {
                pieces: vec![piece("a", 0, 0); MOST_PLACED + 1],
                ..board()
            },
            Layout {
                zones: vec![zone],
                ..board()
            },
            Layout {
                objectives: vec![Point { x: 0, y: 2201 }],
                ..board()
            },
        ] {
            let result = edit(layout.clone(), Terms::default()).checked();
            assert!(result.is_err(), "{layout:?}");
        }
        for turns in [0, MOST_TURNS + 1] {
            let terms = Terms {
                turns: Some(turns),
                ..Terms::default()
            };
            assert!(edit(board(), terms).checked().is_err());
        }
        let long = Terms {
            scoring: "x".repeat(LONGEST_TERM + 1),
            ..Terms::default()
        };
        assert!(edit(board(), long).checked().is_err());
    }

    #[test]
    fn a_mission_counts_the_pieces_it_needs() {
        let layout = Layout {
            pieces: vec![piece("b", 0, 0), piece("a", 0, 0), piece("b", 0, 0)],
            ..Layout::default()
        };
        let all = [terrain("a"), terrain("b"), terrain("c")];
        let needs = layout.needs(&all);
        let needs: Vec<_> = needs.iter().map(|(one, uses)| (&*one.id, *uses)).collect();
        assert_eq!(needs, [("a", 1), ("b", 2)]);
    }

    #[test]
    fn a_new_piece_goes_where_there_is_room() {
        let all = [terrain("a")];
        let reach = all[0].reach(0).unwrap();
        let mut layout = Layout::default();
        assert_eq!(layout.free_place(reach, &all), (1500, 1100));
        // The board has room for 5 next to each other, 11 times.
        for _ in 0..55 {
            let (x, y) = layout.free_place(reach, &all);
            layout.pieces.push(piece("a", x, y));
        }
        let mut places: Vec<_> = layout.pieces.iter().map(|one| (one.x, one.y)).collect();
        places.sort();
        places.dedup();
        assert!(places.len() > 30);
        let full = Layout {
            width: 600,
            ..layout
        };
        assert_eq!(full.free_place(reach, &all).0, 300);
    }

    #[test]
    fn pieces_stay_on_the_board() {
        let mut layout = Layout {
            pieces: vec![
                piece("a", 0, 0),
                Placed {
                    turn: 90,
                    ..piece("a", 3000, 2200)
                },
            ],
            objectives: vec![Point { x: 2900, y: 100 }],
            zones: vec![Zone {
                side: ZoneSide::B,
                x: 2800,
                y: 1100,
                width: 400,
                depth: 2200,
            }],
            ..Layout::default()
        };
        layout.tidy(&[terrain("a")]);
        let at = |one: &Placed| (one.x, one.y);
        assert_eq!(at(&layout.pieces[0]), (300, 100));
        assert_eq!(at(&layout.pieces[1]), (2900, 1900));
        assert_eq!((layout.zones[0].x, layout.zones[0].y), (2800, 1100));

        (layout.width, layout.depth) = (1000, 1000);
        layout.tidy(&[terrain("a")]);
        assert_eq!(at(&layout.pieces[1]).1, 700);
        assert_eq!(layout.objectives[0], Point { x: 1000, y: 100 });
        assert_eq!((layout.zones[0].x, layout.zones[0].depth), (800, 1000));
        assert!(layout.check().is_ok());
    }
}
