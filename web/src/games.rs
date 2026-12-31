//! The games that were played: recording them, confirming them, and what came of them.

use crate::api;
use crate::campaign::Open;
use crate::components::{A, Icon, NEXT, PLAY, Sending, count};
use crate::galaxy::{self, Flag, PlaceField};
use crate::game::{NobodyToPlay, Sides, are_two, can_play, likely_teams, planned, players, side};
use crate::missions::played_mission;
use crate::teams::full_name;
use js_sys::{Date, Reflect};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{Battle, BattleReport, Deeds, Fate, Fighter, Outcome, User};

/// How many of the latest games the timeline shows.
const LATEST: usize = 5;

/// How a game ended, such as `The Lamplighters beat Ninth Cog`.
pub fn result(open: Open, battle: &Battle) -> String {
    let one = side(open, &battle.team_a_id).name;
    let other = side(open, &battle.team_b_id).name;
    ended(battle.outcome, &one, &other)
}

/// The same for the names of the two kill teams.
pub fn ended(outcome: Outcome, one: &str, other: &str) -> String {
    match outcome {
        Outcome::SideA => format!("{one} beat {other}"),
        Outcome::SideB => format!("{other} beat {one}"),
        Outcome::Draw => format!("{one} and {other} drew"),
    }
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

/// Where and when a game was and what it changed, or who reported it if nobody has confirmed it.
pub fn about(open: Open, battle: &Battle) -> String {
    let planet = galaxy::name(open, &battle.place);
    if !battle.is_confirmed() {
        let reporter = open.player(&battle.reported_by_id);
        return format!("At {planet}, reported by {reporter}");
    }
    let taken = galaxy::taken(open, &battle.id).unwrap_or_default();
    format!("At {planet}, {}{taken}", day(battle.reported_at))
}

/// A game in a list, also with what one of its fighters did, if that is what the list is about.
fn row(open: Open, battle: &Battle, did: Option<String>) -> impl IntoView + use<> {
    let about = about(open, battle);
    let about = match did {
        Some(did) => format!("{about}. {did}"),
        None => about,
    };
    let (winner, title) = (battle.winner().map(str::to_owned), result(open, battle));
    view! {
        <li>
            <A href=open.address(&format!("/games/{}", battle.id)) attr:class="row">
                <Flag of=winner />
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
        let player = match battle.team_a_id == team.id {
            true => battle.player_a_id.clone(),
            false => battle.player_b_id.clone(),
        };
        let address = open.address(&format!("/operatives/{}", one.id));
        let name = full_name(one);
        let did = match fighter.scar.is_empty() {
            true => did(fighter),
            false => format!("{}. {}", did(fighter), fighter.scar),
        };
        Some(view! {
            <li>
                <A href=address attr:class="row">
                    <Flag of=player />
                    <span><b>{name}</b><small>{did}</small></span>
                </A>
            </li>
        })
    });
    let rows: Vec<_> = rows.collect();
    (!rows.is_empty()).then(|| view! { <h2>"Who fought"</h2><ul>{rows}</ul> }.into_any())
}

/// The reports that still need the word of another player. Those that need the word of this one ask
/// for it.
#[component]
pub fn Waiting() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = StoredValue::new(expect_context::<User>().id);
    move || {
        let battles = open.battles.get();
        let waiting = battles.iter().filter(|battle| {
            !battle.is_confirmed() && !me.with_value(|me| battle.can_be_confirmed_by(me))
        });
        let rows: Vec<_> = waiting.map(|battle| row(open, battle, None)).collect();
        (!rows.is_empty()).then(|| view! { <h2>"Waiting to be confirmed"</h2><ul>{rows}</ul> })
    }
}

