//! The planets of a star system in 3D, drawn by `map3d`.

use js_sys::Reflect;
use leptos::prelude::*;
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

#[wasm_bindgen]
extern "C" {
    /// What `load` in map3d/load.js returns.
    #[derive(Clone)]
    pub type Map3d;

    /// In index.html.
    #[wasm_bindgen(js_name = loadMap, catch)]
    pub async fn load_map() -> Result<JsValue, JsValue>;
    /// The same, once the page has shown the picture of the planet.
    #[wasm_bindgen(js_name = loadMapLater, catch)]
    pub async fn load_map_later() -> Result<JsValue, JsValue>;
    /// The picture of a planet from the last visit, if there is one.
    #[wasm_bindgen(js_name = pictureOf)]
    pub fn picture_of(planet: &str) -> Option<String>;
    /// Keeps a picture of a planet on the map for the next visit.
    #[wasm_bindgen(js_name = savePicture)]
    pub fn save_picture(planet: &str, canvas: &web_sys::Element);

    // The map throws when it breaks, which must not stop the app.
    #[wasm_bindgen(method, catch)]
    pub fn open(
        this: &Map3d,
        place: &web_sys::Element,
        planets: &str,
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
    pub fn set_wars(this: &Map3d, wars: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setStar)]
    pub fn set_star(this: &Map3d, red: f32, green: f32, blue: f32) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = selectPlanet)]
    pub fn select_planet(this: &Map3d, index: Option<usize>) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = startAt)]
    pub fn start_at(this: &Map3d, index: usize) -> Result<(), JsValue>;
}

/// A field of an object from JavaScript, or `undefined`.
pub fn field(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or_default()
}

pub fn wants_calm() -> bool {
    let query = window().match_media("(prefers-reduced-motion: reduce)");
    query.ok().flatten().is_some_and(|query| query.matches())
}
