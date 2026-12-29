//! The terrain that the group owns: the list of it, and adding and changing a piece.

use crate::api::{self, Library};
use crate::board::{Grid, Piece, along, inches, parse};
use crate::components::{Icon, Load, NEXT, Screen, Sending};
use crate::games::day;
use crate::missions::Way;
use leptos::ev::{PointerEvent, SubmitEvent};
use leptos::prelude::*;
use leptos::svg;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{
    ChangeAction, INCH, LONGEST_LINE, Length, LibraryChange, MOST_CORNERS, MOST_PIECES, Point,
    Shape, Size, Terrain as Owned, TerrainContent, TerrainEdit,
};

/// How large a piece is, such as `6 × 4″, 3″ high`.
pub fn size(content: &TerrainContent) -> String {
    let Some(size) = content.size else {
        return "No size yet".to_owned();
    };
    let flat = match content.shape {
        Shape::Circle => format!("{}″ across", inches(size.width)),
        _ => format!("{} × {}″", inches(size.width), inches(size.depth)),
    };
    let size = match size.height {
        0 => flat,
        height => format!("{flat}, {}″ high", inches(height)),
    };
    match content.is_measured {
        true => size,
        false => format!("Not measured, drawn as {size}"),
    }
}

/// Everything that the group owns, by where it came from.
#[component]
pub fn Terrain() -> impl IntoView {
    let way = Way::here();
    let shown = RwSignal::new(0);
    let back = (format!("/missions{}", way.query()), "Missions".to_owned());
    view! {
        <Screen title="Your terrain" back=back>
            <p class="lead">"What your group can put on the table. Every player can change it, and it is the same in all campaigns."</p>
            {move || {
                shown.get();
                let way = way.clone();
                view! { <Load what="the terrain" from=api::terrain show=move |all| list(all, &way) /> }
            }}
            <Changes of=Library::Terrain undone=move || shown.update(|times| *times += 1) />
        </Screen>
    }
}

fn list(all: Vec<Owned>, way: &Way) -> impl IntoView + use<> {
    let guessed = all.iter().any(|one| !one.content.is_measured);
    let mut origins: Vec<String> = Vec::new();
    for one in &all {
        if !origins.contains(&one.content.origin) {
            origins.push(one.content.origin.clone());
        }
    }
    let groups = origins.into_iter().map(|origin| {
        let pieces = all.iter().filter(|one| one.content.origin == origin);
        let rows = pieces.map(|one| {
            let address = format!("/terrain/edit{}", way.with("piece", &one.id));
            let (name, size) = (one.name.clone(), size(&one.content));
            let (count, content) = (one.content.count, one.content.clone());
            view! {
                <li>
                    <A href=address attr:class="row">
                        <Piece content />
                        <span><b>{name}</b><small>{size}</small></span>
                        <span class="times">{format!("{count} ×")}</span>
                        <Icon path=NEXT />
                    </A>
                </li>
            }
            .into_any()
        });
        let rows: Vec<_> = rows.collect();
        let title = match origin.is_empty() {
            true => "Other pieces".to_owned(),
            false => origin,
        };
        view! { <h2>{title}</h2><ul>{rows}</ul> }.into_any()
    });
    let groups: Vec<_> = groups.collect();
    view! {
        {guessed.then(|| view! {
            <p class="hint intro">"Pieces that are not measured have a made-up size, so that you can already try them on a board. Open one to type its real size."</p>
        })}
        <div class="doit"><A href=format!("/terrain/edit{}", way.query()) attr:class="button main">"Add a piece"</A></div>
        {groups}
    }
}

