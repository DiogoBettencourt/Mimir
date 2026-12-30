//! What each frame costs while the view falls from the whole galaxy to one star, without drawing.
//!
//! `cargo run -p galaxy --release --example zoom`

use std::time::Instant;

use galaxy::{
    camera::{Camera, Screen, View},
    pool::Pool,
    shape::Shape,
    sight::Sight,
};
use glam::{DVec3, Vec2};

fn main() {
    let shape = Shape::new();
    let screen = Screen {
        size: Vec2::new(1920.0, 1080.0),
        covered: [0.0; 4],
    };
    for (name, budget, blocks, allowance) in [
        ("computer", 250_000, 12_288, 250_000),
        ("phone", 90_000, 4096, 100_000),
    ] {
        let mut pool = Pool::new(blocks);
        let mut sight = Sight::new(budget);
        let mut distance = 120_000.0;
        let mut frame = 0_u32;
        let mut times = Vec::new();
        println!("{name}, {budget} stars wanted");
        println!(
            "  light years  reach   looked    cubes   stars drawn   made in this step   slowest frame"
        );
        while distance > 0.01 {
            let (mut slowest, before, mut last) = (0.0_f64, pool.total, None);
            // Five seconds for the whole way, at 60 frames per second.
            for _ in 0..20 {
                let view = View {
                    focus: DVec3::new(-20_000.0, 0.0, 9_000.0),
                    distance,
                    yaw: 0.6 + frame as f32 * 0.004,
                    pitch: 0.7,
                };
                let started = Instant::now();
                let camera = Camera::new(&view, screen);
                let (cost, _) = sight.look(&camera, &shape, &mut pool, allowance);
                let time = started.elapsed().as_secs_f64() * 1e3;
                slowest = slowest.max(time);
                times.push(time);
                last = Some(cost);
                distance *= 0.947;
                frame += 1;
            }
            let cost = last.expect("there were frames");
            println!(
                "  {distance:11.2} {:6.1} {:8} {:8} {:13} {:19} {slowest:12.2} ms",
                sight.reach,
                cost.looked,
                cost.cubes,
                cost.stars,
                pool.total - before
            );
        }
        times.sort_by(f64::total_cmp);
        println!(
            "  {} systems made in {frame} frames, {:.2} ms a frame, half below {:.2} ms, {:.1} MB",
            pool.total,
            times.iter().sum::<f64>() / f64::from(frame),
            times[times.len() / 2],
            pool.bytes() as f64 / 1e6
        );
    }
}
