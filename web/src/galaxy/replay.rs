//! Plays the war back, game by game: a slider next to the view, which shows who held what then and
//! goes to where each game was. Without the view, a list of what changed.

use super::{Flag, colour, held, outcome};
use crate::campaign::Open;
use crate::components::{BACK, Icon, NEXT};
use crate::games;
use ::galaxy::replay::Moment;
use ::galaxy::war::Fought;
use leptos::prelude::*;
use leptos_router::components::A;
use shared::Battle;
use std::time::Duration;

/// How long each game shows, in seconds: less when there are many, so that the whole war takes
/// about as long as someone likes to watch.
const WHOLE: f64 = 100.0;
const EACH: (f64, f64) = (2.4, 4.2);

/// The report of a game that counts.
fn report(open: Open, fought: &Fought) -> Option<Battle> {
    open.battles.with(|battles| {
        let mut battles = battles.iter();
        battles.find(|battle| battle.id == fought.battle).cloned()
    })
}

#[component]
pub fn Replay() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    Effect::new(move |_| open.set_title("Replay"));
    let any = Memo::new(move |_| galaxy.war.with(|war| !war.games.is_empty()));
    view! {
        <article class="replay">
            {move || match (any.get(), galaxy.flat.get()) {
                (false, _) => view! {
                    <h1>"Replay"</h1>
                    <p class="lead">"There is nothing to replay yet. It starts with the first game that another player confirms."</p>
                    <div class="doit"><A href=open.address("/record") attr:class="button main">"Record a game"</A></div>
                }.into_any(),
                (true, false) => view! { <Player /> }.into_any(),
                (true, true) => view! { <Changes /> }.into_any(),
            }}
        </article>
    }
}

/// The slider and its buttons, and what happened in the game that shows.
#[component]
fn Player() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let step = galaxy.step;
    let last = Memo::new(move |_| galaxy.war.with(|war| war.games.len()));
    let playing = RwSignal::new(false);
    let go = move |to: usize| {
        let game = galaxy.war.with_untracked(|war| {
            let fought = war.games.get(to.checked_sub(1)?)?;
            Some(fought.battle.clone())
        });
        galaxy.moment.set(game);
    };
    let by_hand = move |to: usize| {
        playing.set(false);
        go(to);
    };

    let waiting = StoredValue::new(None::<TimeoutHandle>);
    let stop = move || {
        if let Some(Some(waiting)) = waiting.try_update_value(Option::take) {
            waiting.clear();
        }
    };
    Effect::new(move |_| {
        stop();
        let (step, last) = (step.get(), last.get());
        if !playing.get() {
            return;
        }
        if step >= last {
            return playing.set(false);
        }
        let each = (WHOLE / last as f64).clamp(EACH.0, EACH.1);
        let next = move || match document().hidden() {
            true => playing.set(false),
            false => go(step + 1),
        };
        let handle = set_timeout_with_handle(next, Duration::from_secs_f64(each));
        waiting.set_value(handle.ok());
    });
    on_cleanup(stop);
    let play = move |_| {
        let (now, last) = (step.get_untracked(), last.get_untracked());
        match (playing.get_untracked(), now) {
            (true, _) => playing.set(false),
            (false, now) => {
                playing.set(true);
                go(if now >= last { 0 } else { now + 1 });
            }
        }
    };

    // The game that shows, and the player who took something with each of them.
    let fought = Memo::new(move |_| {
        let step = step.get().checked_sub(1)?;
        galaxy.war.with(|war| war.games.get(step).cloned())
    });
    let title = Memo::new(move |_| {
        let battle = fought.with(|fought| report(open, fought.as_ref()?));
        battle.map(|battle| games::result(open, &battle))
    });
    let said = move || match title.get() {
        Some(title) => format!("Game {} of {}: {title}", step.get(), last.get()),
        None => "Before the first game".to_owned(),
    };
    let marks = move || {
        let marks = galaxy.war.with(|war| {
            let marks = war.games.iter().map(|game| {
                let winner = game.winner().filter(|_| game.taken);
                winner.map(|winner| colour(open, &winner.player))
            });
            marks.collect::<Vec<_>>()
        });
        let all = marks.len();
        let marks = marks.into_iter().zip(1..).map(|(colour, game)| {
            let left = format!("{}%", 100.0 * game as f64 / all as f64);
            view! { <i style:left=left style:--by=colour></i> }
        });
        marks.collect_view()
    };
    view! {
        <div class="player">
            <button type="button" class="tool" aria-label="One game back" disabled=move || step.get() == 0
                on:click=move |_| by_hand(step.get_untracked().saturating_sub(1))><Icon path=BACK /></button>
            <button type="button" class="main" on:click=play>{move || if playing.get() { "Pause" } else { "Play" }}</button>
            <button type="button" class="tool" aria-label="One game on" disabled=move || { step.get() >= last.get() }
                on:click=move |_| by_hand(step.get_untracked() + 1)><Icon path=NEXT /></button>
            <div class="slide">
                <input type="range" min="0" max=last step="1" aria-label="Game" aria-valuetext=said
                    prop:value=move || step.get().to_string()
                    on:input:target=move |event| by_hand(event.target().value().parse().unwrap_or_default()) />
                <div class="taken" aria-hidden="true">{marks}</div>
            </div>
        </div>
        <div class="event" aria-live="polite">
            {move || {
                let now = fought.get();
                match now.and_then(|fought| Some((report(open, &fought)?, fought.at))) {
                    Some((battle, at)) => event(open, &battle, at, step.get(), last.get()).into_any(),
                    None => view! {
                        <p class="kind">"Before the first game"</p>
                        <h1>"The war so far"</h1>
                        <p class="lead">"Nobody holds anything yet."</p>
                    }.into_any(),
                }
            }}
        </div>
        <Standings />
    }
}

