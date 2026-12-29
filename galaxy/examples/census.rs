//! Counts every star system of the galaxy, one cube after another. Nothing is estimated.
//!
//! `cargo run -p galaxy --release --example census`
//!
//! With a number such as `50` at the end, it counts one in 50 parts, chosen at random, and
//! multiplies the result.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Instant,
};

use galaxy::{
    address::{Cell, DEEPEST},
    shape::Shape,
    stars::number,
};

fn main() {
    let shape = Shape::new();
    let started = Instant::now();
    // Large cubes first, in one go. The cubes of level 6 are then shared out.
    let mut counts = [0_u64; 14];
    let mut shares = vec![Cell::ALL];
    for count in &mut counts[..6] {
        *count = shares
            .iter()
            .map(|cell| u64::from(number(&shape, *cell)))
            .sum();
        let parts = shares.iter().flat_map(|cell| cell.parts());
        shares = parts.filter(|part| shape.most(*part) > 0.0).collect();
    }
    let one_in: u64 = std::env::args()
        .nth(1)
        .map_or(1, |text| text.parse().expect("a number"));
    let next = AtomicU64::new(0);
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let (shape, shares, next) = (&shape, &shares, &next);
    let (cubes, found) = thread::scope(|scope| {
        let work = move || {
            let (mut cubes, mut counts) = (0_u64, [0_u64; 14]);
            while let Some(cell) = shares.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
                if cell.seed() % one_in == 0 {
                    walk(shape, *cell, &mut counts, &mut cubes);
                }
            }
            (cubes, counts)
        };
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let parts = threads
            .into_iter()
            .map(|one| one.join().expect("a thread stopped"));
        parts.fold((0, [0; 14]), |(cubes, sum), (more, counts)| {
            (
                cubes + more,
                std::array::from_fn(|level| sum[level] + counts[level]),
            )
        })
    });
    let seconds = started.elapsed().as_secs_f64();
    for (level, count) in counts.iter_mut().enumerate() {
        *count += found[level] * one_in;
        println!(
            "level {level:2}, {:6} light years: {count:>15}",
            1 << (17 - level)
        );
    }
    let all: u64 = counts.iter().sum();
    println!("{all} star systems in {} cubes", cubes * one_in);
    println!("counted one in {one_in}, {seconds:.1} seconds on {threads} threads");
}

fn walk(shape: &Shape, cell: Cell, counts: &mut [u64; 14], cubes: &mut u64) {
    if shape.most(cell) <= 0.0 {
        return;
    }
    *cubes += 1;
    counts[usize::from(cell.level())] += u64::from(number(shape, cell));
    if cell.level() < DEEPEST {
        for part in cell.parts() {
            walk(shape, part, counts, cubes);
        }
    }
}
