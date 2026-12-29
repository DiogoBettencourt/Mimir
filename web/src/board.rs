//! The killzone board seen from above: drawing it, and building it with a finger, a mouse or the
//! keyboard.

use crate::api::{self, Library, Problem};
use crate::components::Sending;
use crate::missions::{Way, warning};
use leptos::ev::{KeyboardEvent, PointerEvent, TouchEvent};
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use serde::{Deserialize, Serialize};
use shared::{
    ErrorCode, INCH, LARGEST_BOARD, Layout, Length, MOST_OBJECTIVES, MOST_PLACED, MOST_ZONES,
    Mission, MissionEdit, Placed, Point, SMALLEST_BOARD, Shape, Size, Terrain, TerrainContent,
    Zone, ZoneSide, turned,
};

/// Everything snaps to a quarter of an inch, and turns by this many degrees with the handle.
const STEP: Length = INCH / 4;
const TURN: u16 = 15;
/// How far the drawing of an objective reaches from its middle.
const OBJECTIVE: f64 = 75.0;
/// How far around something a finger still means it, in CSS pixels.
const FINGER: f64 = 20.0;

/// The number that someone typed, also with a comma.
pub fn parse(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    number.is_finite().then_some(number)
}

/// Inches as a length.
pub fn along(inches: f64) -> Length {
    (inches * f64::from(INCH)).round() as Length
}

/// A length in inches, such as `4.5`.
pub fn inches(length: Length) -> String {
    (f64::from(length) / f64::from(INCH)).to_string()
}

fn snap(at: f64) -> f64 {
    (at / f64::from(STEP)).round() * f64::from(STEP)
}

/// The corners of a shape as an SVG has them.
fn corners(shape: &Shape, size: Size) -> Option<String> {
    let corners = shape.corners(size)?.into_iter();
    Some(
        corners
            .map(|(x, y)| format!("{x},{y}"))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// A small drawing of a piece, which only decorates its name.
#[component]
pub fn Piece(content: TerrainContent) -> impl IntoView {
    let drawing = content.size.map(|size| {
        // Small pieces look small next to large ones, but not too small to see.
        let side = f64::from(size.width.max(size.depth).max(4 * INCH)) * 1.1;
        let view = format!("{0} {0} {side} {side}", -side / 2.0);
        (view, outline(&content, size))
    });
    match drawing {
        Some((view, shape)) => {
            view! { <svg class="mini" viewBox=view aria-hidden="true">{shape}</svg> }.into_any()
        }
        None => view! { <span class="mini" aria-hidden="true">"?"</span> }.into_any(),
    }
}

fn outline(content: &TerrainContent, size: Size) -> AnyView {
    let guessed = !content.is_measured;
    match corners(&content.shape, size) {
        Some(points) => {
            view! { <polygon class="piece" class:guessed=guessed points=points /> }.into_any()
        }
        None => {
            let radius = f64::from(size.width) / 2.0;
            view! { <circle class="piece" class:guessed=guessed r=radius /> }.into_any()
        }
    }
}

/// A line at every inch, and a stronger one at every sixth.
#[component]
pub fn Grid() -> impl IntoView {
    view! {
        <defs>
            <pattern id="inch" width="100" height="100" patternUnits="userSpaceOnUse">
                <path d="M100 0H0V100" class="inch" />
            </pattern>
            <pattern id="half-foot" width="600" height="600" patternUnits="userSpaceOnUse">
                <rect width="600" height="600" fill="url(#inch)" />
                <path d="M600 0H0V600" class="half-foot" />
            </pattern>
        </defs>
        <rect width="100%" height="100%" fill="url(#half-foot)" />
    }
}

/// Something on the board, by its place in its list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Zone(usize),
    Objective(usize),
    Piece(usize),
}

pub fn side_name(side: ZoneSide) -> &'static str {
    match side {
        ZoneSide::A => "Side A starts here",
        ZoneSide::B => "Side B starts here",
    }
}

fn find<'a>(terrain: &'a [Terrain], id: &str) -> Option<&'a Terrain> {
    terrain.iter().find(|one| one.id == id)
}

/// Where something is, as a style for what lies on top of the drawing.
fn at(layout: &Layout, x: Length, y: Length) -> (String, String) {
    let part = |at: Length, side: Length| format!("{}%", f64::from(at) / f64::from(side) * 100.0);
    (part(x, layout.width), part(y, layout.depth))
}

