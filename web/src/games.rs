//! The games that were played: recording them, confirming them, and what came of them.

use crate::api;
use crate::campaign::Open;
use crate::components::{Emblem, Load, Sending};
use crate::game::{NobodyToPlay, Side, Sides, are_two, can_play, likely_teams, side};
use crate::live;
use crate::planets::count;
use crate::teams::full_name;
use js_sys::{Date, Reflect};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{Battle, BattleReport, Deeds, Fate, Fighter, Live, Outcome, User};

/// How many of the latest games the overview and the timeline show.
const LATEST: usize = 5;

/// How a game ended, such as `The Lamplighters beat Ninth Cog`.
fn result(open: Open, battle: &Battle) -> String {
    let [one, other] = fought(open, battle).map(|side| side.name);
    match battle.outcome {
        Outcome::SideA => format!("{one} beat {other}"),
        Outcome::SideB => format!("{other} beat {one}"),
        Outcome::Draw => format!("{one} and {other} drew"),
    }
}

fn fought(open: Open, battle: &Battle) -> [Side; 2] {
    [
        side(open, &battle.side_a_id, battle.team_a_id.as_deref()),
        side(open, &battle.side_b_id, battle.team_b_id.as_deref()),
    ]
}

/// The emblem of the winner, as an `Emblem` takes it.
fn winner(open: Open, battle: &Battle) -> Option<(usize, String)> {
    let (winner, _) = battle.winner_and_loser()?;
    side(open, winner, None).emblem
}

/// A day, such as `28 December 2026`.
pub fn day(time: i64) -> String {
    let options = js_sys::Object::new();
    for (name, value) in [("day", "numeric"), ("month", "long"), ("year", "numeric")] {
        // Setting a field of a new object does not fail.
        let _ = Reflect::set(&options, &name.into(), &value.into());
    }
    let date = Date::new(&(time as f64 * 1000.0).into());
    date.to_locale_date_string("en-GB", &options).into()
}