/// The latest changes of a list, each with a way to undo it.
#[component]
pub fn Changes(
    of: Library,
    /// What happens once one is undone.
    undone: impl Fn() + Copy + Send + 'static,
) -> impl IntoView {
    let opened = RwSignal::new(false);
    let times = RwSignal::new(0);
    let form = Sending::default();
    let show = move |changes: Vec<LibraryChange>| {
        let rows = changes.into_iter().map(|change| {
            let what = match (change.is_undo, change.action) {
                (true, _) => "undid a change",
                (_, ChangeAction::Added) => "added this",
                (_, ChangeAction::Edited) => "changed this",
                (_, ChangeAction::Removed) => "removed this",
            };
            let about = format!("{} {what}, {}", change.player, day(change.made_at));
            let label = format!("Undo: {} {what}, {}", change.player, change.name);
            let undo = move |_| {
                let id = change.id.clone();
                form.send(async move { api::undo_in(of, &id).await }, move |()| {
                    times.update(|times| *times += 1);
                    undone();
                });
            };
            view! {
                <li class="row">
                    <span><b>{change.name.clone()}</b><small>{about}</small></span>
                    <button type="button" class="quiet" on:click=undo disabled=form.busy aria-label=label>"Undo"</button>
                </li>
            }
        });
        let rows = rows.collect_view();
        match rows.is_empty() {
            true => view! { <p class="hint">"Nobody has changed anything yet."</p> }.into_any(),
            false => view! { <ul>{rows}</ul> }.into_any(),
        }
    };
    view! {
        <details class="latest" on:toggle=move |_| opened.set(true)>
            <summary>"Latest changes"</summary>
            {form.problem()}
            {move || {
                times.get();
                opened.get().then(|| view! {
                    <Load what="the changes" from=move || api::changes_of(of) show=show />
                })
            }}
        </details>
    }
}

/// Removes something from a list once the player has pressed twice, and leads away.
#[component]
pub fn RemoveFrom(library: Library, id: String, what: &'static str, to: String) -> impl IntoView {
    let sure = RwSignal::new(false);
    let form = Sending::default();
    let navigate = use_navigate();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (id, to, navigate) = (id.clone(), to.clone(), navigate.clone());
        form.send(
            async move { api::remove_from(library, &id).await },
            move |()| navigate(&to, Default::default()),
        );
    };
    view! {
        <div class="doit">
            <button type="button" class="quiet" on:click=remove disabled=form.busy>
                {move || if sure.get() { "Yes, remove it" } else { what }}
            </button>
        </div>
        {form.problem()}
    }
}

/// Adds a piece, or changes the one in the address.
#[component]
pub fn EditTerrain() -> impl IntoView {
    let way = Way::here();
    let id = use_query_map().with_untracked(|query| query.get("piece"));
    let to = format!("/terrain{}", way.query());
    let title = match id {
        Some(_) => "Change a piece",
        None => "Add a piece",
    };
    let show = {
        let to = to.clone();
        move |all: Vec<Owned>| {
            let before = all.into_iter().find(|one| Some(&one.id) == id.as_ref());
            match (&id, before) {
                (Some(_), None) => view! {
                    <p class="lead">"This piece is gone. Someone may have removed it."</p>
                }
                .into_any(),
                (_, before) => view! { <Form before to=to.clone() /> }.into_any(),
            }
        }
    };
    view! {
        <Screen title=title back=(to, "Your terrain".to_owned())>
            <Load what="the terrain" from=api::terrain show=show />
        </Screen>
    }
}

/// The shapes in the order in which the form has them.
const SHAPES: [&str; 4] = [
    "Rectangle",
    "Circle",
    "L-shape",
    "Outline with straight sides",
];

/// The number in a field, as a length. Fields can be in centimetres.
fn length(text: &str, in_cm: bool) -> Option<Length> {
    let value = parse(text)?;
    Some(along(if in_cm { value / 2.54 } else { value }))
}

/// A length as a field has it.
fn written(length: Length, in_cm: bool) -> String {
    match in_cm {
        // As exact as an inch is kept, so that changing the unit back and forth changes nothing.
        true => ((f64::from(length) * 2.54).round() / 100.0).to_string(),
        false => inches(length),
    }
}

