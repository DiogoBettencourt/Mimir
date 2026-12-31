//! What it takes to show the war as it was after a game.
//!
//! `cargo run -p galaxy --release --example replay`

use std::{hint::black_box, time::Instant};

use galaxy::{
    exact::mix,
    place::Place,
    replay::Moment,
    war::{Deed, Entry, Side, War},
};

/// Players and systems that the games are spread over.
const PLAYERS: u64 = 4;
const SYSTEMS: u64 = 40;

fn main() {
    println!("games | the whole campaign | one moment | all moments of the replay");
    for games in [20_u32, 200, 2000] {
        let home = War::default().home();
        let entries: Vec<_> = (0..games)
            .map(|game| {
                let dice = mix(u64::from(game));
                let mut system = home;
                system.index = (dice % SYSTEMS) as u16;
                let one = (dice >> 20) % PLAYERS;
                let other = (one + 1 + (dice >> 30) % (PLAYERS - 1)) % PLAYERS;
                let deed = Deed::Fight {
                    battle: game.to_string(),
                    place: Place {
                        system,
                        planet: Some((dice >> 40) as u8 % 3 + 1),
                    },
                    sides: [one, other].map(|player| Side {
                        player: player.to_string(),
                        team: format!("team of {player}"),
                    }),
                    winner: Some((dice >> 50) as u8 % 2),
                };
                Entry {
                    number: game + 1,
                    campaign: String::new(),
                    player: one.to_string(),
                    at: i64::from(game),
                    deed,
                }
            })
            .collect();
        let war = War::of("", &entries);
        let time = |times: u32, run: &dyn Fn()| {
            let started = Instant::now();
            (0..times).for_each(|_| run());
            started.elapsed().as_secs_f64() * 1e6 / f64::from(times)
        };
        let whole = time(20, &|| drop(black_box(War::of("", &entries))));
        let moment = time(200, &|| drop(black_box(Moment::after(&war.games))));
        let all = time(1, &|| {
            for step in 0..=war.games.len() {
                black_box(Moment::after(&war.games[..step]));
            }
        });
        println!("{games:5} | {whole:15.1} µs | {moment:7.1} µs | {all:12.1} µs");
    }
}
