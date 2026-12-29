//! The campaign's map in 3D, drawn by `map3d`.

use crate::campaign::{Open, PHONE};
use crate::chart::Chart;
use crate::components::Emblem;
use crate::game::fighters;
use js_sys::Reflect;
use leptos::ev::Custom;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use serde_json::json;
use shared::Battle;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    /// What `load` in map3d/load.js returns.
    #[derive(Clone)]
    pub type Map3d;

    /// In index.html.
    #[wasm_bindgen(js_name = loadMap, catch)]
    pub async fn load_map() -> Result<JsValue, JsValue>;

    // The map throws when it breaks, which must not stop the app.
    #[wasm_bindgen(method, catch)]
    pub fn open(
        this: &Map3d,
        place: &web_sys::Element,
        map: &str,
        system: usize,
        calm: bool,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn pause(this: &Map3d) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn resume(this: &Map3d) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setNames)]
    pub fn set_names(this: &Map3d, names: &web_sys::Element) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setInsets)]
    pub fn set_insets(
        this: &Map3d,
        top: f32,
        right: f32,
        bottom: f32,
        left: f32,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setWars)]
    fn set_wars(this: &Map3d, wars: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = selectPlanet)]
    pub fn select_planet(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = pointAt)]
    fn point_at(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
}

/// Starts the download, so that it is on its way while the campaign loads.
pub fn prepare() {
    spawn_local(async {
        // `Space` finds out what went wrong.
        let _ = load_map().await;
    });
}

/// The map in 3D, or flat when this device cannot show that. It rests while it is not `shown`.
#[component]
pub fn Space(shown: Memo<bool>) -> impl IntoView {
    let flat = RwSignal::new(false);
    move || match flat.get() {
        false => view! { <Sky flat visible=shown /> }.into_any(),
        true => view! { <Chart /> }.into_any(),
    }
}

