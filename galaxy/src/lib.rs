//! Mimir's galaxy: hundreds of billions of star systems, none of which is stored.
//!
//! Every system comes from its address and one seed, the same on every device, so only what is in
//! view is ever made. Everything except [`web`] runs, and is tested, without a browser.

pub mod address;
pub mod camera;
pub mod exact;
pub mod gesture;
pub mod kind;
pub mod names;
pub mod orrery;
pub mod place;
pub mod planets;
pub mod pool;
pub mod ranks;
pub mod replay;
pub mod search;
pub mod setting;
pub mod shape;
pub mod sight;
pub mod sounds;
pub mod stars;
pub mod voyage;
pub mod war;

#[cfg(all(target_arch = "wasm32", feature = "page"))]
mod web;