fn event(open: Open, battle: &Battle, at: i64, step: usize, last: usize) -> impl IntoView + use<> {
    let winner = battle.winner().map(str::to_owned);
    view! {
        <p class="kind"><Flag of=winner />{format!("Game {step} of {last}, {}", games::day(at))}</p>
        <h1>{games::result(open, battle)}</h1>
        <p class="lead">{outcome(open, battle)}</p>
        <p class="more"><A href=open.address(&format!("/games/{}", battle.id))>"Read the report"</A></p>
    }
}

/// How much everyone held then.
#[component]
fn Standings() -> impl IntoView {
    let open = expect_context::<Open>();
    let rows = move || {
        let step = open.galaxy.step.get();
        let players = open.details.with(|details| details.players.clone());
        open.galaxy.war.with(|war| {
            let moment = Moment::after(&war.games[..step.min(war.games.len())]);
            let rows = players.into_iter().map(|player| {
                let (planets, systems) = moment.held(&player.id);
                view! {
                    <li class="row">
                        <Flag of=Some(player.id) />
                        <span><b>{player.name}</b><small>{held(planets, systems)}</small></span>
                    </li>
                }
            });
            rows.collect_view()
        })
    };
    view! { <ul class="standings">{rows}</ul> }
}

/// What every game changed, from the start.
#[component]
fn Changes() -> impl IntoView {
    let open = expect_context::<Open>();
    let rows = move || {
        let games = open.galaxy.war.with(|war| war.games.clone());
        let rows = games.iter().filter_map(|fought| {
            let battle = report(open, fought)?;
            let about = format!("{}. {}", games::day(fought.at), outcome(open, &battle));
            Some(view! {
                <li>
                    <A href=open.address(&format!("/games/{}", battle.id)) attr:class="row">
                        <Flag of=battle.winner().map(str::to_owned) />
                        <span><b>{games::result(open, &battle)}</b><small>{about}</small></span>
                    </A>
                </li>
            })
        });
        rows.collect_view()
    };
    view! {
        <h1>"Replay"</h1>
        <p class="lead">"What every game changed, from the start."</p>
        <ol class="changes">{rows}</ol>
    }
}
