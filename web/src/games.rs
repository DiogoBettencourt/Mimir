//! The games that were played: recording them, confirming them, and what came of them.

use crate::api;
use crate::campaign::Open;
use crate::components::{Emblem, Sending};
use js_sys::{Date, Reflect};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{Battle, BattleReport, Outcome, User};

/// How many of the latest games the overview and the timeline show.
const LATEST: usize = 5;

/// How a game ended, such as `Ashen Concord beat Rust Synod`.
fn result(open: Open, battle: &Battle) -> String {
    let name = |id: &str| open.faction(id).map(|(_, faction)| faction.name);
    let name = |id: &str| name(id).unwrap_or_default();
    match battle.winner_and_loser() {
        Some((winner, loser)) => format!("{} beat {}", name(winner), name(loser)),
        None => {
            let (one, other) = (name(&battle.side_a_id), name(&battle.side_b_id));
            format!("{one} and {other} drew")
        }
    }
}

/// The place of the winner in the campaign's list and its colour, as an `Emblem` takes them.
fn winner(open: Open, battle: &Battle) -> Option<(usize, String)> {
    let (winner, _) = battle.winner_and_loser()?;
    let (index, faction) = open.faction(winner)?;
    Some((index, faction.colour))
}

/// A day, such as `28 December 2026`.
fn day(time: i64) -> String {
    let options = js_sys::Object::new();
    for (name, value) in [("day", "numeric"), ("month", "long"), ("year", "numeric")] {
        // Setting a field of a new object does not fail.
        let _ = Reflect::set(&options, &name.into(), &value.into());
    }
    let date = Date::new(&(time as f64 * 1000.0).into());
    date.to_locale_date_string("en-GB", &options).into()
}

fn row(open: Open, battle: &Battle) -> impl IntoView + use<> {
    let planet = open.planet_name(&battle.planet_id);
    let about = match battle.is_confirmed() {
        true => format!("At {planet}, {}", day(battle.reported_at)),
        false => {
            let reporter = open.player(&battle.reported_by_id);
            format!("At {planet}, reported by {reporter}")
        }
    };
    let (emblem, title) = (winner(open, battle), result(open, battle));
    view! {
        <li>
            <A href=open.address(&format!("/games/{}", battle.id)) attr:class="row">
                <Emblem of=emblem />
                <span><b>{title}</b><small>{about}</small></span>
            </A>
        </li>
    }
}

/// The confirmed games that `which` picks under a heading, or nothing if there are none.
pub fn list(open: Open, heading: &'static str, which: impl Fn(&Battle) -> bool) -> Option<AnyView> {
    let battles = open.battles.get();
    let games = battles
        .iter()
        .filter(|one| one.is_confirmed() && which(one));
    let rows: Vec<_> = games.map(|battle| row(open, battle)).collect();
    (!rows.is_empty()).then(|| view! { <h2>{heading}</h2><ul>{rows}</ul> }.into_any())
}

/// The reports that still need the word of another player.
#[component]
pub fn Waiting() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let battles = open.battles.get();
        let waiting = battles.iter().filter(|battle| !battle.is_confirmed());
        let rows: Vec<_> = waiting.map(|battle| row(open, battle)).collect();
        (!rows.is_empty()).then(|| view! { <h2>"Waiting to be confirmed"</h2><ul>{rows}</ul> })
    }
}

/// The latest games on the overview. Where the timeline shows them too, only the last one.
#[component]
pub fn War() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let battles = open.battles.get();
        let games: Vec<_> = battles.iter().filter(|one| one.is_confirmed()).collect();
        let last = row(open, games.first()?);
        let rows = games.iter().take(LATEST).map(|battle| row(open, battle));
        let rows = rows.collect_view();
        Some(view! {
            <section class="last"><h2>"Last game"</h2><ul>{last}</ul></section>
            <section class="war">
                <h2>"The war so far"</h2>
                <ul>{rows}</ul>
                {(games.len() > LATEST).then(|| view! {
                    <div class="doit"><A href=open.address("/games") attr:class="button quiet">"All games"</A></div>
                })}
            </section>
        })
    }
}

