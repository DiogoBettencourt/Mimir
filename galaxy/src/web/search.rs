//! The search for a page. It works without a view, so a worker can run it.

use std::sync::Arc;

use wasm_bindgen::prelude::*;

use crate::{
    search::{self, Wish},
    setting::Setting,
    shape::Shape,
};

#[wasm_bindgen]
pub struct Search(search::Search);

#[wasm_bindgen]
impl Search {
    /// Looks for the closest `count` systems. Takes the lines of [`Setting::to_lines`] and of
    /// [`Wish::to_line`].
    #[wasm_bindgen(constructor)]
    pub fn new(setting: &str, wish: &str, count: usize) -> Result<Self, JsValue> {
        thread_local! {
            /// It takes longer to make than most searches.
            static SHAPE: Arc<Shape> = Arc::new(Shape::new());
        }
        let shape = SHAPE.with(Arc::clone);
        let setting = Arc::new(Setting::from_lines(setting));
        let wish = Wish::from_line(wish).ok_or("This is not a wish.")?;
        Ok(Self(search::Search::new(shape, setting, wish, count)))
    }

    /// Looks at about this many more systems. Returns whether the search is over.
    pub fn step(&mut self, count: u32) -> bool {
        self.0.step(count.into())
    }

    /// The addresses of what it has found so far, with spaces between them. Those of planets if
    /// the name asks for one.
    pub fn found(&self) -> String {
        let found = self.0.found();
        let found = found.iter().map(ToString::to_string);
        found.collect::<Vec<_>>().join(" ")
    }

    /// How far it has looked at everything, in light years, or nothing if that is everywhere.
    pub fn reached(&self) -> Option<f64> {
        self.0.reached()
    }

    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }
}
