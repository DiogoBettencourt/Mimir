//! The campaign's map in 3D, drawn by `map3d`.

use crate::campaign::Open;
use crate::chart::Chart;
use crate::components::Emblem;
use js_sys::Reflect;
use leptos::ev::Custom;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    /// What `load` in map3d/load.js returns.
    #[derive(Clone)]
    type Map3d;

    /// In index.html.
    #[wasm_bindgen(js_name = loadMap, catch)]
    async fn load_map() -> Result<JsValue, JsValue>;

    // The map throws when it breaks, which must not stop the app.
    #[wasm_bindgen(method, catch)]
    fn open(
        this: &Map3d,
        place: &web_sys::Element,
        map: &str,
        system: usize,
        calm: bool,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn pause(this: &Map3d) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setNames)]
    fn set_names(this: &Map3d, names: &web_sys::Element) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setInsets)]
    fn set_insets(
        this: &Map3d,
        top: f32,
        right: f32,
        bottom: f32,
        left: f32,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = selectPlanet)]
    fn select_planet(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
}

/// Starts the download, so that it is on its way while the campaign loads.
pub fn prepare() {
    spawn_local(async {
        // `Space` finds out what went wrong.
        let _ = load_map().await;
    });
}

/// The map in 3D, or flat when this device cannot show that.
#[component]
pub fn Space() -> impl IntoView {
    let flat = RwSignal::new(false);
    move || match flat.get() {
        false => view! { <Sky flat /> }.into_any(),
        true => view! { <Chart /> }.into_any(),
    }
}

#[component]
fn Sky(flat: RwSignal<bool>) -> impl IntoView {
    let open = expect_context::<Open>();
    let place = NodeRef::<html::Div>::new();
    let names = NodeRef::<html::Div>::new();
    let ready = RwSignal::new(false);
    let map3d = RwSignal::new_local(None::<Map3d>);
    // The places in the campaign's list of the planets on the map, which counts them on its own.
    let shown = Memo::new(move |_| {
        let system = open.system.get();
        open.map.with_value(|map| {
            let planets = map.planets.iter().enumerate();
            let planets = planets.filter(|(_, planet)| Some(&planet.system_id) == system.as_ref());
            planets.map(|(index, _)| index).collect::<Vec<_>>()
        })
    });
    let focus = move || {
        let planet = open.planet.get()?;
        shown.with(|shown| shown.iter().position(|index| *index == planet))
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
                    .with_value(|map| Some(map.planets[planet?].id.clone()));
                if let Some(id) = id {
                    navigate(&open.address(&format!("/planets/{id}")), Default::default());
                }
            }
            Some("deselected") => navigate(&open.address(""), Default::default()),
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
            let (map, system) = open.map.with_value(|map| {
                let mut systems = map.systems.iter();
                let system = systems.position(|system| Some(&system.id) == id.as_ref());
                (serde_json::to_string(map), system)
            });
            let map = map.map_err(|error| error.to_string())?;
            map3d.open(&place, &map, system.unwrap_or_default(), wants_calm())?;
            map3d.set_names(&names)?;
            keep_clear(&map3d)?;
            map3d.select_planet(untrack(focus))
        };
        if start().is_err() {
            flat.set(true);
        }
    });
    Effect::new(move |_| {
        let focus = focus();
        if let Some(map3d) = map3d.get() {
            let _ = map3d.select_planet(focus);
        }
    });
    let resized = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(map3d) = map3d.get_untracked() {
            let _ = keep_clear(&map3d);
        }
    });
    on_cleanup(move || resized.remove());
    let labels = move || {
        let map = open.map.get_value();
        let shown = shown.get();
        let labels = shown.into_iter().map(|index| {
            let planet = &map.planets[index];
            let emblem = open.holder(planet);
            let emblem = emblem.map(|(index, faction)| (index, faction.colour));
            view! { <span class="label"><Emblem of=emblem />{planet.name.clone()}</span> }
        });
        labels.collect_view()
    };
    view! {
        <div class="sky" class:ready=ready node_ref=place></div>
        // The pages have links to the planets, for the keyboard and for screen readers.
        <div class="names" aria-hidden="true" node_ref=names>{labels}</div>
        <Show when=move || !ready.get()>
            <p class="wait" role="status">"Loading the map…"</p>
        </Show>
    }
}

/// Keeps the planets clear of what lies on the map: the header, and on a wide screen the fade into
/// the page next to it.
fn keep_clear(map3d: &Map3d) -> Result<(), JsValue> {
    let width = window().inner_width()?.as_f64().unwrap_or_default();
    match width {
        0.0..=760.0 => map3d.set_insets(56.0, 0.0, 26.0, 0.0),
        0.0..=1100.0 => map3d.set_insets(72.0, 16.0, 20.0, 0.0),
        _ => map3d.set_insets(72.0, 70.0, 20.0, 0.0),
    }
}

fn wants_calm() -> bool {
    let query = window().match_media("(prefers-reduced-motion: reduce)");
    query.ok().flatten().is_some_and(|query| query.matches())
}