/// The latest games in the order in which they were played, under the map on a wide screen.
#[component]
pub fn Timeline() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    let current = Memo::new(move |_| params.with(|params| params.get("game")));
    move || {
        let battles = open.battles.get();
        let games = battles.iter().filter(|one| one.is_confirmed());
        let mut games: Vec<_> = games.take(LATEST).collect();
        games.reverse();
        let games = games.into_iter().map(|battle| {
            let colour = winner(open, battle).map(|(_, colour)| colour);
            let address = open.address(&format!("/games/{}", battle.id));
            let (id, title) = (battle.id.clone(), result(open, battle));
            let here = move || current.with(|current| current.as_ref() == Some(&id));
            view! {
                <li style:--by=colour>
                    <A href=address attr:aria-current=move || here().then_some("true")>
                        {title}
                    </A>
                </li>
            }
        });
        let games: Vec<_> = games.collect();
        if games.is_empty() {
            return None;
        }
        let next = open.next_game.get().map(|game| {
            let planet = open.planet_name(&game.planet_id);
            view! { <li class="next"><A href=open.address("") exact=true>{format!("Next: {planet}")}</A></li> }
        });
        Some(view! {
            <section class="time" aria-label="The war so far">
                <p>"The war so far"</p>
                <ol>{games}{next}</ol>
            </section>
        })
    }
}

/// Every game, those that wait to be confirmed first.
#[component]
pub fn Games() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Games"));
    view! {
        <article>
            <h1>"Games"</h1>
            {move || open.battles.with(Vec::is_empty).then(|| view! {
                <p class="lead">"No game is recorded yet. After your next one, write down who won."</p>
            })}
            <div class="doit"><A href=open.address("/record") attr:class="button main">"Record a game"</A></div>
            <Waiting />
            {move || list(open, "The war so far", |_| true)}
        </article>
    }
}

/// One game, with what a player can do about it.
#[component]
pub fn Game() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    let battle = Memo::new(move |_| {
        let id = params.with(|params| params.get("game"))?;
        let battles = open.battles.get();
        battles.into_iter().find(|battle| battle.id == id)
    });
    move || match battle.get() {
        Some(battle) => view! { <Report battle /> }.into_any(),
        None => {
            Effect::new(move |_| open.set_title("Not found"));
            view! {
                <article>
                    <h1>"Not found"</h1>
                    <p class="lead">"This campaign has no such game. Someone may have removed the report."</p>
                    <div class="doit"><A href=open.address("/games") attr:class="button quiet">"Go to its games"</A></div>
                </article>
            }
            .into_any()
        }
    }
}

#[component]
fn Report(battle: Battle) -> impl IntoView {
    let open = expect_context::<Open>();
    let title = result(open, &battle);
    let tab = title.clone();
    Effect::new(move |_| open.set_title(&tab));
    let planet = open.planet_name(&battle.planet_id);
    let taken = battle
        .new_holder_id
        .as_ref()
        .and_then(|id| open.faction(id));
    let changed = match (&taken, battle.is_confirmed()) {
        (Some((_, faction)), true) => format!("{} took {planet}.", faction.name),
        (Some((_, faction)), false) => format!("{} takes {planet}.", faction.name),
        (None, _) => format!("{planet} stays with who held it."),
    };
    let at = open.address(&format!("/planets/{}", battle.planet_id));
    let confirmed_by = battle.confirmed_by_id.as_ref().map(|id| open.player(id));
    let story = battle.story.clone();
    view! {
        <article>
            <p class="kind"><Emblem of=winner(open, &battle) /><span>"Game at "<A href=at>{planet}</A></span></p>
            <h1>{title}</h1>
            {match battle.is_confirmed() {
                true => ().into_any(),
                false => view! { <Unconfirmed battle=battle.clone() /> }.into_any(),
            }}
            {(!story.is_empty()).then(|| view! { <p class="story written">{story}</p> })}
            <dl class="facts">
                <div class="broad">
                    <dt>{if battle.is_confirmed() { "What it changed" } else { "What it changes once confirmed" }}</dt>
                    <dd>{changed}</dd>
                </div>
                <div><dt>"Reported by"</dt><dd>{open.player(&battle.reported_by_id)}</dd></div>
                {confirmed_by.map(|name| view! { <div><dt>"Confirmed by"</dt><dd>{name}</dd></div> })}
                <div><dt>"Reported on"</dt><dd>{day(battle.reported_at)}</dd></div>
            </dl>
            {battle.is_confirmed().then(|| view! { <TakeBack id=battle.id.clone() /> })}
        </article>
    }
}

