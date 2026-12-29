//! Plays the war back as a short film over the whole view: most games pass quickly, and the turning
//! points get a title and a closer look. Without the view, a list of what changed.

use super::{Flag, Galaxy, colour, is_me, name_of, named, outcome, system_of};
use crate::campaign::Open;
use crate::components::{BACK, Icon, NEXT, PAUSE, PLAY, count};
use crate::games;
use crate::map3d::wants_calm;
use ::galaxy::replay::{Moment, Turn, battlefields, most_fought, most_taken, turns};
use ::galaxy::war::Fought;
use leptos::prelude::*;
use leptos_router::components::A;
use shared::Battle;
use std::time::Duration;

/// How long the film may take, in seconds. A longer war plays faster, down to this part of the time.
const WHOLE: f64 = 100.0;
const FASTEST: f64 = 0.5;
/// How long the title before the first game shows.
const OPENING: f64 = 3.2;

/// How long a game shows, in seconds.
fn beat(turns: bool, taken: bool, among_planets: bool) -> f64 {
    // Among planets, the view goes to another one for most games.
    let more = if among_planets { 1.8 } else { 0.0 };
    match (turns, taken) {
        (true, _) => 5.2,
        (false, true) => 2.3 + more,
        (false, false) => 1.7 + more,
    }
}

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