#[component]
fn Form(before: Option<Owned>, to: String) -> impl IntoView {
    let id = before.as_ref().map(|one| one.id.clone());
    let revision = before.as_ref().map_or(0, |one| one.revision);
    let name = before.as_ref().map(|one| one.name.clone());
    let name = RwSignal::new(name.unwrap_or_default());
    let content = before.map(|one| one.content);
    let origin = content.as_ref().map(|one| one.origin.clone());
    let origin = RwSignal::new(origin.unwrap_or_default());
    let count = content.as_ref().map_or(1, |one| one.count);
    let count = RwSignal::new(count.to_string());
    let is_measured = RwSignal::new(content.as_ref().is_some_and(|one| one.is_measured));
    let known = content.as_ref().and_then(|one| one.size);
    let shape = content.map_or(Shape::Rectangle, |one| one.shape);
    let kind = RwSignal::new(match shape {
        Shape::Rectangle => 0,
        Shape::Circle => 1,
        Shape::LShape { .. } => 2,
        Shape::Outline { .. } => 3,
    });
    let in_cm = RwSignal::new(false);
    let field = |length: Option<Length>| {
        RwSignal::new(length.map(|one| written(one, false)).unwrap_or_default())
    };
    let width = field(known.map(|size| size.width));
    let depth = field(known.map(|size| size.depth));
    let height = field(known.map(|size| size.height));
    let wall = field(match shape {
        Shape::LShape { wall } => Some(wall),
        _ => None,
    });
    let corners = RwSignal::new(match shape {
        Shape::Outline { corners } => corners,
        _ => Vec::new(),
    });
    let change_unit = move |event| {
        let cm = event_target_value(&event) == "cm";
        let before = in_cm.get_untracked();
        for field in [width, depth, height, wall] {
            if let Some(length) = length(&field.get_untracked(), before) {
                field.set(written(length, cm));
            }
        }
        in_cm.set(cm);
    };

    // What the fields say, or what is wrong with them.
    let content = move || -> Result<TerrainContent, String> {
        let cm = in_cm.get();
        let number = |field: RwSignal<String>, what: &str| -> Result<Option<Length>, String> {
            let text = field.get();
            match text.trim() {
                "" => Ok(None),
                text => match length(text, cm) {
                    Some(length) => Ok(Some(length)),
                    None => Err(format!("The {what} is not a number.")),
                },
            }
        };
        let (wide, deep) = (number(width, "width")?, number(depth, "depth")?);
        let high = number(height, "height")?.unwrap_or(0);
        let shape = match kind.get() {
            1 => Shape::Circle,
            2 => Shape::LShape {
                wall: number(wall, "thickness")?.unwrap_or(INCH / 2),
            },
            3 => Shape::Outline {
                corners: corners.get(),
            },
            _ => Shape::Rectangle,
        };
        let deep = if shape == Shape::Circle { wide } else { deep };
        let size = match (&shape, wide, deep) {
            // Its corners say how large it is.
            (Shape::Outline { .. }, _, _) => Some(Size {
                width: 0,
                depth: 0,
                height: high,
            }),
            (_, None, None) => None,
            (_, Some(width), Some(depth)) => Some(Size {
                width,
                depth,
                height: high,
            }),
            _ => return Err("Type both the width and the depth, or neither.".to_owned()),
        };
        let count = count.get().trim().parse();
        let count = count.map_err(|_| "Type how many you own, from 0 to 99.".to_owned())?;
        Ok(TerrainContent {
            origin: origin.get(),
            count,
            shape,
            size,
            is_measured: is_measured.get(),
        })
    };
    let edit = move || -> Result<TerrainEdit, String> {
        let edit = TerrainEdit {
            name: name.get(),
            content: content()?,
            revision,
        };
        edit.checked().map_err(str::to_owned)
    };
    let form = Sending::default();
    let navigate = use_navigate();
    let is_new = id.is_none();
    let remove = id.clone().map(|id| {
        view! { <RemoveFrom library=Library::Terrain id what="Remove this piece" to=to.clone() /> }
    });
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let edit = match untrack(edit) {
            Ok(edit) => edit,
            Err(problem) => return form.fail(problem),
        };
        let (id, to, navigate) = (id.clone(), to.clone(), navigate.clone());
        let done =
            async move { api::save_in::<Owned>(Library::Terrain, id.as_deref(), &edit).await };
        form.send(done, move |_| navigate(&to, Default::default()));
    };
    let unit = move || if in_cm.get() { "cm" } else { "inches" };
    let sizes = move |name: &'static str, id: &'static str, value: RwSignal<String>| {
        view! {
            <div>
                <label for=id>{name}</label>
                <input id=id inputmode="decimal" autocomplete="off" bind:value=value />
            </div>
        }
    };
    let preview = move || {
        let edit = TerrainEdit {
            name: "x".to_owned(),
            content: content().ok()?,
            revision,
        };
        let content = edit.checked().ok()?.content;
        content.size?;
        let about = format!(
            "From above: {}",
            size(&TerrainContent {
                is_measured: true,
                ..content.clone()
            })
        );
        Some(view! { <p class="from-above"><Piece content /><span class="hint">{about}</span></p> })
    };
    view! {
        <form on:submit=save>
            <div class="field">
                <label for="name">"Name"</label>
                <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name />
            </div>
            <div class="field">
                <label for="count">"How many you own"</label>
                <input id="count" type="number" inputmode="numeric" min="0" max=MOST_PIECES.to_string() required bind:value=count />
            </div>
            <div class="field">
                <label for="origin">"Where it is from"</label>
                <input id="origin" maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=origin aria-describedby="origin-hint" />
                <p class="hint" id="origin-hint">"A box, a 3D print or something you built. You can leave it empty."</p>
            </div>
            <div class="field">
                <label for="shape">"Shape from above"</label>
                <select id="shape" on:change=move |event| kind.set(event_target_value(&event).parse().unwrap_or(0))>
                    {SHAPES.into_iter().enumerate().map(|(index, name)| view! {
                        <option value=index.to_string() selected=index == kind.get_untracked()>{name}</option>
                    }).collect_view()}
                </select>
            </div>
            <div class="field">
                <label for="unit">"Measured in"</label>
                <select id="unit" on:change=change_unit>
                    <option value="inches">"Inches"</option>
                    <option value="cm">"Centimetres"</option>
                </select>
            </div>
            {move || (kind.get() == 3).then(|| view! { <Outline corners in_cm /> })}
            <fieldset>
                <legend>{move || format!("Size in {}", unit())}</legend>
                <div class="numbers">
                    {move || (kind.get() != 3).then(|| sizes(if kind.get() == 1 { "Across" } else { "Width" }, "width", width))}
                    {move || matches!(kind.get(), 0 | 2).then(|| sizes("Depth", "depth", depth))}
                    {sizes("Height", "height", height)}
                    {move || (kind.get() == 2).then(|| sizes("Walls", "wall", wall))}
                </div>
                <p class="hint">"Without a size, a piece is in the list but cannot go on a board."</p>
            </fieldset>
            {preview}
            <label class="choice">
                <input type="checkbox" bind:checked=is_measured />
                <span>"This is the measured size"<small>"Leave it off if you are guessing"</small></span>
            </label>
            {form.problem()}
            <button type="submit" class="main" disabled=form.busy>{if is_new { "Add this piece" } else { "Save" }}</button>
        </form>
        {remove}
    }
}

