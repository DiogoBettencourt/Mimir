//! What [`index.html`](../index.html) shows before the app is there: the first page.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// Takes that away. Until then, nothing of the app shows.
    #[wasm_bindgen(js_name = takeOver)]
    pub fn take_over();
    /// Keeps the first page as it is now for the next visit.
    #[wasm_bindgen(js_name = savePage)]
    pub fn save_page();
    /// Forgets it, for a player who signs out.
    #[wasm_bindgen(js_name = forgetPage)]
    pub fn forget_page();
}