/// The film of the war: titles over the view, how much everyone holds, and the controls.
#[component]
fn Player() -> impl IntoView {
    let open = expect_context::<Open>();
    let Galaxy {
        war,
        step,
        moment,
        playing,
        ended,
        ready,
        ..
    } = open.galaxy;
    let last = Memo::new(move |_| war.with(|war| war.games.len()));
    let turning = Memo::new(move |_| war.with(|war| turns(&war.games)));
    let go = move |to: usize| {
        let game = war.with_untracked(|war| {
            let fought = war.games.get(to.checked_sub(1)?)?;
            Some(fought.battle.clone())
        });
        batch(move || {
            ended.set(false);
            moment.set(game);
        });
    };
    let by_hand = move |to: usize| {
        playing.set(false);
        go(to);
    };
    // Someone who comes back from a report is still at its game.
    ended.set(false);
    playing.set(moment.with_untracked(Option::is_none) && !wants_calm());

    // All beats together, to play a long war faster.
    let pace = Memo::new(move |_| {
        let taken = war.with(|war| war.games.iter().map(|game| game.taken).collect::<Vec<_>>());
        let among_planets = open.galaxy.place.with(Option::is_some);
        let beats = turning.with(|turning| {
            let beats = turning.iter().zip(taken);
            beats
                .map(|(turn, taken)| beat(turn.is_some(), taken, among_planets))
                .collect::<Vec<_>>()
        });
        let faster = (WHOLE / beats.iter().sum::<f64>()).clamp(FASTEST, 1.0);
        beats
            .into_iter()
            .map(|beat| beat * faster)
            .collect::<Vec<_>>()
    });
    let waiting = StoredValue::new(None::<TimeoutHandle>);
    let stop = move || {
        if let Some(Some(waiting)) = waiting.try_update_value(Option::take) {
            waiting.clear();
        }
    };
    Effect::new(move |before: Option<Option<usize>>| {
        stop();
        let step = step.get();
        if !playing.get() || !ready.get() {
            return playing.with(|playing| (!playing).then_some(step));
        }
        // It has shown this one already when it goes on after a pause.
        let seconds = match before.flatten() == Some(step) {
            true => 0.3,
            false => pace.with(|pace| match step.checked_sub(1) {
                Some(game) => pace.get(game).copied().unwrap_or_default(),
                None => OPENING,
            }),
        };
        let next = move || match document().hidden() {
            true => playing.set(false),
            false if step < last.get_untracked() => go(step + 1),
            false => batch(move || {
                playing.set(false);
                ended.set(true);
            }),
        };
        let handle = set_timeout_with_handle(next, Duration::from_secs_f64(seconds));
        waiting.set_value(handle.ok());
        Some(step)
    });
    on_cleanup(move || {
        stop();
        playing.try_set(false);
    });
    let play = move |_| match ended.get_untracked() {
        true => batch(move || {
            go(0);
            playing.set(true);
        }),
        false => playing.update(|playing| *playing = !*playing),
    };

    // The game that shows, and why it matters.
    let now = Memo::new(move |_| {
        let game = step.get().checked_sub(1).filter(|_| !ended.get())?;
        let fought = war.with(|war| war.games.get(game).cloned())?;
        Some((
            fought,
            turning.with(|turning| turning.get(game).cloned().flatten()),
        ))
    });
    let said = move || match step.get() {
        0 => "Before the first game".to_owned(),
        step => {
            let title = now.with(|now| Some(title(open, &now.as_ref()?.0)));
            let title = title.map(|title| format!(": {title}")).unwrap_or_default();
            format!("Game {step} of {}{title}", last.get())
        }
    };
    let marks = move || {
        let turning = turning.get();
        let marks = war.with(|war| {
            let marks = war.games.iter().map(|game| {
                let winner = game.winner().filter(|_| game.taken);
                winner.map(|winner| colour(open, &winner.player))
            });
            marks.collect::<Vec<_>>()
        });
        let all = marks.len();
        let marks = marks.into_iter().zip(turning).zip(1..);
        let marks = marks.map(|((colour, turn), game)| {
            let left = format!("{}%", 100.0 * game as f64 / all as f64);
            view! { <i class:big=turn.is_some() style:left=left style:--by=colour></i> }
        });
        marks.collect_view()
    };
    // Everything is new for each game, because what stays would not move again.
    let shown = move || [now.with(|now| format!("{} {} {now:?}", step.get(), ended.get()))];
    // The view of the planets does not know which game shows, so the blast lies over it.
    let blast = move || {
        let among_planets = open.galaxy.place.with(Option::is_some);
        let (fought, turn) = now.get().filter(|_| among_planets)?;
        let by = fought
            .winner()
            .map_or("var(--ink)", |winner| colour(open, &winner.player));
        // The view only shakes again when the name of its movement changes.
        let odd = step.get() % 2 == 1;
        Some(view! {
            <div class="blast" class:big=turn.is_some() class:odd=odd style:--by=by aria-hidden="true"><b></b><i></i><i></i></div>
        })
    };
    view! {
        <div class="film" class:playing=playing>
            <For each=shown key=|shown| shown.clone() children=move |_| untrack(blast) />
            <div class="told" aria-live=move || if playing.get() { "off" } else { "polite" }>
                <For each=shown key=|shown| shown.clone() children=move |_| match now.get_untracked() {
                    Some((fought, turn)) => told(open, &fought, turn).into_any(),
                    None if ended.get_untracked() => view! { <Ending /> }.into_any(),
                    None => view! { <Opening /> }.into_any(),
                } />
            </div>
            <div class="below">
                <Power />
                <div class="player">
                    <button type="button" class="tool" aria-label="One game back" disabled=move || step.get() == 0
                        on:click=move |_| by_hand(step.get_untracked().saturating_sub(usize::from(!ended.get_untracked())))><Icon path=BACK /></button>
                    <button type="button" class="tool" aria-label=move || match (playing.get(), ended.get()) {
                        (true, _) => "Pause",
                        (false, true) => "Watch again",
                        (false, false) => "Play",
                    } on:click=play>
                        {move || view! { <Icon path=if playing.get() { PAUSE } else { PLAY } /> }}
                    </button>
                    <button type="button" class="tool" aria-label="One game on" disabled=ended
                        on:click=move |_| match step.get_untracked() {
                            step if step < last.get_untracked() => by_hand(step + 1),
                            _ => { playing.set(false); ended.set(true) }
                        }><Icon path=NEXT /></button>
                    <div class="slide">
                        <input type="range" min="0" max=last step="1" aria-label="Game" aria-valuetext=said
                            prop:value=move || step.get().to_string()
                            on:input:target=move |event| by_hand(event.target().value().parse().unwrap_or_default()) />
                        <div class="taken" aria-hidden="true">{marks}</div>
                    </div>
                </div>
            </div>
        </div>
    }
}