/// The board with everything on it. With `chosen`, players can reach each thing with the keyboard.
#[component]
fn Drawing(
    #[prop(into)] layout: Signal<Layout>,
    terrain: StoredValue<Vec<Terrain>>,
    #[prop(optional)] chosen: Option<RwSignal<Option<Item>>>,
) -> impl IntoView {
    let choose = move |item: Item| {
        move |_| {
            if let Some(chosen) = chosen {
                chosen.set(Some(item));
            }
        }
    };
    let index = chosen.map(|_| "0");
    let role = if chosen.is_some() { "button" } else { "img" };
    let is = move |item: Item| chosen.is_some_and(|chosen| chosen.get() == Some(item));
    let things = move || {
        layout.with(|layout| {
            let from = |x: Length, y: Length| format!("{}″ from the left, {}″ from the top", inches(x), inches(y));
            let zones = layout.zones.iter().enumerate().map(|(place, zone)| {
                let item = Item::Zone(place);
                let class = match zone.side {
                    ZoneSide::A => "zone one",
                    ZoneSide::B => "zone other",
                };
                let (x, y) = (zone.x - zone.width / 2, zone.y - zone.depth / 2);
                let label = format!("{}, {}", side_name(zone.side), from(zone.x, zone.y));
                view! {
                    <g class=class class:chosen=move || is(item) tabindex=index role=role aria-label=label on:focus=choose(item)>
                        <rect x=x y=y width=zone.width height=zone.depth />
                    </g>
                }
            });
            let zones = zones.collect_view();
            let pieces = layout.pieces.iter().enumerate().map(|(place, piece)| {
                let item = Item::Piece(place);
                terrain.with_value(|terrain| {
                    let one = find(terrain, &piece.terrain_id);
                    let shape = one.and_then(|one| Some(outline(&one.content, one.content.size?)));
                    let name = one.map(|one| one.name.clone()).unwrap_or_default();
                    let label = format!("{name}, {}, turned by {}°", from(piece.x, piece.y), piece.turn);
                    let to = format!("translate({} {}) rotate({})", piece.x, piece.y, piece.turn);
                    view! {
                        <g transform=to class:chosen=move || is(item) tabindex=index role=role aria-label=label on:focus=choose(item)>
                            {shape}
                        </g>
                    }
                })
            });
            let pieces = pieces.collect_view();
            let objectives = layout.objectives.iter().enumerate().map(|(place, one)| {
                let item = Item::Objective(place);
                let label = format!("Objective {}, {}", place + 1, from(one.x, one.y));
                view! {
                    <g class="objective" class:chosen=move || is(item) tabindex=index role=role aria-label=label on:focus=choose(item)>
                        <circle cx=one.x cy=one.y r=OBJECTIVE />
                    </g>
                }
            });
            view! { {zones}{pieces}{objectives.collect_view()} }
        })
    };
    // Words on top, so that they have the same size on every screen.
    let names = move || {
        layout.with(|layout| {
            let zones = layout.zones.iter().map(|zone| {
                let (left, top) = at(layout, zone.x, zone.y);
                // Along the longer side, where there is more room.
                let upright = zone.depth > zone.width;
                view! { <span class="of-zone" class:upright=upright style:left=left style:top=top>{side_name(zone.side)}</span> }
            });
            let zones = zones.collect_view();
            let pieces = layout.pieces.iter().map(|piece| {
                let name = terrain.with_value(|all| find(all, &piece.terrain_id).map(|one| one.name.clone()));
                let (left, top) = at(layout, piece.x, piece.y);
                view! { <span style:left=left style:top=top>{name}</span> }
            });
            let pieces = pieces.collect_view();
            let objectives = layout.objectives.iter().enumerate().map(|(place, one)| {
                let (left, top) = at(layout, one.x, one.y);
                view! { <b style:left=left style:top=top>{place + 1}</b> }
            });
            view! { {zones}{pieces}{objectives.collect_view()} }
        })
    };
    let size = move || layout.with(|one| format!("0 0 {} {}", one.width, one.depth));
    let label = move || {
        layout.with(|one| {
            format!(
                "The board, {} by {} inches",
                inches(one.width),
                inches(one.depth)
            )
        })
    };
    view! {
        <svg viewBox=size role="group" aria-label=label><Grid />{things}</svg>
        <div class="board-names" aria-hidden="true">{names}</div>
    }
}

/// The board to look at, such as while players set up the table.
#[component]
pub fn Board(layout: Layout, terrain: StoredValue<Vec<Terrain>>) -> impl IntoView {
    let shape = format!("{} / {}", layout.width, layout.depth);
    view! { <div class="board" style:aspect-ratio=shape><Drawing layout=Signal::stored(layout) terrain /></div> }
}