/// What a player can do about a report that does not count yet.
#[component]
fn Unconfirmed(battle: Battle) -> impl IntoView {
    let open = expect_context::<Open>();
    let mine = !battle.can_be_confirmed_by(&expect_context::<User>().id);
    let form = Sending::default();
    let seen = battle.clone();
    let confirm = move |_| {
        let seen = seen.clone();
        let done = async move {
            api::confirm_battle(&open.id(), &seen).await?;
            open.load().await
        };
        form.send(done, move |loaded| open.show(loaded));
    };
    let sure = RwSignal::new(false);
    let navigate = use_navigate();
    let id = battle.id.clone();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (id, navigate) = (id.clone(), navigate.clone());
        let done = async move {
            api::withdraw_battle(&open.id(), &id).await?;
            open.load().await
        };
        form.send(done, move |loaded| {
            // First, because this page has nothing to show afterwards.
            navigate(&open.address("/games"), Default::default());
            open.show(loaded);
        });
    };
    let reporter = open.player(&battle.reported_by_id);
    view! {
        <p class="lead">
            {match mine {
                true => "This counts once another player confirms it.".to_owned(),
                false => format!("{reporter} reported this. Is it right?"),
            }}
        </p>
        <div class="doit">
            {(!mine).then(|| view! {
                <button type="button" class="main" on:click=confirm disabled=form.busy>"Confirm the result"</button>
            })}
            <A href=open.address(&format!("/record?game={}", battle.id)) attr:class="button quiet">"Correct it"</A>
            <button type="button" class="quiet" on:click=remove disabled=form.busy>
                {move || if sure.get() { "Yes, remove it" } else { "Remove it" }}
            </button>
        </div>
        {form.problem()}
    }
}

#[component]
fn TakeBack(id: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let form = Sending::default();
    let take_back = move |_| {
        let id = id.clone();
        let done = async move {
            api::unconfirm_battle(&open.id(), &id).await?;
            open.load().await
        };
        form.send(done, move |loaded| open.show(loaded));
    };
    view! {
        <section>
            <h2>"Is something wrong?"</h2>
            <p class="hint">"Take the confirmation back to correct the result. The planet goes back to who held it before."</p>
            {form.problem()}
            <button type="button" class="quiet" on:click=take_back disabled=form.busy>"Take the confirmation back"</button>
        </section>
    }
}

