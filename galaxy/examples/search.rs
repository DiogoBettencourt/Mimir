//! Measures how long it takes to find systems by their name and by what they are like.
//!
//! `cargo run -p galaxy --release --example search`

use std::{sync::Arc, time::Instant};

use galaxy::{
    search::{Search, Wish},
    setting::Setting,
    shape::Shape,
    sight::nearest,
    stars::position,
};
use glam::DVec3;
use shared::PlanetKind;

fn main() {
    let shape = Arc::new(Shape::new());
    let setting = Setting::standard();
    let wish = |name: &str| Wish {
        name: name.to_owned(),
        ..Wish::default()
    };
    let last = setting.zones.last().map(|zone| zone.name.clone());
    let nearby = |from: DVec3| {
        let system = nearest(&shape, from).expect("the galaxy is full of stars");
        setting.system_name(system)
    };
    let whole = nearby(DVec3::new(-30_000.0, 10.0, 21_000.0));
    let wishes = [
        ("anything", wish("")),
        ("the beginning of a name", wish("vor")),
        ("a whole word", wish("Kelmor")),
        ("a whole name", wish(&whole)),
        (
            "all but its last two letters",
            wish(&whole[..whole.len() - 2]),
        ),
        ("one of its planets", wish(&format!("{whole} III"))),
        (
            "7 planets, one of them a forge",
            Wish {
                kind: Some(PlanetKind::Forge),
                planets: Some(7),
                ..Wish::default()
            },
        ),
        (
            "in a zone",
            Wish {
                zone: last,
                ..Wish::default()
            },
        ),
        ("no such name", wish("xyzzy")),
    ];
    for (place, from) in [
        ("near the middle", DVec3::new(900.0, 40.0, -300.0)),
        ("in an arm", DVec3::new(-20_000.0, 10.0, 9_000.0)),
        ("at the rim", DVec3::new(41_000.0, 10.0, 9_000.0)),
    ] {
        println!("{place}");
        for (what, wish) in wishes.clone() {
            let wish = Wish { from, ..wish };
            let started = Instant::now();
            let mut search = Search::new(shape.clone(), setting.clone(), wish, 30);
            let ready = started.elapsed().as_secs_f64() * 1e3;
            while !search.step(100_000) && started.elapsed().as_secs() < 5 {}
            let time = started.elapsed().as_secs_f64() * 1e3;
            let found = search.found();
            let first = found.first().map(|one| position(one.system).distance(from));
            println!(
                "  {what:31} {time:8.1} ms, of them {ready:4.1} to begin; {:11} systems, {:2} found, the first {:7.0} light years away",
                search.seen(),
                found.len(),
                first.unwrap_or(f64::NAN),
            );
        }
    }
}