/// Before the first game: whose war this is, and how long it was.
#[component]
fn Opening() -> impl IntoView {
    let open = expect_context::<Open>();
    let name = move || open.details.with(|details| details.campaign.name.clone());
    let about = move || {
        open.galaxy.war.with(|war| {
            let systems = count(battlefields(&war.games).len(), "system");
            let games = count(war.games.len(), "game");
            let since = war.games.first().map(|game| games::day(game.at));
            let since = since.map(|day| format!(", since {day}"));
            format!("{games} in {systems}{}", since.unwrap_or_default())
        })
    };
    view! {
        <div class="title">
            <p class="kind">"The war so far"</p>
            <h1>{name}</h1>
            <p>{about}</p>
        </div>
    }
}

/// After the last game: who is ahead, and what stands out.
#[component]
fn Ending() -> impl IntoView {
    let open = expect_context::<Open>();
    let title = move || {
        let players = open.details.with(|details| details.players.clone());
        open.galaxy.war.with(|war| {
            let moment = Moment::after(&war.games);
            let held = players.iter().map(|one| moment.held(&one.id).0);
            let most = held.max().unwrap_or_default();
            let mut ahead = players.iter().filter(|one| moment.held(&one.id).0 == most);
            match (ahead.next(), ahead.next()) {
                (Some(one), None) => {
                    let leads = does(open, &one.id, "lead", "leads");
                    format!("{leads} the war")
                }
                _ => "Nobody is ahead".to_owned(),
            }
        })
    };
    let highlights = move || {
        let games = open.galaxy.war;
        let (fought, taken) = games.with(|war| (most_fought(&war.games), most_taken(&war.games)));
        let several = games.with(|war| battlefields(&war.games).len() > 1);
        let fought = fought.filter(|one| several && one.1 > 1).map(|(system, games)| {
            let name = name_of(open, system_of(system));
            view! { <li><span>"Fought over the most"</span><b>{name}</b><span>{count(games, "game")}</span></li> }
        });
        let taken = taken.map(|(place, times)| {
            let name = name_of(open, place);
            view! { <li><span>"Changed hands the most"</span><b>{name}</b><span>{count(times, "time")}</span></li> }
        });
        view! { {fought}{taken} }
    };
    view! {
        <div class="title end">
            <p class="kind">"The war so far"</p>
            <h1>{title}</h1>
            <ul>{highlights}</ul>
            <p class="more"><A href=open.address("/chronicle")>"Read the chronicle"</A></p>
        </div>
    }
}

/// `You take` or `Ansel takes`.
fn does(open: Open, player: &str, you: &str, others: &str) -> String {
    let word = if is_me(player) { you } else { others };
    format!("{} {word}", named(open, player))
}

/// What a game did, in a few words.
fn title(open: Open, fought: &Fought) -> String {
    let place = name_of(open, fought.place);
    match (fought.winner(), &fought.before) {
        (None, _) => format!("A draw over {place}"),
        (Some(winner), _) if fought.taken => {
            format!("{} {place}", does(open, &winner.player, "take", "takes"))
        }
        (Some(winner), Some(holder)) if holder.player == winner.player => {
            format!("{} {place}", does(open, &winner.player, "keep", "keeps"))
        }
        (Some(winner), _) => {
            let wins = does(open, &winner.player, "win", "wins");
            format!("{wins} on {place}")
        }
    }
}