/// What a finger or the mouse holds.
#[derive(Clone, PartialEq)]
enum Grab {
    /// How far the middle is from where it was grabbed.
    Move(Item, f64, f64),
    /// Turns a piece. The handle can be at its lower side.
    Turn(usize, bool),
    /// The lower right corner of a zone.
    Stretch(usize),
    /// A piece from the list, which is not on the board yet.
    New(String),
}

/// What was changed on this device and is not on the server yet.
#[derive(Serialize, Deserialize)]
struct Draft {
    revision: u32,
    layout: Layout,
}

fn storage() -> Option<web_sys::Storage> {
    window().session_storage().ok()?
}

fn draft_name(id: &str) -> String {
    format!("mimir-board-{id}")
}

fn draft(mission: &Mission) -> Option<Layout> {
    let text = storage()?.get_item(&draft_name(&mission.id)).ok()??;
    let draft: Draft = serde_json::from_str(&text).ok()?;
    let is_new = draft.revision == mission.revision && draft.layout != mission.content.layout;
    is_new.then_some(draft.layout)
}

fn keep_draft(mission: &Mission, layout: &Layout) {
    let draft = Draft {
        revision: mission.revision,
        layout: layout.clone(),
    };
    // Without it, only leaving the page before saving loses something.
    if let (Some(storage), Ok(text)) = (storage(), serde_json::to_string(&draft)) {
        let _ = storage.set_item(&draft_name(&mission.id), &text);
    }
}

fn forget_draft(id: &str) {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(&draft_name(id));
    }
}

/// Everything that happens to a board while someone builds it.
#[derive(Clone, Copy)]
struct Builder {
    mission: StoredValue<Mission>,
    terrain: StoredValue<Vec<Terrain>>,
    layout: RwSignal<Layout>,
    /// How it was before each change, the latest last.
    before: RwSignal<Vec<Layout>>,
    chosen: RwSignal<Option<Item>>,
    /// What is held, and how the board was when it was grabbed.
    held: RwSignal<Option<(Grab, Layout)>>,
    frame: NodeRef<html::Div>,
}

impl Builder {
    /// Changes the board in one step, which can be undone.
    fn change(self, change: impl FnOnce(&mut Layout)) {
        let before = self.layout.get_untracked();
        self.layout.update(change);
        self.done(before);
    }

    fn done(self, before: Layout) {
        if self.layout.with_untracked(|now| now == &before) {
            return;
        }
        self.before.update(|all| all.push(before));
        self.keep();
    }

    fn keep(self) {
        self.mission
            .with_value(|mission| self.layout.with_untracked(|now| keep_draft(mission, now)));
    }

    fn undo(self) {
        if let Some(before) = self.before.try_update(Vec::pop).flatten() {
            self.chosen.set(None);
            self.layout.set(before);
            self.keep();
        }
    }

    /// Where on the board something on the screen is, and how long a CSS pixel is there.
    fn on_board(self, x: i32, y: i32) -> Option<(f64, f64, f64)> {
        let frame = self.frame.get_untracked()?.get_bounding_client_rect();
        let scale = self.layout.with_untracked(|one| f64::from(one.width)) / frame.width();
        let (x, y) = (f64::from(x) - frame.left(), f64::from(y) - frame.top());
        Some((x * scale, y * scale, scale))
    }

    /// What a finger at this place means: what is right there, or else what is nearest.
    fn under(self, x: f64, y: f64, scale: f64) -> Option<Item> {
        let chosen = self.chosen.get_untracked();
        self.layout.with_untracked(|layout| {
            let objectives = layout.objectives.iter().enumerate().map(|(index, one)| {
                let away = (x - f64::from(one.x)).hypot(y - f64::from(one.y));
                (Item::Objective(index), (away - OBJECTIVE).max(0.0))
            });
            let pieces = layout.pieces.iter().enumerate().rev();
            let pieces = pieces.filter_map(|(index, one)| {
                let away = self.terrain.with_value(|all| {
                    let content = &find(all, &one.terrain_id)?.content;
                    let from = (x - f64::from(one.x), y - f64::from(one.y));
                    let from = turned(from, (360 - one.turn) % 360);
                    Some(content.shape.distance(content.size?, from))
                });
                Some((Item::Piece(index), away?))
            });
            let near = objectives.chain(pieces);
            let near = near.filter(|(_, away)| *away <= FINGER * scale);
            // What is chosen wins where two are equally near, so that it can be moved away.
            let nearest = near.min_by(|(one, a), (other, b)| {
                let first = |item: &Item| Some(*item) != chosen;
                a.total_cmp(b).then(first(one).cmp(&first(other)))
            });
            // Zones are large and lie under everything else.
            let zones = layout.zones.iter().enumerate().rev();
            let mut zones = zones.filter(|(_, zone)| zone.distance(x, y) == 0.0);
            nearest
                .map(|(item, _)| item)
                .or_else(|| zones.next().map(|(index, _)| Item::Zone(index)))
        })
    }

