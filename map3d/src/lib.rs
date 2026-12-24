//! Mimir's 3D star map.
//!
//! Everything except [`web`] is plain logic that runs, and is tested, without a browser.

pub mod camera;
pub mod gesture;
pub mod map;
pub mod noise;
pub mod pace;
pub mod scene;
pub mod sphere;
pub mod surface;

#[cfg(target_arch = "wasm32")]
mod web;