#[component]
fn Sky(flat: RwSignal<bool>, visible: Memo<bool>) -> impl IntoView {
    let open = expect_context::<Open>();
    let place = NodeRef::<html::Div>::new();
    let names = NodeRef::<html::Div>::new();
    let ready = RwSignal::new(false);
    let map3d = RwSignal::new_local(None::<Map3d>);
    // The places in the campaign's list of the planets on the map, which counts them on its own.
    let shown = Memo::new(move |_| {
        let system = open.system.get();
        open.map.with_untracked(|map| {
            let planets = map.planets.iter().enumerate();
            let planets = planets.filter(|(_, planet)| Some(&planet.system_id) == system.as_ref());
            planets.map(|(index, _)| index).collect::<Vec<_>>()
        })
    });
    let focus = move || {
        let planet = open.planet.get()?;
        shown.with(|shown| shown.iter().position(|index| *index == planet))
    };

    // Both sides fight over the planet of the next game, until there is another plan.
    let wars = move || {
        let wars = open.next_game.get().and_then(|game| {
            let index = open.map.with_untracked(|map| {
                let mut planets = map.planets.iter();
                planets.position(|planet| planet.id == game.planet_id)
            })?;
            let planet = shown.with(|shown| shown.iter().position(|one| *one == index))?;
            let colours = fighters(open, &game).map(|side| side.emblem.map(|(_, colour)| colour));
            Some(json!([{ "planet": planet, "colours": colours }]).to_string())
        });
        js_sys::JSON::parse(wars.as_deref().unwrap_or("[]")).unwrap_or_default()
    };

    let measure_names = move || {
        if let (Some(Some(map3d)), Some(Some(names))) =
            (map3d.try_get_untracked(), names.try_get_untracked())
        {
            let _ = map3d.set_names(&names);
        }
    };

    // Before the map opens, because it may answer at once.
    let navigate = use_navigate();
    let events = window_event_listener(Custom::new("map3d"), move |event: web_sys::CustomEvent| {
        let detail = event.detail();
        let field = |name: &str| Reflect::get(&detail, &name.into()).unwrap_or_default();
        match field("type").as_string().as_deref() {
            Some("ready") => {
                ready.set(true);
                spawn_local(async move {
                    measure_names();
                    // They change their size once their typeface is there.
                    if let Ok(loading) = document().fonts().ready() {
                        let _ = JsFuture::from(loading).await;
                        measure_names();
                    }
                });
            }
            Some("selected") => {
                let index = field("index").as_f64().unwrap_or_default() as usize;
                let planet = shown.with_untracked(|shown| shown.get(index).copied());
                let id = open
                    .map
                    .with_untracked(|map| Some(map.planets[planet?].id.clone()));
                if let Some(id) = id {
                    navigate(&open.address(&format!("/planets/{id}")), Default::default());
                }
            }
            Some("pointed") => {
                let index = field("index").as_f64().map(|index| index as usize);
                let planet = shown.with_untracked(|shown| shown.get(index?).copied());
                open.pointed.set(planet);
            }
            Some("deselected") => navigate(&untrack(|| open.whole_map()), Default::default()),
            Some("failed") => flat.set(true),
            _ => {}
        }
    });
    on_cleanup(move || {
        events.remove();
        if let Some(Some(map3d)) = map3d.try_get_untracked() {
            let _ = map3d.pause();
        }
    });

    Effect::new(move |_| {
        spawn_local(async move {
            let loaded = load_map().await;
            // The player may have left the campaign by now.
            match loaded {
                Ok(loaded) => map3d.try_set(Some(loaded.unchecked_into())).map(|_| ()),
                Err(_) => flat.try_set(true).map(|_| ()),
            };
        });
    });
    Effect::new(move |_| {
        let (Some(map3d), Some(place), Some(names)) = (map3d.get(), place.get(), names.get())
        else {
            return;
        };
        let start = || {
            let id = open.system.get();
            let (map, system) = open.map.with_untracked(|map| {
                let mut systems = map.systems.iter();
                let system = systems.position(|system| Some(&system.id) == id.as_ref());
                (serde_json::to_string(map), system)
            });
            let map = map.map_err(|error| error.to_string())?;
            map3d.open(&place, &map, system.unwrap_or_default(), wants_calm())?;
            map3d.set_names(&names)?;
            keep_clear(&map3d, open)?;
            map3d.set_wars(&untrack(wars))?;
            map3d.select_planet(untrack(focus))
        };
        if start().is_err() {
            flat.set(true);
        }
    });
    // After the one that opens the map.
    Effect::new(move |_| {
        let visible = visible.get();
        let Some(map3d) = map3d.get() else {
            return;
        };
        if !visible {
            let _ = map3d.pause();
        } else if map3d.resume().is_ok() {
            measure_names();
            let _ = keep_clear(&map3d, open);
        }
    });
    Effect::new(move |_| {
        let focus = focus();
        if let Some(map3d) = map3d.get() {
            let _ = map3d.select_planet(focus);
        }
    });
    Effect::new(move |_| {
        let wars = wars();
        if let Some(map3d) = map3d.get_untracked() {
            let _ = map3d.set_wars(&wars);
            // The name of the planet says it too, once the page has changed.
            request_animation_frame(measure_names);
        }
    });
    Effect::new(move |_| {
        // The one that the map flies to shows its name too.
        open.planet.track();
        let pointed = open.pointed.get();
        let place = shown.with(|shown| shown.iter().position(|index| Some(*index) == pointed));
        if let Some(map3d) = map3d.get_untracked() {
            let _ = map3d.point_at(place);
            // Names have another size than emblems alone, once the page has changed.
            request_animation_frame(measure_names);
        }
    });
    // Results change the holders, and the first one brings the timeline.
    Effect::new(move |_| {
        open.map.track();
        open.battles.with(|_| ());
        if let Some(map3d) = map3d.get_untracked() {
            let _ = keep_clear(&map3d, open);
            request_animation_frame(measure_names);
        }
    });
    let resized = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(map3d) = map3d.get_untracked() {
            let _ = keep_clear(&map3d, open);
        }
    });
    on_cleanup(move || resized.remove());
    let labels = move || {
        let map = open.map.get();
        let shown = shown.get();
        let game = open.next_game.get().map(|game| game.planet_id);
        let labels = shown.into_iter().map(|index| {
            let planet = &map.planets[index];
            let next = game.as_ref() == Some(&planet.id);
            let emblem = open.holder(planet);
            let emblem = emblem.map(|(index, faction)| (index, faction.colour));
            let free = emblem.is_none();
            let pointed = move || open.pointed.get() == Some(index);
            let named = move || next || pointed() || open.planet.get() == Some(index);
            view! {
                <span class="label" class:free=free class:named=named class:pointed=pointed>
                    <Emblem of=emblem />
                    <span>{planet.name.clone()}</span>
                    {next.then(|| view! { <b>"Next game"</b> })}
                </span>
            }
        });
        labels.collect_view()
    };
    // For the keyboard and for screen readers.
    let links = move || {
        let links = shown.get().into_iter().map(|index| {
            let (id, name) = open.map.with_untracked(|map| {
                let planet = &map.planets[index];
                (planet.id.clone(), planet.name.clone())
            });
            view! {
                <li
                    on:focusin=move |_| open.pointed.set(Some(index))
                    on:focusout=move |_| open.pointed.set(None)
                >
                    <A href=open.address(&format!("/planets/{id}"))>{name}</A>
                </li>
            }
        });
        view! { <ul class="unseen" aria-label="Planets on the map">{links.collect_view()}</ul> }
    };
    view! {
        <div class="sky" class:ready=ready node_ref=place></div>
        {move || open.planet.get().is_none().then_some(links)}
        <div class="names" aria-hidden="true" node_ref=names>{labels}</div>
        <Show when=move || !ready.get()>
            <p class="wait" role="status">"Loading the map…"</p>
        </Show>
    }
}

/// Keeps the planets clear of what lies on the map: the header, and on a wide screen the fade into
/// the page next to it and the timeline below.
fn keep_clear(map3d: &Map3d, open: Open) -> Result<(), JsValue> {
    let width = window().inner_width()?.as_f64().unwrap_or_default();
    match width {
        0.0..=PHONE => map3d.set_insets(56.0, 0.0, 26.0, 0.0),
        0.0..=1100.0 => map3d.set_insets(72.0, 16.0, 20.0, 0.0),
        _ => {
            let timeline = open
                .battles
                .with_untracked(|battles| battles.iter().any(Battle::is_confirmed));
            map3d.set_insets(72.0, 70.0, if timeline { 130.0 } else { 20.0 }, 0.0)
        }
    }
}

pub fn wants_calm() -> bool {
    let query = window().match_media("(prefers-reduced-motion: reduce)");
    query.ok().flatten().is_some_and(|query| query.matches())
}
