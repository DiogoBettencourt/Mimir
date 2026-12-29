//! Measures how fast the galaxy is made, on one thread.
//!
//! `cargo run -p galaxy --release --example speed`

use std::{hint::black_box, time::Instant};

use galaxy::{
    address::{Address, Cell},
    shape::Shape,
    stars::{find, stars},
};
use glam::DVec3;

fn main() {
    let started = Instant::now();
    let shape = Shape::new();
    println!(
        "map of the galaxy: {:.1} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    for (name, place) in [
        ("near the middle", DVec3::new(900.0, 40.0, -300.0)),
        ("in an arm", DVec3::new(-20_000.0, 10.0, 9_000.0)),
    ] {
        for level in [4, 7, 9, 10, 11, 13] {
            let Some(cell) = Cell::around(level, place) else {
                continue;
            };
            let (mut cubes, mut count, mut sum) = (0_u32, 0_u64, 0_u32);
            let started = Instant::now();
            while started.elapsed().as_millis() < 150 {
                for _ in 0..20 {
                    stars(&shape, black_box(cell), |_, star| {
                        count += 1;
                        sum = sum.wrapping_add(star.0[0] ^ star.0[1]);
                    });
                    cubes += 1;
                }
            }
            black_box(sum);
            let seconds = started.elapsed().as_secs_f64();
            println!(
                "{name}, level {level:2}: {:5} systems a cube, {:6.1} million a second",
                count / u64::from(cubes),
                count as f64 / seconds / 1e6
            );
        }
    }
    let cell = Cell::around(13, DVec3::new(900.0, 40.0, -300.0)).expect("inside the galaxy");
    let started = Instant::now();
    for index in 0..10_000_000_u32 {
        let index = index as u16 & 0xFF;
        black_box(find(&shape, black_box(Address { cell, index })));
    }
    let each = started.elapsed().as_secs_f64() * 1e9 / 1e7;
    println!("one system by its address: {each:.0} ns");
}