    fn middle(self, item: Item) -> Option<(Length, Length)> {
        self.layout.with_untracked(|layout| match item {
            Item::Piece(index) => layout.pieces.get(index).map(|one| (one.x, one.y)),
            Item::Zone(index) => layout.zones.get(index).map(|one| (one.x, one.y)),
            Item::Objective(index) => layout.objectives.get(index).map(|one| (one.x, one.y)),
        })
    }

    fn reach(self, terrain_id: &str, turn: u16) -> [f64; 4] {
        self.terrain
            .with_value(|all| find(all, terrain_id)?.reach(turn))
            .unwrap_or_default()
    }

    /// Moves something as near to a place as the board allows.
    fn put(self, item: Item, x: f64, y: f64) {
        let now = self.layout.get_untracked();
        let reach = match item {
            Item::Piece(index) => match now.pieces.get(index) {
                Some(one) => self.reach(&one.terrain_id, one.turn),
                None => return,
            },
            Item::Zone(index) => now.zones.get(index).map(Zone::reach).unwrap_or_default(),
            Item::Objective(_) => [0.0; 4],
        };
        let to = now.keep_on(snap(x), snap(y), reach);
        if self.middle(item) == Some(to) {
            return;
        }
        self.layout.update(|layout| {
            let place = match item {
                Item::Piece(index) => layout
                    .pieces
                    .get_mut(index)
                    .map(|one| (&mut one.x, &mut one.y)),
                Item::Zone(index) => layout
                    .zones
                    .get_mut(index)
                    .map(|one| (&mut one.x, &mut one.y)),
                Item::Objective(index) => layout
                    .objectives
                    .get_mut(index)
                    .map(|one| (&mut one.x, &mut one.y)),
            };
            if let Some((x, y)) = place {
                (*x, *y) = to;
            }
        });
    }

    /// Turns a piece to an angle, and keeps it on the board.
    fn turn_to(self, index: usize, turn: u16) {
        let old = self
            .layout
            .with_untracked(|layout| layout.pieces.get(index).map(|one| one.turn));
        if old.is_none_or(|old| old == turn) {
            return;
        }
        self.layout
            .update(|layout| layout.pieces[index].turn = turn);
        if let Some((x, y)) = self.middle(Item::Piece(index)) {
            let one = self.layout.with_untracked(|now| now.pieces[index].clone());
            let reach = self.reach(&one.terrain_id, turn);
            let to = self
                .layout
                .with_untracked(|now| now.keep_on(x.into(), y.into(), reach));
            if to != (x, y) {
                self.layout
                    .update(|layout| (layout.pieces[index].x, layout.pieces[index].y) = to);
            }
        }
    }

    fn turn_by(self, index: usize, turn: u16) {
        let before = self.layout.get_untracked();
        if let Some(one) = before.pieces.get(index) {
            self.turn_to(index, (one.turn + turn) % 360);
            self.done(before);
        }
    }

    /// Puts a piece on the board, where there is room or where the mouse is.
    fn add(self, terrain_id: String, place: Option<(f64, f64)>, turn: u16) -> Option<usize> {
        let now = self.layout.get_untracked();
        if now.pieces.len() >= MOST_PLACED {
            return None;
        }
        let reach = self.reach(&terrain_id, turn);
        let (x, y) = match place {
            Some((x, y)) => now.keep_on(snap(x), snap(y), reach),
            None => self.terrain.with_value(|all| now.free_place(reach, all)),
        };
        self.layout.update(|layout| {
            layout.pieces.push(Placed {
                terrain_id,
                x,
                y,
                turn,
            });
        });
        self.chosen.set(Some(Item::Piece(now.pieces.len())));
        Some(now.pieces.len())
    }

