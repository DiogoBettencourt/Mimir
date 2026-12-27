//! The campaign's star map in 3D, drawn by `map3d`.

use crate::components::{BACK, Icon};
use crate::star_map::{Description, about, factions, planets, planets_of};
use js_sys::Reflect;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::{ev::Custom, html};
use shared::CampaignMap;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};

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
    fn open(this: &Map3d, place: &web_sys::Element, map: &str, calm: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn pause(this: &Map3d) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setNames)]
    fn set_names(this: &Map3d, names: &web_sys::Element) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = enterSystem)]
    fn enter_system(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = selectPlanet)]
    fn select_planet(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
}

/// Starts the download, so that it is on its way while the campaign's map loads.
pub fn prepare() {
    spawn_local(async {
        // The map screen finds out what went wrong.
        let _ = load_map().await;
    });
}

/// Sets `flat` when this device cannot show the map in 3D.
#[component]
pub fn Space(map: StoredValue<CampaignMap>, flat: RwSignal<bool>) -> impl IntoView {
    let place = NodeRef::<html::Div>::new();
    let names = NodeRef::<html::Div>::new();
    let back = NodeRef::<html::Button>::new();
    let ready = RwSignal::new(false);
    // A map with one system opens there and stays there.
    let single = map.with_value(|map| map.systems.len() == 1);
    let system = RwSignal::new(single.then_some(0));
    let planet = RwSignal::new(None::<usize>);
    let map3d = StoredValue::new_local(None::<Map3d>);

    // Before the map opens, because it may answer at once.
    let events = window_event_listener(Custom::new("map3d"), move |event: web_sys::CustomEvent| {
        let detail = event.detail();
        let field = |name: &str| Reflect::get(&detail, &name.into()).unwrap_or_default();
        let index = field("index").as_f64().map(|index| index as usize);
        match field("type").as_string().as_deref() {
            Some("ready") => ready.set(true),
            Some("entered") => {
                system.set(index);
                planet.set(None);
            }
            Some("selected" | "deselected") => planet.set(index),
            Some("failed") => flat.set(true),
            _ => {}
        }
    });
    on_cleanup(move || {
        events.remove();
        if let Some(Some(map3d)) = map3d.try_get_value() {
            let _ = map3d.pause();
        }
    });
    Effect::new(move |_| {
        spawn_local(async move {
            let loaded = load_map().await;
            // The player may have left the screen by now.
            let (Some(Some(place)), Some(Some(names))) =
                (place.try_get_untracked(), names.try_get_untracked())
            else {
                return;
            };
            let open = || {
                let loaded: Map3d = loaded?.unchecked_into();
                let map = map.with_value(serde_json::to_string);
                let map = map.map_err(|error| error.to_string())?;
                loaded.open(&place, &map, wants_calm())?;
                loaded.set_names(&names)?;
                map3d.set_value(Some(loaded));
                Ok::<_, JsValue>(())
            };
            if open().is_err() {
                flat.set(true);
            }
        });
    });

    let enter = move |index: Option<usize>| {
        if let Some(map3d) = map3d.get_value() {
            let _ = map3d.enter_system(index);
        }
    };
    let select = move |index: Option<usize>| {
        if let Some(map3d) = map3d.get_value() {
            let _ = map3d.select_planet(index);
        }
    };
    // The list can be far below the map.
    let select_and_show = move |index: Option<usize>| {
        select(index);
        let options = web_sys::ScrollToOptions::new();
        options.set_top(0.0);
        if !wants_calm() {
            options.set_behavior(web_sys::ScrollBehavior::Smooth);
        }
        window().scroll_to_with_scroll_to_options(&options);
    };
    // What had the focus is gone after flying somewhere else.
    let visit = move |index: usize| {
        enter(Some(index));
        request_animation_frame(move || {
            if let Some(Some(back)) = back.try_get_untracked() {
                let _ = back.focus();
            }
        });
    };
    // One step at a time: from a planet to its system, and from there to all systems.
    let leave = move |_| {
        if planet.get_untracked().is_some() {
            return select(None);
        }
        enter(None);
        if let Some(names) = names.get_untracked() {
            let _ = names.focus();
        }
    };

    // Touches go through the names to the map, which knows whether they are taps. So these only
    // react to the keyboard and to screen readers.
    let labels = move || {
        map.with_value(|map| match system.get() {
            None => {
                let systems = map.systems.iter().enumerate().map(|(index, system)| {
                    view! {
                        <button type="button" class="label" on:click=move |_| visit(index)>
                            {system.name.clone()}
                        </button>
                    }
                });
                systems.collect_view().into_any()
            }
            Some(index) => {
                let planets = map.systems.get(index).map(|system| {
                    planets_of(map, system)
                        // The list below has buttons for them.
                        .map(|planet| {
                            view! { <span class="label" aria-hidden="true">{planet.name.clone()}</span> }
                        })
                        .collect_view()
                });
                planets.into_any()
            }
        })
    };
    let place_before = move || {
        let system = system.get().filter(|_| planet.get().is_some());
        let name = system
            .and_then(|index| map.with_value(|map| Some(map.systems.get(index)?.name.clone())));
        name.unwrap_or_else(|| "All systems".to_owned())
    };
    let side = move || {
        map.with_value(
            |map| match system.get().and_then(|index| map.systems.get(index)) {
                None => view! {
                    <div class="galaxy-side"><Description />
                    {factions(map)}</div>
                }
                .into_any(),
                Some(system) => {
                    let planets =
                        planets(map, system, Some((planet, Callback::new(select_and_show))));
                    let about = single.then(|| view! { <Description />{factions(map)} });
                    view! { <div class="galaxy-side">{about}{planets}</div> }.into_any()
                }
            },
        )
    };
    // Where the player is: a planet, a system or the whole galaxy.
    let caption = move || {
        map.with_value(|map| {
            let Some(system) = system.get().and_then(|index| map.systems.get(index)) else {
                return view! {
                    <div><p class="hint">"Tap a system to fly there"</p></div>
                }
                .into_any();
            };
            let planets = || planets_of(map, system);
            let (name, words) = match planet.get().and_then(|index| planets().nth(index)) {
                Some(planet) => (&planet.name, about(map, planet)),
                None => match planets().count() {
                    1 => (&system.name, "1 planet".to_owned()),
                    count => (&system.name, format!("{count} planets")),
                },
            };
            view! { <div><h2>{name.clone()}</h2><p class="hint">{words}</p></div> }.into_any()
        })
    };
    view! {
        <div class="galaxy">
            <div class="space" role="group" aria-label="Star map">
                <div class="sky" class:ready=ready node_ref=place aria-hidden="true"></div>
                <div class="names" node_ref=names tabindex="-1" class:hidden=move || planet.get().is_some()>
                    {labels}
                </div>
                <Show when=move || planet.get().is_some() || !single && system.get().is_some()>
                    <button type="button" class="leave" node_ref=back on:click=leave><Icon path=BACK />{place_before}</button>
                </Show>
                <div class="caption" aria-live="polite">{caption}</div>
                <Show when=move || !ready.get()>
                    <p class="loading" role="status">"Loading the map…"</p>
                </Show>
            </div>
            {side}
        </div>
    }
}

/// Whether the player asked the device for less movement.
fn wants_calm() -> bool {
    let query = window().match_media("(prefers-reduced-motion: reduce)");
    query.ok().flatten().is_some_and(|query| query.matches())
}