/// A game in a list, also with what one of its fighters did, if that is what the list is about.
fn row(open: Open, battle: &Battle, did: Option<String>) -> impl IntoView + use<> {
    let planet = open.planet_name(&battle.planet_id);
    let about = match battle.is_confirmed() {
        true => format!("At {planet}, {}", day(battle.reported_at)),
        false => {
            let reporter = open.player(&battle.reported_by_id);
            format!("At {planet}, reported by {reporter}")
        }
    };
    let about = match did {
        Some(did) => format!("{about}. {did}"),
        None => about,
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
    let rows: Vec<_> = games.map(|battle| row(open, battle, None)).collect();
    (!rows.is_empty()).then(|| view! { <h2>{heading}</h2><ul>{rows}</ul> }.into_any())
}

/// The games of an operative, with what they did in each.
pub fn history(open: Open, deeds: &Deeds) -> Vec<impl IntoView + use<>> {
    let games = deeds.games.iter();
    let games = games.map(|(battle, fighter)| row(open, battle, Some(did(fighter))));
    games.collect()
}

/// What an operative did in a game, such as `2 kills, taken out`.
fn did(fighter: &Fighter) -> String {
    let fate = match fighter.fate {
        Fate::Standing => "still standing",
        Fate::TakenOut => "taken out",
        Fate::Fallen => "fell",
    };
    let kills = match fighter.kills {
        0 => "No kills".to_owned(),
        kills => count(kills as usize, "kill"),
    };
    format!("{kills}, {fate}")
}

/// Who fought in a game, or nothing if nobody wrote it down.
fn fighters(open: Open, battle: &Battle) -> Option<AnyView> {
    let operatives = open.operatives.get();
    let rows = battle.fighters.iter().filter_map(|fighter| {
        let mut operatives = operatives.iter();
        let one = operatives.find(|one| one.id == fighter.operative_id)?;
        let team = open.team(&one.team_id)?;
        let emblem = side(open, &team.faction_id, None).emblem;
        let address = open.address(&format!("/operatives/{}", one.id));
        let name = full_name(one);
        let did = match fighter.scar.is_empty() {
            true => did(fighter),
            false => format!("{}. {}", did(fighter), fighter.scar),
        };
        Some(view! {
            <li>
                <A href=address attr:class="row">
                    <Emblem of=emblem />
                    <span><b>{name}</b><small>{did}</small></span>
                </A>
            </li>
        })
    });
    let rows: Vec<_> = rows.collect();
    (!rows.is_empty()).then(|| view! { <h2>"Who fought"</h2><ul>{rows}</ul> }.into_any())
}

/// The reports that still need the word of another player.
#[component]
pub fn Waiting() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let battles = open.battles.get();
        let waiting = battles.iter().filter(|battle| !battle.is_confirmed());
        let rows: Vec<_> = waiting.map(|battle| row(open, battle, None)).collect();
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
        let last = row(open, games.first()?, None);
        let rows = games
            .iter()
            .take(LATEST)
            .map(|battle| row(open, battle, None));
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
    let changed = match &battle.new_holder_id {
        Some(faction) => {
            let winner = side(open, faction, battle.winning_team()).name;
            let takes = if battle.is_confirmed() {
                "took"
            } else {
                "takes"
            };
            let faction = side(open, faction, None).name;
            match winner == faction {
                true => format!("{winner} {takes} {planet}."),
                false => format!("{winner} {takes} {planet} for {faction}."),
            }
        }
        None => format!("{planet} stays with who held it."),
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
            {fighters(open, &battle)}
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
    // The battle page leads here with the game in the address.
    let live = use_query_map().with_untracked(|query| query.get("live"));
    let plan = open.next_game.get_untracked();
    let Some(plan) = plan.filter(|plan| Some(&plan.id) == live.as_ref()) else {
        return view! { <RecordForm /> }.into_any();
    };
    let plan = StoredValue::new(plan);
    let from = move || async move { api::live(&open.id(), &plan.get_value().id).await };
    view! { <Load what="the game" from show=|state| view! { <RecordForm live=state /> } /> }
        .into_any()
}

#[component]
fn RecordForm(
    /// How the game stood when the players ended it, if they kept track of it.
    #[prop(optional, into)]
    live: Option<Live>,
) -> impl IntoView {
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
    if !untrack(|| can_play(open)) {
        return view! { <NobodyToPlay title /> }.into_any();
    }

    let place = asked("planet").filter(|id| map.planets.iter().any(|planet| &planet.id == id));
    let plan = open.next_game.get_untracked();
    let plan = plan.filter(|plan| place.as_ref().is_none_or(|place| place == &plan.planet_id));
    let score = plan.as_ref().zip(live.as_ref());
    let score = score.map(|(plan, live)| live::score(open, plan, live));
    let (planet, one, other) = match (&before, plan) {
        (Some(battle), _) => (
            battle.planet_id.clone(),
            battle.team_a_id.clone().unwrap_or_default(),
            battle.team_b_id.clone().unwrap_or_default(),
        ),
        (None, Some(plan)) => (
            plan.planet_id,
            plan.team_a_id.unwrap_or_default(),
            plan.team_b_id.unwrap_or_default(),
        ),
        (None, None) => {
            let (one, other) = likely_teams(open);
            let place = place.unwrap_or_else(|| map.planets[0].id.clone());
            (place, one, other)
        }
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
    let fought = match (&before, &live) {
        (Some(battle), _) => Some(battle.fighters.clone()),
        (None, Some(live)) => {
            let battles = open.battles.get_untracked();
            let mut operatives = open.operatives.get_untracked();
            operatives.retain(|who| {
                [one, other]
                    .iter()
                    .any(|team| team.with_untracked(|team| *team == who.team_id))
                    && Deeds::of(&who.id, &battles).fell.is_none()
            });
            Some(live.fighters(operatives.iter().map(|who| who.id.as_str())))
        }
        (None, None) => None,
    };
    let fought = RwSignal::new(fought.unwrap_or_default());
    // The report that is on the server already. If the campaign does not load after a new one
    // is saved, pressing the button again must not record the game twice.
    let saved = StoredValue::new(before.map(|battle| battle.id));

    let report = move || {
        let outcome = outcome.get()?;
        Some(BattleReport {
            planet_id: planet.get(),
            team_a_id: one.get(),
            team_b_id: other.get(),
            outcome,
            takes_planet: outcome != Outcome::Draw && takes.get(),
            story: story.get(),
            // Without those of a team that was chosen before.
            fighters: {
                let fielded = open.operatives.with(|all| {
                    let all = all.iter();
                    let all =
                        all.filter(|who| who.team_id == one.get() || who.team_id == other.get());
                    all.map(|who| who.id.clone()).collect::<Vec<_>>()
                });
                let mut fighters = fought.get();
                fighters.retain(|fighter| fielded.contains(&fighter.operative_id));
                fighters
            },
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
    // One of the three ways in which a game can end.
    let choice = move |value: Outcome, who: Option<RwSignal<String>>, otherwise: &'static str| {
        let team = move || {
            let team = open.team(&who?.get())?;
            Some(side(open, &team.faction_id, Some(&team.id)))
        };
        let emblem = move || team().and_then(|team| team.emblem);
        let name = move || match team() {
            Some(team) => team.name,
            None => otherwise.to_owned(),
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
        let (holder, held_by) = open.map.with(|map| {
            let planet = map.planets.iter().find(|planet| planet.id == id)?;
            Some((planet.holding_team_id.clone(), open.held_by(planet)))
        })?;
        let place = open.planet_name(&id);
        let asked = BattleReport {
            takes_planet: report.outcome != Outcome::Draw,
            ..report
        };
        let name = |id: &str| open.team(id).map(|team| team.name);
        Some(match asked.new_holder(holder.as_deref()).and_then(name) {
            Some(name) => view! {
                <label class="choice">
                    <input type="checkbox" bind:checked=takes />
                    <span>{format!("{name} now holds {place}")}</span>
                </label>
            }
            .into_any(),
            None => match held_by {
                Some(name) => {
                    view! { <p class="hint">{format!("{place} is still held by {name}.")}</p> }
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
                <Sides one other />
                <fieldset>
                    <legend>"Who won?"</legend>
                    {score.map(|score| view! { <p class="hint">{format!("The points at the end: {score}")}</p> })}
                    {choice(Outcome::SideA, Some(one), "One side")}
                    {choice(Outcome::SideB, Some(other), "The other side")}
                    {choice(Outcome::Draw, None, "Nobody, it was a draw")}
                </fieldset>
                {holding}
                <WhoFought teams=[one, other] fought />
                <div class="field">
                    <label for="story">"What will everyone remember?"</label>
                    <textarea id="story" rows="5" maxlength=BattleReport::LONGEST_STORY.to_string() bind:value=story aria-describedby="story-hint"></textarea>
                    <p class="hint" id="story-hint">"Everyone in the campaign can read it. You can leave it empty."</p>
                </div>
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || !are_two(one, other)>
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

/// Chooses the operatives who fought, and what became of each. Nobody has to fill this in.
#[component]
fn WhoFought(teams: [RwSignal<String>; 2], fought: RwSignal<Vec<Fighter>>) -> impl IntoView {
    let open = expect_context::<Open>();
    // Those who are in the report already stay in it, also if they fell since.
    let before = fought.get_untracked();
    let is_open = !before.is_empty();
    let before: Vec<_> = before.into_iter().map(|one| one.operative_id).collect();
    let lists = teams.map(|team| {
        let before = before.clone();
        move || {
            let team = open.team(&team.get())?;
            let battles = open.battles.get_untracked();
            let operatives = open.operatives.get_untracked().into_iter();
            let operatives = operatives.filter(|one| {
                one.team_id == team.id
                    && (before.contains(&one.id) || Deeds::of(&one.id, &battles).fell.is_none())
            });
            let rows: Vec<_> = operatives
                .map(|one| view! { <OneFighter id=one.id.clone() name=full_name(&one) fought /> })
                .collect();
            Some(view! {
                <fieldset>
                    <legend>{team.name}</legend>
                    {rows.is_empty().then(|| view! { <p class="hint">"This team has no operatives yet."</p> })}
                    {rows}
                </fieldset>
            })
        }
    });
    view! {
        <details open=is_open>
            <summary>"Write down who fought"</summary>
            {lists.into_iter().collect_view()}
        </details>
    }
}

#[component]
fn OneFighter(id: String, name: String, fought: RwSignal<Vec<Fighter>>) -> impl IntoView {
    let id = StoredValue::new(id);
    let is_it = move |one: &Fighter| id.with_value(|id| id == &one.operative_id);
    let fights = Memo::new(move |_| fought.with(|all| all.iter().any(is_it)));
    let choose = move |event| {
        let chosen = event_target_checked(&event);
        fought.update(|all| match chosen {
            true => all.push(Fighter {
                operative_id: id.get_value(),
                kills: 0,
                fate: Fate::Standing,
                scar: String::new(),
            }),
            false => all.retain(|one| !is_it(one)),
        });
    };
    let change = move |change: &dyn Fn(&mut Fighter)| {
        fought.update(|all| {
            if let Some(one) = all.iter_mut().find(|one| is_it(one)) {
                change(one);
            }
        });
    };
    let who = name.clone();
    // Only the choice of who fights draws this again, so that typing is not interrupted.
    let more = move || {
        fights.get().then(|| {
            let one = fought.with_untracked(|all| all.iter().find(|one| is_it(one)).cloned())?;
            let fates = [
                (Fate::Standing, "Still stood at the end"),
                (Fate::TakenOut, "Was taken out"),
                (Fate::Fallen, "Fell, and will not return"),
            ];
            let fates = fates.into_iter().enumerate().map(|(index, (fate, label))| {
                view! { <option value=index.to_string() selected=fate == one.fate>{label}</option> }
            });
            let set_fate = move |event| {
                let fate = match event_target_value(&event).as_str() {
                    "1" => Fate::TakenOut,
                    "2" => Fate::Fallen,
                    _ => Fate::Standing,
                };
                change(&|one| one.fate = fate);
            };
            let set_kills = move |event| {
                let kills = event_target_value(&event).parse().unwrap_or_default();
                change(&|one| one.kills = kills);
            };
            let set_scar = move |event| {
                let scar = event_target_value(&event);
                change(&|one| one.scar.clone_from(&scar));
            };
            Some(view! {
                <div class="deeds">
                    <label>"Kills"
                        <input type="number" inputmode="numeric" min="0" max=Fighter::MOST_KILLS.to_string() value=one.kills.to_string()
                            aria-label=format!("Kills of {who}") on:input=set_kills />
                    </label>
                    <label>"In the end"
                        <select aria-label=format!("What became of {who}") on:change=set_fate>{fates.collect_view()}</select>
                    </label>
                    <label class="broad">"Scar or memory"
                        <input maxlength=Fighter::LONGEST_SCAR.to_string() autocomplete="off" value=one.scar
                            aria-label=format!("Scar or memory of {who}") on:input=set_scar />
                    </label>
                </div>
            })
        })
    };
    view! {
        <label class="choice">
            <input type="checkbox" prop:checked=move || fights.get() on:change=choose />
            <span>{name}</span>
        </label>
        {more}
    }
}