/// Records a game after it was played, or corrects the report of one.
#[component]
pub fn Record() -> impl IntoView {
    let open = expect_context::<Open>();
    let query = use_query_map();
    let asked = |name: &str| query.with_untracked(|query| query.get(name));
    let before = asked("game").and_then(|id| {
        let battles = open.battles.get_untracked();
        battles.into_iter().find(|battle| battle.id == id)
    });
    let title = match before {
        Some(_) => "Correct the result",
        None => "Record a game",
    };
    Effect::new(move |_| open.set_title(title));
    let map = open.map.get_untracked();
    if map.planets.is_empty() || map.factions.len() < 2 {
        return view! {
            <article>
                <h1>{title}</h1>
                <p class="lead">"A game needs a planet and two factions. This campaign does not have them."</p>
            </article>
        }
        .into_any();
    }

    let place = asked("planet").filter(|id| map.planets.iter().any(|planet| &planet.id == id));
    let plan = open.next_game.get_untracked();
    let plan = plan.filter(|plan| place.as_ref().is_none_or(|place| place == &plan.planet_id));
    let first = |index: usize| map.factions[index].id.clone();
    let (planet, one, other) = match (&before, plan) {
        (Some(battle), _) => (
            battle.planet_id.clone(),
            battle.side_a_id.clone(),
            battle.side_b_id.clone(),
        ),
        (None, Some(plan)) => (plan.planet_id, plan.side_a_id, plan.side_b_id),
        (None, None) => (
            place.unwrap_or_else(|| map.planets[0].id.clone()),
            first(0),
            first(1),
        ),
    };
    let (planet, one, other) = (
        RwSignal::new(planet),
        RwSignal::new(one),
        RwSignal::new(other),
    );
    let outcome = RwSignal::new(before.as_ref().map(|battle| battle.outcome));
    let takes = before
        .as_ref()
        .is_none_or(|battle| battle.outcome == Outcome::Draw || battle.new_holder_id.is_some());
    let takes = RwSignal::new(takes);
    let story = before.as_ref().map(|battle| battle.story.clone());
    let story = RwSignal::new(story.unwrap_or_default());
    let is_new = before.is_none();
    // The report that is on the server already. If the campaign does not load after a new one
    // is saved, pressing the button again must not record the game twice.
    let saved = StoredValue::new(before.map(|battle| battle.id));

    let report = move || {
        let outcome = outcome.get()?;
        Some(BattleReport {
            planet_id: planet.get(),
            side_a_id: one.get(),
            side_b_id: other.get(),
            outcome,
            takes_planet: outcome != Outcome::Draw && takes.get(),
            story: story.get(),
        })
    };
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let Some(report) = untrack(report) else {
            return;
        };
        let navigate = navigate.clone();
        let done = async move {
            let id = match saved.get_value() {
                Some(id) => {
                    api::correct_battle(&open.id(), &id, &report).await?;
                    id
                }
                None => {
                    let id = api::report_battle(&open.id(), &report).await?.id;
                    saved.try_set_value(Some(id.clone()));
                    id
                }
            };
            Ok((id, open.load().await?))
        };
        form.send(done, move |(id, loaded)| {
            open.show(loaded);
            navigate(&open.address(&format!("/games/{id}")), Default::default());
        });
    };

    let planets = map.planets.iter().map(|planet| {
        view! { <option value=planet.id.clone()>{planet.name.clone()}</option> }
    });
    let planets = planets.collect_view();
    let factions = || {
        let factions = map.factions.iter().map(|faction| {
            view! { <option value=faction.id.clone()>{faction.name.clone()}</option> }
        });
        factions.collect_view()
    };
    let same = move || one.get() == other.get();
    // One of the three ways in which a game can end.
    let choice = move |value: Outcome, side: Option<RwSignal<String>>| {
        let faction = move || open.faction(&side?.get());
        let emblem = move || faction().map(|(index, faction)| (index, faction.colour));
        let name = move || match faction() {
            Some((_, faction)) => faction.name,
            None => "Nobody, it was a draw".to_owned(),
        };
        view! {
            <label class="choice">
                <input type="radio" name="outcome" required
                    prop:checked=move || outcome.get() == Some(value)
                    on:change=move |_| outcome.set(Some(value))
                />
                {move || view! { <Emblem of=emblem() /> }}
                <span>{name}</span>
            </label>
        }
    };
    let holding = move || {
        let report = report()?;
        let id = report.planet_id.clone();
        let holder = open.map.with(|map| {
            let planet = map.planets.iter().find(|planet| planet.id == id)?;
            planet.controller_id.clone()
        });
        let place = open.planet_name(&id);
        let asked = BattleReport {
            takes_planet: report.outcome != Outcome::Draw,
            ..report
        };
        let name = |id: &str| open.faction(id).map(|(_, faction)| faction.name);
        Some(match asked.new_holder(holder.as_deref()).and_then(name) {
            Some(name) => view! {
                <label class="choice">
                    <input type="checkbox" bind:checked=takes />
                    <span>{format!("{name} now holds {place}")}</span>
                </label>
            }
            .into_any(),
            None => match holder.as_deref().and_then(name) {
                Some(name) => {
                    view! { <p class="hint">{format!("{name} still holds {place}.")}</p> }
                        .into_any()
                }
                None => {
                    view! { <p class="hint">{format!("Nobody holds {place} yet.")}</p> }.into_any()
                }
            },
        })
    };
    // Typing the story does not have to draw this again.
    let holding = {
        let shown = Memo::new(move |_| (outcome.get(), planet.get(), one.get(), other.get()));
        move || {
            // Only a memo that is read finds out what it depends on.
            shown.get();
            untrack(holding)
        }
    };
    let ends = Memo::new(move |_| {
        let plan = open.next_game.get()?;
        (is_new && planet.get() == plan.planet_id).then_some(())
    });
    view! {
        <article>
            <h1>{title}</h1>
            <form on:submit=save>
                <div class="field">
                    <label for="planet">"Planet"</label>
                    <select id="planet" bind:value=planet>{planets}</select>
                </div>
                <div class="field">
                    <label for="one">"One side"</label>
                    <select id="one" bind:value=one>{factions()}</select>
                </div>
                <div class="field">
                    <label for="other">"The other side"</label>
                    <select id="other" bind:value=other>{factions()}</select>
                </div>
                {move || same().then(|| view! { <p class="wrong" role="alert">"Choose two different factions."</p> })}
                <fieldset>
                    <legend>"Who won?"</legend>
                    {choice(Outcome::SideA, Some(one))}
                    {choice(Outcome::SideB, Some(other))}
                    {choice(Outcome::Draw, None)}
                </fieldset>
                {holding}
                <div class="field">
                    <label for="story">"What will everyone remember?"</label>
                    <textarea id="story" rows="5" maxlength=BattleReport::LONGEST_STORY.to_string() bind:value=story aria-describedby="story-hint"></textarea>
                    <p class="hint" id="story-hint">"Everyone in the campaign can read it. You can leave it empty."</p>
                </div>
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || same()>
                    {if is_new { "Record this game" } else { "Save the correction" }}
                </button>
                <p class="hint">
                    "It counts once another player confirms it."
                    {move || ends.get().map(|()| " Recording it ends the plan for the next game.")}
                </p>
            </form>
        </article>
    }
    .into_any()
}
