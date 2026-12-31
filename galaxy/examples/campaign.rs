//! Plays many campaigns with the real rules, to see whether they are fun: whether a leader runs
//! away, how often planets change hands, and how long it takes until someone holds a system.
//!
//! `cargo run --release -p galaxy --example campaign`

use galaxy::{
    exact::mix,
    place::Place,
    war::{Deed, Entry, Side, War},
};

/// Half a year with two or three games a week.
const GAMES: usize = 65;
const CAMPAIGNS: u64 = 2000;

struct Dice(u64);

impl Dice {
    fn below(&mut self, number: usize) -> usize {
        self.0 = mix(self.0);
        (self.0 >> 33) as usize % number
    }

    fn chance(&mut self, share: f64) -> bool {
        self.below(1 << 20) as f64 / f64::from(1 << 20) < share
    }
}

#[derive(Default)]
struct Sum {
    taken: usize,
    flipped: usize,
    systems: usize,
    lost: usize,
    first: usize,
    never: usize,
    leads: usize,
    ahead: usize,
    best: usize,
    all: usize,
}

/// `skill` is the chance of player 0 to win against anyone, and `bold` how often the player who
/// chooses attacks a planet of the other one.
fn campaign(seed: u64, players: usize, skill: f64, bold: f64, sum: &mut Sum) {
    let mut dice = Dice(mix(seed) ^ 7);
    let mut war = War::default();
    let names: Vec<String> = (0..players).map(|one| one.to_string()).collect();
    let mut leader = None;
    let mut first = None;
    for game in 0..GAMES {
        let one = dice.below(players);
        let other = (one + 1 + dice.below(players - 1)) % players;
        let pair = [&names[one], &names[other]].map(String::as_str);
        let chooser = war
            .chooser(pair[0], pair[1])
            .unwrap_or(pair[dice.below(2)])
            .to_owned();
        let rival = if pair[0] == chooser { pair[1] } else { pair[0] };
        // Everyone fights at home for as long as something is left there to fight for.
        let system = war.home();
        let planets = 1..=war.system(system).planets.len() as u8;
        let places = planets.map(|planet| Place {
            system,
            planet: Some(planet),
        });
        let held = |place: &Place| war.claim(*place).map(|claim| claim.holder.player.clone());
        let attack: Vec<Place> = places
            .clone()
            .filter(|one| held(one).as_deref() == Some(rival))
            .collect();
        let free: Vec<Place> = places.clone().filter(|one| held(one).is_none()).collect();
        let own: Vec<Place> = places
            .filter(|one| held(one).as_deref() == Some(&chooser))
            .collect();
        // A siege that already has a win goes on.
        let started = attack.iter().find(|one| {
            let siege = war.claim(**one).and_then(|claim| claim.siege.as_ref());
            siege.is_some_and(|(attacker, _)| *attacker == chooser)
        });
        let list = if !attack.is_empty() && (free.is_empty() || dice.chance(bold)) {
            &attack
        } else if !free.is_empty() {
            &free
        } else {
            &own
        };
        let place = match started {
            Some(place) => *place,
            None if list.is_empty() => continue,
            None => list[dice.below(list.len())],
        };
        let share = match (one, other) {
            (0, _) => skill,
            (_, 0) => 1.0 - skill,
            _ => 0.5,
        };
        let winner = match dice.chance(0.08) {
            true => None,
            false => Some(u8::from(!dice.chance(share))),
        };
        let sides = pair.map(|player| Side {
            player: player.into(),
            team: "team".into(),
        });
        war.can_plan(&chooser, place, pair)
            .expect("the rules allow it");
        let deed = Deed::Fight {
            battle: game.to_string(),
            place,
            sides,
            winner,
        };
        war.add(&Entry {
            number: game as u32 + 1,
            campaign: String::new(),
            player: pair[0].into(),
            at: 0,
            deed,
        });
        let last = war.games.last().unwrap();
        sum.taken += usize::from(last.taken);
        sum.flipped += usize::from(last.taken && last.before.is_some());
        if let Some([before, _]) = &last.system {
            sum.systems += 1;
            sum.lost += usize::from(before.is_some());
            first.get_or_insert(game + 1);
        }
        let most = names.iter().max_by_key(|one| war.planets(one)).unwrap();
        let held = war.planets(most);
        let alone = names.iter().filter(|one| war.planets(one) == held).count() == 1;
        if alone && leader.as_ref() != Some(most) {
            sum.leads += usize::from(leader.is_some());
            leader = Some(most.clone());
        }
    }
    sum.ahead += usize::from(leader.as_deref() == Some("0"));
    sum.best += names.iter().map(|one| war.planets(one)).max().unwrap();
    sum.all += names.iter().map(|one| war.planets(one)).sum::<usize>();
    match first {
        Some(first) => sum.first += first,
        None => sum.never += 1,
    }
}

fn main() {
    let planets = {
        let war = War::default();
        war.system(war.home()).planets.len()
    };
    println!("{CAMPAIGNS} campaigns of {GAMES} games in a home system of {planets} planets");
    println!(
        "players skill bold | taken flipped/planet games-to-first-system never | system lost | lead changes, 0 ahead, best share"
    );
    for players in 2..=4 {
        for (skill, bold) in [(0.5, 0.2), (0.5, 0.5), (0.5, 0.9), (0.65, 0.5), (0.8, 0.5)] {
            let mut sum = Sum::default();
            for seed in 0..CAMPAIGNS {
                campaign(seed * 31 + players as u64, players, skill, bold, &mut sum);
            }
            let mean = |number: usize| number as f64 / CAMPAIGNS as f64;
            println!(
                "{players:7} {skill:5} {bold:4} | {:5.1} {:5.1} {:5.1} {:4.0}% | {:4.1} | {:4.1} {:4.0}% {:4.0}%",
                mean(sum.taken),
                mean(sum.flipped) / planets as f64,
                sum.first as f64 / (CAMPAIGNS as usize - sum.never).max(1) as f64,
                100.0 * mean(sum.never),
                mean(sum.lost),
                mean(sum.leads),
                100.0 * mean(sum.ahead),
                100.0 * sum.best as f64 / sum.all.max(1) as f64,
            );
        }
    }
}