/// Asks the player whether the reports of others are right. Only they can say so.
#[component]
pub fn Asked() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = StoredValue::new(expect_context::<User>().id);
    move || {
        let battles = open.battles.get();
        let asked = battles.iter().filter(|battle| {
            !battle.is_confirmed() && me.with_value(|me| battle.can_be_confirmed_by(me))
        });
        let rows = asked.map(|battle| {
            let one = side(open, &battle.team_a_id).name;
            let other = side(open, &battle.team_b_id).name;
            let question = match battle.outcome {
                Outcome::SideA => format!("Did {one} beat {other}?"),
                Outcome::SideB => format!("Did {other} beat {one}?"),
                Outcome::Draw => format!("Did {one} and {other} draw?"),
            };
            let reporter = open.player(&battle.reported_by_id);
            let winner = battle.winner().map(str::to_owned);
            view! {
                <A href=open.address(&format!("/games/{}", battle.id)) attr:class="asked">
                    <Flag of=winner />
                    <span><b>{question}</b><small>{format!("{reporter} reported it. Is it right?")}</small></span>
                    <Icon path=NEXT />
                </A>
            }
        });
        rows.collect_view()
    }
}

/// The last game and the way to the replay, where the timeline does not show them.
#[component]
pub fn War() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let battles = open.battles.get();
        let last = battles.iter().find(|one| one.is_confirmed())?;
        Some(view! {
            <section class="war">
                <h2>"The war so far"</h2>
                <ul>{row(open, last, None)}</ul>
                <ToReplay />
            </section>
        })
    }
}

