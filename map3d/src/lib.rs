//! Mimir's 3D star map.
//!
//! Everything except [`web`] is plain logic that runs, and is tested, without a browser.

pub mod camera;
pub mod fleet;
pub mod gesture;
pub mod grit;
pub mod hull;
pub mod look;
pub mod map;
pub mod names;
pub mod orbit;
pub mod pace;
pub mod scene;

#[cfg(target_arch = "wasm32")]
pub mod gl;
#[cfg(all(target_arch = "wasm32", feature = "page"))]
mod web;