/// The title of a turning point, or of any other game in one line. Both lead to the report.
fn told(open: Open, fought: &Fought, turn: Option<Turn>) -> impl IntoView + use<> {
    let href = open.address(&format!("/games/{}", fought.battle));
    let winner = fought.winner().map(|winner| winner.player.clone());
    let own = title(open, fought);
    let system = name_of(open, system_of(fought.place.system));
    let day = games::day(fought.at);
    let Some(turn) = turn else {
        return view! {
            <h1 class="line"><A href=href><Flag of=winner /><span><b>{own}</b><small>{day}</small></span></A></h1>
        }
        .into_any();
    };
    let by = winner.clone().unwrap_or_default();
    let from = |player: &str| match is_me(player) {
        true => "you".to_owned(),
        false => open.player(player),
    };
    let taken = match &fought.before {
        Some(holder) => format!("{own} from {}", from(&holder.player)),
        None => own.clone(),
    };
    let (title, about) = match &turn {
        Turn::First => ("The war begins".to_owned(), taken),
        Turn::Falls(Some(old)) => {
            let takes = does(open, &by, "take", "takes");
            let about = format!("{takes} the whole system from {}", from(old));
            (format!("{system} falls"), about)
        }
        Turn::Falls(None) => {
            let holds = does(open, &by, "hold", "holds");
            let about = format!("{holds} the whole system now");
            (format!("{system} falls"), about)
        }
        Turn::Slips(old) => {
            let loses = does(open, old, "lose", "loses");
            (format!("{loses} {system}"), taken)
        }
        Turn::Lead => {
            let takes = does(open, &by, "take", "takes");
            (format!("{takes} the lead"), taken)
        }
        Turn::Level => {
            let draws = does(open, &by, "draw", "draws");
            (format!("{draws} level"), taken)
        }
        Turn::Out(old) => {
            let is = does(open, old, "are", "is");
            (format!("{is} driven out"), taken)
        }
        Turn::Latest => ("The latest battle".to_owned(), own.clone()),
        Turn::Back => {
            let place = name_of(open, fought.place);
            let returns = does(open, &by, "return", "returns");
            (format!("{returns} to {place}"), taken)
        }
    };
    // Nobody wins a draw.
    let by = match by.is_empty() {
        true => "var(--ink)",
        false => colour(open, &by),
    };
    view! {
        <div class="title peak" style:--by=by>
            <p class="kind">{day}</p>
            <h1>{title}</h1>
            <p><A href=href>{about}</A></p>
        </div>
    }
    .into_any()
}

/// How the planets that anyone took are divided at that moment, as one bar.
#[component]
fn Power() -> impl IntoView {
    let open = expect_context::<Open>();
    let Galaxy { war, step, .. } = open.galaxy;
    let held = Memo::new(move |_| {
        let players = open.details.with(|details| details.players.clone());
        war.with(|war| {
            let moment = Moment::after(&war.games[..step.get().min(war.games.len())]);
            let held = players.iter().map(|one| moment.held(&one.id).0);
            held.collect::<Vec<_>>()
        })
    });
    let taken = Memo::new(move |_| war.with(|war| Moment::after(&war.games).planets().count()));
    let free = move || {
        taken
            .get()
            .saturating_sub(held.with(|held| held.iter().sum()))
    };
    let planets =
        move |index: usize| held.with(|held| held.get(index).copied().unwrap_or_default());
    let players = move || {
        open.details
            .with(|details| details.players.clone())
            .into_iter()
            .enumerate()
    };
    let parts = move || {
        let parts = players().map(|(index, player)| {
            let colour = colour(open, &player.id);
            view! { <i style:flex-grow=move || planets(index).to_string() style:--by=colour></i> }
        });
        parts.collect_view()
    };
    let names = move || {
        let names = players().map(|(index, player)| {
            let name = named(open, &player.id);
            view! { <li><Flag of=Some(player.id) /><span>{name}" "<b>{move || planets(index)}</b></span></li> }
        });
        names.collect_view()
    };
    view! {
        <div class="power" aria-hidden="true">{parts}<i style:flex-grow=move || free().to_string()></i></div>
        <ul class="holds" aria-label="Planets held">{names}</ul>
    }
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
