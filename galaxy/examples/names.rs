//! Shows some names, how fast they are made, and how fast a name leads back to its system.
//!
//! `cargo run -p galaxy --release --example names`

use std::{hint::black_box, time::Instant};

use galaxy::{
    address::{Address, Cell},
    names::{find, system},
    ranks::{Class, address, count},
    sounds::Sound,
};
use glam::DVec3;

fn main() {
    let started = Instant::now();
    for class in [Class::Great, Class::Bright, Class::Faint] {
        println!(
            "{class:?}: {:.2} million numbers",
            count(class) as f64 / 1e6
        );
    }
    let begin = started.elapsed().as_secs_f64() * 1e3;
    println!("To begin: {begin:.1} ms");
    for sound in Sound::ALL {
        for class in [Class::Great, Class::Bright, Class::Faint] {
            let names = (0..7).filter_map(|one| address(class, count(class) / 7 * one + 99));
            let names: Vec<_> = names.map(|one| system(one, sound)).collect();
            println!("{sound:?}, {class:?}: {}", names.join(", "));
        }
    }
    let cell = Cell::around(13, DVec3::new(900.0, 40.0, -300.0)).expect("inside the galaxy");
    let addresses = (0..1000).map(|index| Address { cell, index });
    let names: Vec<_> = addresses
        .clone()
        .map(|one| system(one, Sound::Solemn))
        .collect();
    let time = |what: &str, run: &mut dyn FnMut()| {
        let started = Instant::now();
        (0..200).for_each(|_| run());
        println!(
            "{what}: {:.2} µs",
            started.elapsed().as_secs_f64() * 1e6 / 200.0 / 1000.0
        );
    };
    time("one name", &mut || {
        addresses
            .clone()
            .for_each(|one| _ = black_box(system(one, Sound::Solemn)));
    });
    time("one system by its name", &mut || {
        names.iter().for_each(|one| _ = black_box(find(one)))
    });
}