    fn remove(self, item: Item) {
        self.chosen.set(None);
        self.change(|layout| match item {
            Item::Piece(index) => drop(layout.pieces.remove(index)),
            Item::Zone(index) => drop(layout.zones.remove(index)),
            Item::Objective(index) => drop(layout.objectives.remove(index)),
        });
    }

    fn grab(self, grab: Grab) {
        self.held.set(Some((grab, self.layout.get_untracked())));
    }

    fn drag(self, event: &PointerEvent) {
        let Some((grab, before)) = self.held.get_untracked() else {
            return;
        };
        let Some((x, y, _)) = self.on_board(event.client_x(), event.client_y()) else {
            return;
        };
        match grab {
            Grab::Move(item, dx, dy) => self.put(item, x + dx, y + dy),
            Grab::Turn(index, is_below) => {
                let Some((middle_x, middle_y)) = self.middle(Item::Piece(index)) else {
                    return;
                };
                let (dx, dy) = (x - f64::from(middle_x), y - f64::from(middle_y));
                let up = if is_below { 180.0 } else { 0.0 };
                let angle = (dx.atan2(-dy).to_degrees() + up).rem_euclid(360.0);
                let step = f64::from(TURN);
                self.turn_to(index, ((angle / step).round() * step) as u16 % 360);
            }
            Grab::Stretch(index) => {
                let Some(old) = before.zones.get(index) else {
                    return;
                };
                let (left, top) = (old.x - old.width / 2, old.y - old.depth / 2);
                let side = |to: f64, from: Length, board: Length| {
                    (snap(to) as Length - from).clamp(INCH, (board - from).max(INCH))
                };
                let zone = Zone {
                    width: side(x, left, before.width),
                    depth: side(y, top, before.depth),
                    ..*old
                };
                let zone = Zone {
                    x: left + zone.width / 2,
                    y: top + zone.depth / 2,
                    ..zone
                };
                if self
                    .layout
                    .with_untracked(|now| now.zones.get(index) != Some(&zone))
                {
                    self.layout.update(|layout| layout.zones[index] = zone);
                }
            }
            Grab::New(terrain_id) => {
                let (width, depth) = (f64::from(before.width), f64::from(before.depth));
                if (0.0..=width).contains(&x)
                    && (0.0..=depth).contains(&y)
                    && let Some(index) = self.add(terrain_id, Some((x, y)), 0)
                {
                    let grab = Grab::Move(Item::Piece(index), 0.0, 0.0);
                    self.held.set(Some((grab, before)));
                    self.focus();
                }
            }
        }
    }

    /// Lets go of what is held. The browser takes a finger away when it scrolls instead.
    fn release(self, is_done: bool) {
        let Some((_, before)) = self.held.try_update(Option::take).flatten() else {
            return;
        };
        match is_done {
            true => self.done(before),
            false => self.layout.set(before),
        }
    }

    fn press(self, event: &PointerEvent) {
        if !event.is_primary() || event.button() != 0 {
            return;
        }
        let Some((x, y, scale)) = self.on_board(event.client_x(), event.client_y()) else {
            return;
        };
        let item = self.under(x, y, scale);
        self.chosen.set(item);
        if let Some((item, middle)) = item.and_then(|item| Some((item, self.middle(item)?))) {
            let (dx, dy) = (f64::from(middle.0) - x, f64::from(middle.1) - y);
            self.grab(Grab::Move(item, dx, dy));
        }
        event.prevent_default();
        self.focus();
    }

    /// Has the arrow keys go on from what the mouse just did.
    fn focus(self) {
        if let Some(frame) = self.frame.get_untracked() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = frame.focus_with_options(&options);
        }
    }

    fn key(self, event: &KeyboardEvent) {
        let Some(item) = self.chosen.get_untracked() else {
            return;
        };
        let step = f64::from(if event.shift_key() { INCH } else { STEP });
        let (dx, dy) = match event.key().as_str() {
            "ArrowLeft" => (-step, 0.0),
            "ArrowRight" => (step, 0.0),
            "ArrowUp" => (0.0, -step),
            "ArrowDown" => (0.0, step),
            "r" | "R" => {
                if let Item::Piece(index) = item {
                    self.turn_by(index, if event.shift_key() { 360 - TURN } else { TURN });
                }
                return;
            }
            "Delete" | "Backspace" => {
                event.prevent_default();
                return self.remove(item);
            }
            "Escape" => return self.chosen.set(None),
            _ => return,
        };
        event.prevent_default();
        if let Some((x, y)) = self.middle(item) {
            let before = self.layout.get_untracked();
            self.put(item, f64::from(x) + dx, f64::from(y) + dy);
            self.done(before);
        }
    }
}