/// Draws an outline by its corners, by finger, mouse or typing.
#[component]
fn Outline(corners: RwSignal<Vec<Point>>, in_cm: RwSignal<bool>) -> impl IntoView {
    const STEP: f64 = 50.0;
    let field = NodeRef::<svg::Svg>::new();
    let held = StoredValue::new(None::<usize>);
    // As large as the piece needs, but not while a corner is held, which would move it.
    let room = move |corners: &[Point]| {
        let far = corners
            .iter()
            .map(|one| one.x.max(one.y))
            .max()
            .unwrap_or(0);
        (far + 2 * INCH).max(12 * INCH) / INCH * INCH
    };
    let side = RwSignal::new(corners.with_untracked(|all| room(all)));
    let fit = move || side.set(corners.with_untracked(|all| room(all)));
    let place = move |event: &PointerEvent| {
        let frame = field.get_untracked()?.get_bounding_client_rect();
        let side = f64::from(side.get_untracked());
        let at = |at: f64, start: f64, length: f64| {
            let exact = ((at - start) / length * side).clamp(0.0, side);
            (exact, ((exact / STEP).round() * STEP) as Length)
        };
        let (x, y) = (
            at(f64::from(event.client_x()), frame.left(), frame.width()),
            at(f64::from(event.client_y()), frame.top(), frame.height()),
        );
        // What a finger covers.
        Some((
            (x.0, y.0),
            Point { x: x.1, y: y.1 },
            22.0 / frame.width() * side,
        ))
    };
    let press = move |event: PointerEvent| {
        let Some(((x, y), point, near)) = place(&event) else {
            return;
        };
        let away = |one: &Point| (f64::from(one.x) - x).hypot(f64::from(one.y) - y);
        let nearest = corners.with_untracked(|all| {
            let all = all
                .iter()
                .enumerate()
                .map(|(index, one)| (index, away(one)));
            all.min_by(|one, other| one.1.total_cmp(&other.1))
        });
        match nearest {
            Some((index, away)) if away < near => held.set_value(Some(index)),
            _ if corners.with_untracked(Vec::len) < MOST_CORNERS => {
                corners.update(|all| all.push(point));
                held.set_value(Some(corners.with_untracked(Vec::len) - 1));
            }
            _ => (),
        }
    };
    let drag = window_event_listener(leptos::ev::pointermove, move |event| {
        if let (Some(index), Some((_, point, _))) = (held.get_value(), place(&event))
            && corners.with_untracked(|all| all.get(index) != Some(&point))
        {
            corners.update(|all| all[index] = point);
        }
    });
    let release = move |_: PointerEvent| {
        if held.get_value().is_some() {
            held.set_value(None);
            fit();
        }
    };
    let up = window_event_listener(leptos::ev::pointerup, release);
    let cancel = window_event_listener(leptos::ev::pointercancel, release);
    on_cleanup(move || {
        drag.remove();
        up.remove();
        cancel.remove();
    });
    let points = move || {
        let points = corners.get();
        let points = points.iter().map(|one| format!("{},{}", one.x, one.y));
        points.collect::<Vec<_>>().join(" ")
    };
    let knobs = move || {
        let side = f64::from(side.get());
        let knob = |one: &Point| {
            let at = |at: Length| format!("{}%", f64::from(at) / side * 100.0);
            view! { <span class="knob" style:left=at(one.x) style:top=at(one.y)></span> }
        };
        corners.with(|all| all.iter().map(knob).collect_view())
    };
    // The fields draw anew when a corner comes or goes, and not while someone types.
    let how_many = Memo::new(move |_| corners.with(Vec::len));
    let typed = move || {
        let cm = in_cm.get();
        let rows = (0..how_many.get()).map(|index| {
            let field = |name: &str, of: fn(&mut Point) -> &mut Length| {
                let value = move || {
                    let mut one = corners.with(|all| all.get(index).copied())?;
                    Some(written(*of(&mut one), cm))
                };
                let set = move |event| {
                    if let Some(length) = length(&event_target_value(&event), cm) {
                        corners.update(|all| *of(&mut all[index]) = length.max(0));
                        fit();
                    }
                };
                view! {
                    <input inputmode="decimal" autocomplete="off" prop:value=value on:change=set
                        aria-label=format!("Corner {}, from the {name}", index + 1) />
                }
            };
            view! {
                <li class="pair">{field("left", |one| &mut one.x)}{field("top", |one| &mut one.y)}</li>
            }
        });
        rows.collect_view()
    };
    let add = move |_| {
        let last = corners.with_untracked(|all| all.last().copied());
        let last = last.unwrap_or(Point { x: 0, y: 0 });
        corners.update(|all| {
            all.push(Point {
                x: last.x + INCH,
                ..last
            });
        });
        fit();
    };
    let is_full = move || how_many.get() >= MOST_CORNERS;
    view! {
        <fieldset>
            <legend>"Outline"</legend>
            <p class="hint">"Tap the corners one after the other. Drag a corner to move it. Each square is an inch."</p>
            <div class="outline">
                <svg node_ref=field viewBox=move || format!("0 0 {0} {0}", side.get()) on:pointerdown=press aria-hidden="true">
                    <Grid />
                    <polygon class="piece" points=points />
                </svg>
                {knobs}
            </div>
            <div class="doit">
                <button type="button" class="quiet" disabled=move || how_many.get() == 0
                    on:click=move |_| { corners.update(|all| { all.pop(); }); fit(); }>"Remove the last corner"</button>
            </div>
            <details>
                <summary>"Type the corners instead"</summary>
                <p class="hint">"How far each corner is from the left and from the top."</p>
                <ol class="corners">{typed}</ol>
                <button type="button" class="quiet" on:click=add disabled=is_full>"Add a corner"</button>
            </details>
        </fieldset>
    }
}
