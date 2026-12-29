//! Finds the stars that the landmarks of a setting are at, and writes the setting with them:
//! `cargo run --release -p galaxy --example settle < layout.json > setting.json`
//!
//! The app does the same when a player imports a setting.

use std::io::{stdin, stdout};

use galaxy::{setting::Setting, shape::Shape, sight::nearest};
use glam::DVec3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let setting: Setting = serde_json::from_reader(stdin())?;
    let shape = Shape::new();
    let setting = setting
        .settled(|at| nearest(&shape, DVec3::new(at.x.into(), 0.0, at.y.into())))?
        .checked()?;
    // The lines are what the page of the galaxy takes on its own.
    if std::env::args().any(|one| one == "--lines") {
        println!("{}", setting.to_lines());
        return Ok(());
    }
    serde_json::to_writer(stdout(), &setting)?;
    println!();
    Ok(())
}