/// Saves the board, also if someone changed the name or the texts of the mission meanwhile.
async fn save(mission: Mission, layout: Layout) -> Result<Mission, Problem> {
    let send = async |mission: Mission| {
        let mut content = mission.content;
        content.layout = layout.clone();
        let edit = MissionEdit {
            name: mission.name,
            content,
            revision: mission.revision,
        };
        api::save_in::<Mission>(Library::Missions, Some(&mission.id), &edit).await
    };
    match send(mission.clone()).await {
        Err(Problem::Refused(error)) if error.code == ErrorCode::Conflict => {
            let now = api::mission(&mission.id).await?;
            match now.content.layout == mission.content.layout {
                true => send(now).await,
                false => Err(Problem::Refused(error)),
            }
        }
        sent => sent,
    }
}

/// Builds the board of a mission.
#[component]
pub fn BuildBoard(mission: Mission, terrain: Vec<Terrain>, way: Way) -> impl IntoView {
    let drafted = draft(&mission);
    let has_draft = RwSignal::new(drafted.is_some());
    let mut layout = drafted.unwrap_or_else(|| mission.content.layout.clone());
    // A size in the list may have changed since.
    layout.tidy(&terrain);
    let address = way.mission(&mission.id, "");
    let id = mission.id.clone();
    let builder = Builder {
        mission: StoredValue::new(mission),
        terrain: StoredValue::new(terrain),
        layout: RwSignal::new(layout),
        before: RwSignal::new(Vec::new()),
        chosen: RwSignal::new(None),
        held: RwSignal::new(None),
        frame: NodeRef::new(),
    };
    let Builder {
        layout,
        chosen,
        held,
        ..
    } = builder;

    let drag = window_event_listener(leptos::ev::pointermove, move |event| builder.drag(&event));
    let up = window_event_listener(leptos::ev::pointerup, move |_| builder.release(true));
    let cancel = window_event_listener(leptos::ev::pointercancel, move |_| builder.release(false));
    on_cleanup(move || {
        drag.remove();
        up.remove();
        cancel.remove();
    });
    // A finger on an empty place scrolls the page, and one on a piece moves it.
    let touch = move |event: TouchEvent| {
        if held.with_untracked(Option::is_some) {
            event.prevent_default();
        }
    };

    let form = Sending::default();
    let navigate = use_navigate();
    let send = move |_| {
        let (navigate, address, id) = (navigate.clone(), address.clone(), id.clone());
        let (mission, layout) = (builder.mission.get_value(), layout.get_untracked());
        form.send(save(mission, layout), move |_| {
            forget_draft(&id);
            navigate(&address, Default::default());
        });
    };
    let start_over = move |_| {
        let saved = builder.mission.with_value(|one| one.content.layout.clone());
        builder.change(|layout| *layout = saved);
        chosen.set(None);
        has_draft.set(false);
    };
    let shape = move || layout.with(|one| format!("{} / {}", one.width, one.depth));
    let ratio =
        move || layout.with(|one| (f64::from(one.width) / f64::from(one.depth)).to_string());
    view! {
        <div class="builder">
            <div class="stage" style=("--ratio", ratio)>
                <div class="board building" style:aspect-ratio=shape node_ref=builder.frame tabindex="-1"
                    on:pointerdown=move |event| builder.press(&event) on:touchstart=touch on:keydown=move |event| builder.key(&event)>
                    <Drawing layout terrain=builder.terrain chosen />
                    <Handles builder />
                </div>
                <Tools builder />
            </div>
            <div class="tray">
                {move || has_draft.get().then(|| view! {
                    <p class="hint" role="status">"These are your changes from before, which are not saved yet."</p>
                    <div class="doit"><button type="button" class="quiet" on:click=start_over>"Go back to the saved board"</button></div>
                })}
                <Tray builder way />
            </div>
            <div class="finish">
                {form.problem()}
                <button type="button" class="quiet" on:click=move |_| builder.undo() disabled=move || builder.before.with(Vec::is_empty)>"Undo"</button>
                <button type="button" class="main" on:click=send disabled=form.busy>"Save the board"</button>
            </div>
        </div>
    }
}

