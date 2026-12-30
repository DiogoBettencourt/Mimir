//! What each frame costs while the view moves fast: on flights, dragged by hand, and with a wheel.
//! Nothing is drawn. The slowest frames count here, because those are the ones that people notice.
//!
//! `cargo run -p galaxy --release --example rush`

use std::time::Instant;

use galaxy::{
    camera::Screen,
    gesture::Gesture,
    pool::Pool,
    shape::Shape,
    sight::{Sight, nearest},
    voyage::Voyage,
};
use glam::{DVec3, Vec2};

const FRAME: f64 = 1.0 / 60.0;

type Run = fn(&mut Ride);

struct Ride<'a> {
    shape: &'a Shape,
    pool: Pool,
    sight: Sight,
    voyage: Voyage,
    allowance: u64,
    count: usize,
    /// Milliseconds for each frame, and for choosing the stars that get a name.
    frames: Vec<f64>,
    names: Vec<f64>,
    missing: usize,
}

impl Ride<'_> {
    fn frame(&mut self) {
        self.voyage.advance(FRAME);
        let camera = self.voyage.camera();
        let started = Instant::now();
        let look = self
            .sight
            .look(&camera, self.shape, &mut self.pool, self.allowance);
        self.missing += usize::from(look.0.missing);
        self.frames.push(started.elapsed().as_secs_f64() * 1e3);
        if self.frames.len().is_multiple_of(20) {
            let started = Instant::now();
            let named = self
                .sight
                .brightest(&camera, self.shape, &self.pool, self.count, 24.0);
            std::hint::black_box(named);
            self.names.push(started.elapsed().as_secs_f64() * 1e3);
        }
    }

    fn fly(&mut self) {
        for (x, z) in [
            (-20_000.0, 9_000.0),
            (15_000.0, -22_000.0),
            (3_000.0, 1_000.0),
            (-9_000.0, -30_000.0),
        ] {
            let star = nearest(self.shape, DVec3::new(x, 0.0, z)).expect("there are stars");
            self.voyage.visit(star, 9.0);
            while self.voyage.is_flying() {
                self.frame();
            }
        }
    }

    /// Across most of the screen in a third of a second, and back, from closer each time.
    fn drag(&mut self) {
        let size = self.voyage.screen.size;
        for _ in 0..7 {
            for way in [1.0, -1.0, 1.0] {
                let step = size * Vec2::new(0.04 * way, 0.01);
                for index in 0..20 {
                    let from = size * Vec2::new(0.5 - 0.4 * way, 0.4) + step * index as f32;
                    self.voyage.follow(Gesture::Move(from, from + step));
                    self.frame();
                }
            }
            self.voyage.zoom(0.35, size / 2.0);
        }
    }

    /// Twenty steps of a wheel each second, all the way in and out again.
    fn wheel(&mut self) {
        let place = self.voyage.screen.size * 0.43;
        for factor in [0.787, 1.27] {
            for _ in 0..42 {
                self.voyage.glide(factor, place);
                for _ in 0..3 {
                    self.frame();
                }
            }
        }
    }
}

fn main() {
    let shape = Shape::new();
    // The same limits as in web/mod.rs.
    for (name, budget, blocks, allowance, count, size) in [
        ("computer", 250_000, 12_288, 250_000, 16, (1920.0, 1080.0)),
        ("phone", 90_000, 4096, 100_000, 9, (412.0, 915.0)),
    ] {
        println!("{name}                  half below    95%    99%    slowest   stars missing in");
        let rides: [(&str, Run); 3] = [
            ("flights", |ride| ride.fly()),
            ("dragging", |ride| ride.drag()),
            ("a wheel", |ride| ride.wheel()),
        ];
        for (what, run) in rides {
            let screen = Screen {
                size: size.into(),
                covered: [0.0; 4],
            };
            let mut ride = Ride {
                shape: &shape,
                pool: Pool::new(blocks),
                sight: Sight::new(budget),
                voyage: Voyage::new(screen, false),
                allowance,
                count,
                frames: Vec::new(),
                names: Vec::new(),
                missing: 0,
            };
            // Until the first picture is complete.
            for _ in 0..200 {
                let camera = ride.voyage.camera();
                ride.sight
                    .look(&camera, &shape, &mut ride.pool, u64::MAX / 2);
            }
            run(&mut ride);
            for (part, times) in [("", &mut ride.frames), (", names", &mut ride.names)] {
                times.sort_by(f64::total_cmp);
                let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
                println!(
                    "  {:20} {:8.2} {:8.2} {:6.2} {:7.2} ms   {}",
                    format!("{what}{part}"),
                    at(0.5),
                    at(0.95),
                    at(0.99),
                    at(1.0),
                    match part {
                        "" => format!("{} of {} frames", ride.missing, times.len()),
                        _ => String::new(),
                    }
                );
            }
        }
    }
}