#[component]
fn ToReplay() -> impl IntoView {
    let open = expect_context::<Open>();
    view! { <A href=open.address("/galaxy/replay") attr:class="again"><Icon path=PLAY />"Replay the war"</A> }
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
            let colour = battle.winner().map(|player| galaxy::colour(open, player));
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
        let next = open.next_games.get().into_iter().next().map(|game| {
            let planet = galaxy::name(open, &game.place);
            let address = open.address(&format!("/galaxy/{}", game.place));
            view! { <li class="next"><A href=address>{format!("Next: {planet}")}</A></li> }
        });
        Some(view! {
            <section class="time" aria-label="The war so far">
                <p>"The war so far"</p>
                <ol>{games}{next}</ol>
                <ToReplay />
            </section>
        })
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
                    <div class="doit"><A href=open.address("/chronicle") attr:class="button quiet">"Go to its chronicle"</A></div>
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
    let report = StoredValue::new(battle.clone());
    let changed = move || report.with_value(|battle| galaxy::outcome(open, battle));
    let confirmed_by = battle.confirmed_by_id.as_ref().map(|id| open.player(id));
    let story = battle.story.clone();
    view! {
        <article>
            <p class="kind"><Flag of=battle.winner().map(str::to_owned) /><span>"Game at "{galaxy::link(open, &battle.place)}</span></p>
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
            {battle.mission_name.clone().map(|name| played_mission(open, &battle.id, name))}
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
            navigate(&open.address("/chronicle"), Default::default());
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
        <div class="doit" hidden=move || !open.joined.get()>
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
        <section hidden=move || !open.joined.get()>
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
    if !untrack(|| can_play(open)) {
        return view! { <NobodyToPlay title /> }.into_any();
    }

    let next = asked("next").and_then(|id| {
        let games = open.next_games.get_untracked();
        games.into_iter().find(|game| game.id == id)
    });
    let (place, one, other) = match (&before, next) {
        (Some(battle), _) => (
            battle.place.clone(),
            battle.team_a_id.clone(),
            battle.team_b_id.clone(),
        ),
        (None, Some(next)) => (next.place, next.team_a_id, next.team_b_id),
        (None, None) => {
            let (one, other) = likely_teams(open);
            (asked("place").unwrap_or_default(), one, other)
        }
    };
    let (place, one, other) = (
        RwSignal::new(place),
        RwSignal::new(one),
        RwSignal::new(other),
    );
    let outcome = RwSignal::new(before.as_ref().map(|battle| battle.outcome));
    let story = before.as_ref().map(|battle| battle.story.clone());
    let story = RwSignal::new(story.unwrap_or_default());
    let is_new = before.is_none();
    let fought = before.as_ref().map(|battle| battle.fighters.clone());
    let fought = RwSignal::new(fought.unwrap_or_default());
    // The report that is on the server already. If the campaign does not load after a new one
    // is saved, pressing the button again must not record the game twice.
    let saved = StoredValue::new(before.as_ref().map(|battle| battle.id.clone()));
    let before = StoredValue::new(before);
    let has_mission = RwSignal::new(true);

    let report = move || {
        let outcome = outcome.get()?;
        Some(BattleReport {
            place: place.get(),
            team_a_id: one.get(),
            team_b_id: other.get(),
            outcome,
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
            has_mission: has_mission.get(),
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

    // One of the three ways in which a game can end.
    let choice = move |value: Outcome, who: Option<RwSignal<String>>, otherwise: &'static str| {
        let team = move || open.team(&who?.get());
        let flag = move || team().map(|team| team.owner_id);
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
                {move || view! { <Flag of=flag() /> }}
                <span>{name}</span>
            </label>
        }
    };
    // What the rules say about it, before the player sends anything. Players may have travelled on
    // since a game that is only corrected.
    let refused = Memo::new(move |_| {
        let at = place.with(|place| place.parse().ok())?;
        let sides = players(open, one, other)?;
        let players = sides.each_ref().map(|side| side.player.as_str());
        let same = before.with_value(|before| {
            before.as_ref().is_some_and(|before| {
                place.with(|place| place == &before.place)
                    && [before.player_a_id.as_str(), &before.player_b_id] == players
            })
        });
        open.galaxy.war.with(|war| match same {
            true => war.can_count(at, players).err(),
            false => war.can_fight(at, players).err(),
        })
    });
    let changes = move || {
        let place = place.with(|place| place.parse().ok())?;
        let sides = players(open, one, other).filter(|_| refused.with(Option::is_none))?;
        let text = match outcome.get() {
            Some(outcome) => galaxy::preview(open, place, sides, outcome)?,
            None => galaxy::stake(open, place),
        };
        Some(view! { <p class="hint" role="status">{text}</p> })
    };
    let ends = move || {
        let sides = players(open, one, other).filter(|_| is_new)?;
        let [one, other] = sides.each_ref().map(|side| side.player.as_str());
        planned(open, [one, other]).filter(|_| one != other)
    };
    // Players may have played something else than they planned.
    let mission = move || {
        let known = before.with_value(|before| before.as_ref()?.mission_name.clone());
        let label = match known {
            Some(name) => format!("It was played with the mission “{name}”"),
            None => ends()?
                .mission_id
                .map(|_| "It was played with the mission you planned".to_owned())?,
        };
        Some(view! {
            <label class="choice">
                <input type="checkbox" prop:checked=move || has_mission.get()
                    on:change=move |event| has_mission.set(event_target_checked(&event)) />
                <span>{label}</span>
            </label>
        })
    };
    let ready = move || {
        are_two(one, other) && !place.with(String::is_empty) && refused.with(Option::is_none)
    };
    view! {
        <article>
            <h1>{title}</h1>
            <form on:submit=save>
                <PlaceField place />
                <Sides one other />
                <fieldset>
                    <legend>"Who won?"</legend>
                    {choice(Outcome::SideA, Some(one), "One side")}
                    {choice(Outcome::SideB, Some(other), "The other side")}
                    {choice(Outcome::Draw, None, "Nobody, it was a draw")}
                </fieldset>
                {changes}
                {move || refused.get().map(|why| view! { <p class="wrong" role="alert">{why}</p> })}
                {mission}
                <WhoFought teams=[one, other] fought />
                <div class="field">
                    <label for="story">"What will everyone remember?"</label>
                    <textarea id="story" rows="5" maxlength=BattleReport::LONGEST_STORY.to_string() bind:value=story aria-describedby="story-hint"></textarea>
                    <p class="hint" id="story-hint">"Everyone in the campaign can read it. You can leave it empty."</p>
                </div>
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || !ready()>
                    {if is_new { "Record this game" } else { "Save the correction" }}
                </button>
                <p class="hint">
                    "It counts once another player confirms it."
                    {move || ends().map(|_| " It also ends what these two players had planned.")}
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