/// What turns the chosen piece, or stretches the chosen zone, right on the board.
#[component]
fn Handles(builder: Builder) -> impl IntoView {
    let grab = move |grab: Grab| {
        move |event: PointerEvent| {
            event.stop_propagation();
            event.prevent_default();
            builder.grab(grab.clone());
        }
    };
    move || {
        let item = builder.chosen.get()?;
        builder.layout.with(|layout| match item {
            Item::Piece(index) => {
                let piece = layout.pieces.get(index)?;
                let size = builder
                    .terrain
                    .with_value(|all| find(all, &piece.terrain_id)?.content.size)?;
                // Above the piece, or below it where that would leave the board.
                let out = f64::from(size.depth) / 2.0 + 250.0;
                let leaves = |y: f64| {
                    let (dx, dy) = turned((0.0, y), piece.turn);
                    let (x, y) = (f64::from(piece.x) + dx, f64::from(piece.y) + dy);
                    (-x).max(x - f64::from(layout.width))
                        .max(-y)
                        .max(y - f64::from(layout.depth))
                        .max(0.0)
                };
                // It does not change sides while it is held.
                let is_below = match builder.held.get_untracked() {
                    Some((Grab::Turn(_, is_below), _)) => is_below,
                    _ => leaves(-out) > leaves(out),
                };
                let (left, top) = at(layout, piece.x, piece.y);
                let (width, depth) = at(layout, size.width, size.depth);
                let to = format!("translate(-50%, -50%) rotate({}deg)", piece.turn);
                Some(view! {
                    <div class="around" style:left=left style:top=top style:width=width style:height=depth style:transform=to>
                        <span class="turn" class:below=is_below on:pointerdown=grab(Grab::Turn(index, is_below))></span>
                    </div>
                }.into_any())
            }
            Item::Zone(index) => {
                let zone = layout.zones.get(index)?;
                let (left, top) = at(layout, zone.x, zone.y);
                let (width, depth) = at(layout, zone.width, zone.depth);
                Some(view! {
                    <div class="around" style:left=left style:top=top style:width=width style:height=depth style:transform="translate(-50%, -50%)">
                        <span class="stretch" on:pointerdown=grab(Grab::Stretch(index))></span>
                    </div>
                }.into_any())
            }
            Item::Objective(_) => None,
        })
    }
}

/// What can be done with the chosen thing, always in the same place under the board.
#[component]
fn Tools(builder: Builder) -> impl IntoView {
    // Moving something does not draw this again, so that a button is not lost under a finger.
    let about = Memo::new(move |_| {
        let item = builder.chosen.get()?;
        builder.layout.with(|layout| match item {
            Item::Piece(index) => {
                let id = &layout.pieces.get(index)?.terrain_id;
                let name = builder
                    .terrain
                    .with_value(|all| find(all, id).map(|one| one.name.clone()));
                Some((item, name?))
            }
            Item::Zone(index) => {
                let zone = layout.zones.get(index)?;
                let size = format!("{} × {}″", inches(zone.width), inches(zone.depth));
                let side = if zone.side == ZoneSide::A {
                    "Side A"
                } else {
                    "Side B"
                };
                Some((item, format!("{side}, {size}")))
            }
            Item::Objective(index) => Some((item, format!("Objective {}", index + 1))),
        })
    });
    let copy = move |index: usize| {
        let before = builder.layout.get_untracked();
        if let Some(one) = before.pieces.get(index).cloned() {
            builder.add(one.terrain_id, None, one.turn);
            builder.done(before);
        }
    };
    let full = move || {
        builder
            .layout
            .with(|layout| layout.pieces.len() >= MOST_PLACED)
    };
    view! {
        <div class="tools">
            {move || match about.get() {
                None => view! { <p class="hint">"Tap a piece in the list to add it. Drag it to move it."</p> }.into_any(),
                Some((item, name)) => view! {
                    <b>{name}</b>
                    {match item {
                        Item::Piece(index) => Some(view! {
                            <button type="button" class="quiet" on:click=move |_| builder.turn_by(index, 45)>"Turn"</button>
                            <button type="button" class="quiet" on:click=move |_| copy(index) disabled=full>"Copy"</button>
                        }),
                        _ => None,
                    }}
                    <button type="button" class="quiet" on:click=move |_| builder.remove(item)>"Remove"</button>
                }.into_any(),
            }}
        </div>
    }
}

/// What can be put on the board.
#[component]
fn Tray(builder: Builder, way: Way) -> impl IntoView {
    let layout = builder.layout;
    let row = move |one: Terrain| {
        let (id, owned) = (one.id.clone(), usize::from(one.content.count));
        let uses = Memo::new(move |_| layout.with(|layout| layout.uses(&id)));
        let left = move || match owned.checked_sub(uses.get()) {
            Some(0) => "None left".to_owned(),
            Some(left) => format!("{left} of {owned} left"),
            None => format!("{} too many", uses.get() - owned),
        };
        let has_size = one.content.size.is_some();
        let id = one.id.clone();
        let add = move |_| {
            let before = layout.get_untracked();
            builder.add(id.clone(), None, 0);
            builder.done(before);
        };
        // A mouse can also drag it onto the board. A finger scrolls the list instead.
        let id = one.id;
        let grab = move |event: PointerEvent| {
            if event.pointer_type() == "mouse" && event.button() == 0 {
                builder.grab(Grab::New(id.clone()));
            }
        };
        let note = (!has_size).then_some("No size yet");
        view! {
            <li>
                <button type="button" on:click=add on:pointerdown=grab disabled=!has_size class:over=move || { uses.get() > owned }>
                    <Piece content=one.content />
                    <span><b>{one.name}</b><small>{move || note.map_or_else(left, str::to_owned)}</small></span>
                </button>
            </li>
        }
    };
    let rows = builder.terrain.with_value(|all| {
        let rows = all.iter().cloned().map(row);
        rows.collect_view()
    });
    let missing = move || {
        let text = layout.with(|layout| builder.terrain.with_value(|all| warning(layout, all)))?;
        Some(view! { <p class="wrong" role="status">{text}</p> })
    };
    let add_zone = move |side: ZoneSide| {
        move |_| {
            let index = layout.with_untracked(|layout| layout.zones.len());
            builder.change(|layout| {
                let width = (4 * INCH).min(layout.width);
                let x = match side {
                    ZoneSide::A => width / 2,
                    ZoneSide::B => layout.width - width / 2,
                };
                layout.zones.push(Zone {
                    side,
                    x,
                    y: layout.depth / 2,
                    width,
                    depth: layout.depth,
                });
            });
            builder.chosen.set(Some(Item::Zone(index)));
        }
    };
    let add_objective = move |_| {
        let index = layout.with_untracked(|layout| layout.objectives.len());
        builder.change(|layout| {
            // One that is already there takes up room too.
            let taken = |x, y| layout.objectives.contains(&Point { x, y });
            let (x, mut y) = builder
                .terrain
                .with_value(|all| layout.free_place([OBJECTIVE; 4], all));
            while taken(x, y) && y + 2 * INCH < layout.depth {
                y += 2 * INCH;
            }
            layout.objectives.push(Point { x, y });
        });
        builder.chosen.set(Some(Item::Objective(index)));
    };
    let zones_full = move || layout.with(|layout| layout.zones.len() >= MOST_ZONES);
    let objectives_full = move || layout.with(|layout| layout.objectives.len() >= MOST_OBJECTIVES);
    let resize = move |of: fn(&mut Layout) -> &mut Length| {
        move |event| {
            let Some(size) = parse(&event_target_value(&event)) else {
                return;
            };
            let size = along(size).clamp(SMALLEST_BOARD, LARGEST_BOARD);
            builder.change(|layout| {
                *of(layout) = size;
                builder.terrain.with_value(|all| layout.tidy(all));
            });
        }
    };
    let side = move |of: fn(&Layout) -> Length| move || layout.with(|layout| inches(of(layout)));
    view! {
        {missing}
        <h2>"Your terrain"</h2>
        <ul class="to-add">{rows}</ul>
        <p class="hint"><A href=format!("/terrain{}", way.query())>"Change what you own"</A></p>
        <h2>"Start zones and objectives"</h2>
        <div class="doit">
            <button type="button" class="quiet" on:click=add_zone(ZoneSide::A) disabled=zones_full>"Zone for side A"</button>
            <button type="button" class="quiet" on:click=add_zone(ZoneSide::B) disabled=zones_full>"Zone for side B"</button>
            <button type="button" class="quiet" on:click=add_objective disabled=objectives_full>"Objective"</button>
        </div>
        <details>
            <summary>"Size of the board"</summary>
            <div class="pair">
                <div><label for="board-width">"Width in inches"</label>
                    <input id="board-width" inputmode="decimal" autocomplete="off" prop:value=side(|one| one.width) on:change=resize(|one| &mut one.width) /></div>
                <div><label for="board-depth">"Depth in inches"</label>
                    <input id="board-depth" inputmode="decimal" autocomplete="off" prop:value=side(|one| one.depth) on:change=resize(|one| &mut one.depth) /></div>
            </div>
        </details>
    }
}
