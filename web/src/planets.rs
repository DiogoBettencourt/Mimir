//! The pages about planets, and about the factions that hold them.

use crate::campaign::Open;
use crate::components::Emblem;
use crate::game::sides;
use crate::games;
use crate::stories::StoriesAbout;
use crate::teams;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use shared::{Battle, CampaignMap, LinkKind, Planet as Place};

/// A number with its word, such as `1 planet` or `2 planets`.
pub fn count(number: usize, word: &str) -> String {
    match number {
        1 => format!("1 {word}"),
        _ => format!("{number} {word}s"),
    }
}

/// How many planets a faction holds and which, or those that nobody holds.
pub fn holdings(map: &CampaignMap, faction: Option<&String>) -> String {
    let held = map.planets.iter();
    let held = held.filter(|planet| planet.controller_id.as_ref() == faction);
    let names: Vec<_> = held.map(|planet| planet.name.as_str()).collect();
    match names.is_empty() {
        true => "No planets".to_owned(),
        false => format!("{}: {}", count(names.len(), "planet"), names.join(", ")),
    }
}

/// The kind of a planet and who holds it.
fn about(open: Open, planet: &Place) -> String {
    let holder = match open.held_by(planet) {
        Some(holder) => format!("held by {holder}"),
        None => "held by nobody".to_owned(),
    };
    format!("{}, {holder}", planet.kind.label())
}

pub fn row(open: Open, planet: &Place) -> impl IntoView + use<> {
    let holder = open.holder(planet);
    let emblem = holder.map(|(index, faction)| (index, faction.colour));
    let (name, about) = (planet.name.clone(), about(open, planet));
    let index = open
        .map
        .with_untracked(|map| map.planets.iter().position(|one| one.id == planet.id));
    view! {
        // Shows the name on the map too.
        <li
            on:pointerenter=move |_| open.pointed.set(index)
            on:pointerleave=move |_| open.pointed.set(None)
            on:focusin=move |_| open.pointed.set(index)
            on:focusout=move |_| open.pointed.set(None)
        >
            <A href=open.address(&format!("/planets/{}", planet.id)) attr:class="row">
                <Emblem of=emblem />
                <span><b>{name}</b><small>{about}</small></span>
            </A>
        </li>
    }
}

#[component]
pub fn Planets() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Planets"));
    let systems = move || {
        let map = open.map.get();
        // With one star system, its name over the list would say nothing.
        let single = map.systems.len() == 1;
        let systems = map.systems.iter().map(|system| {
            let planets = map.planets.iter();
            let planets = planets.filter(|planet| planet.system_id == system.id);
            let rows = planets.map(|planet| row(open, planet)).collect_view();
            view! {
                {(!single).then(|| view! { <h2>{system.name.clone()}</h2> })}
                <ul>{rows}</ul>
            }
        });
        systems.collect_view()
    };
    view! {
        <article>
            <h1>"Planets"</h1>
            {systems}
        </article>
    }
}

#[component]
pub fn Planet() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let Some(index) = open.planet.get() else {
            return view! { <Missing what="planet" /> }.into_any();
        };
        let map = open.map.get();
        let planet = map.planets[index].clone();
        let title = planet.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let holder = open.holder(&planet);
        let emblem = holder
            .clone()
            .map(|(index, faction)| (index, faction.colour));
        let system = map
            .systems
            .iter()
            .find(|system| system.id == planet.system_id);
        let held_by = match holder.clone() {
            Some((_, faction)) => {
                let team = planet.holding_team_id.as_ref().and_then(|id| open.team(id));
                view! {
                    {team.map(|team| view! {
                        <A href=open.address(&format!("/teams/{}", team.id))>{team.name}</A>
                        " for "
                    })}
                    <A href=open.address(&format!("/factions/{}", faction.id))>{faction.name}</A>
                }
                .into_any()
            }
            None => "Nobody".into_any(),
        };
        let game = open.next_game.get();
        let game = game.filter(|game| game.planet_id == planet.id);
        let plan = open.address(&format!("/next-game?planet={}", planet.id));
        let record = open.address(&format!("/record?planet={}", planet.id));
        let id = planet.id.clone();
        let fought =
            move || games::list(open, "Games fought here", |battle| battle.planet_id == id);
        let others = map.planets.iter().filter(|other| {
            other.id != planet.id
                && planet.controller_id.is_some()
                && other.controller_id == planet.controller_id
        });
        let others = others.map(|other| row(open, other)).collect_view();
        view! {
            <article>
                <p class="kind"><Emblem of=emblem />{about(open, &planet)}</p>
                <h1>{planet.name.clone()}</h1>
                {match game {
                    Some(game) => view! {
                        <p class="lead">{format!("The next game is here: {}.", sides(open, &game))}</p>
                        <div class="doit"><A href=open.address("/record") attr:class="button quiet">"Record the result"</A></div>
                    }.into_any(),
                    None => view! {
                        <div class="doit"><A href=plan attr:class="button quiet">"Plan the next game here"</A><A href=record attr:class="button quiet">"Record a game here"</A></div>
                    }.into_any(),
                }}
                <dl class="facts">
                    <div><dt>"Held by"</dt><dd>{held_by}</dd></div>
                    <div><dt>"Kind"</dt><dd>{planet.kind.label()}</dd></div>
                    {system.map(|system| view! { <div><dt>"Star system"</dt><dd>{system.name.clone()}</dd></div> })}
                </dl>
                <StoriesAbout kind=LinkKind::Planet id=planet.id.clone() />
                {fought}
                {holder.filter(|_| !others.is_empty()).map(|(_, faction)| view! {
                    <h2>{format!("Also held by {}", faction.name)}</h2>
                    <ul>{others}</ul>
                })}
            </article>
        }
        .into_any()
    }
}

#[component]
pub fn Faction() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    move || {
        let id = params.with(|params| params.get("faction"));
        let map = open.map.get();
        let found = map.factions.iter().enumerate();
        let Some((index, faction)) = found
            .into_iter()
            .find(|(_, faction)| Some(&faction.id) == id.as_ref())
        else {
            return view! { <Missing what="faction" /> }.into_any();
        };
        let title = faction.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let held = map.planets.iter();
        let held = held.filter(|planet| planet.controller_id.as_ref() == Some(&faction.id));
        let rows: Vec<_> = held.map(|planet| row(open, planet)).collect();
        let id = faction.id.clone();
        let fighting = move || {
            let teams = teams::list(open, |team| team.faction_id == id);
            (!teams.is_empty()).then(|| view! { <h2>"Its kill teams"</h2><ul>{teams}</ul> })
        };
        let id = faction.id.clone();
        let fought = move || {
            let fights = |battle: &Battle| battle.side_a_id == id || battle.side_b_id == id;
            games::list(open, "Its games", fights)
        };
        view! {
            <article>
                <p class="kind"><Emblem of=Some((index, faction.colour.clone())) />"Faction"</p>
                <h1>{faction.name.clone()}</h1>
                <h2>{format!("Holds {}", count(rows.len(), "planet"))}</h2>
                <ul>{rows}</ul>
                <StoriesAbout kind=LinkKind::Faction id=faction.id.clone() />
                {fighting}
                {fought}
            </article>
        }
        .into_any()
    }
}

/// Says that nothing is at the address of a planet, a kill team or the like.
#[component]
pub fn Missing(
    what: &'static str,
    /// Whether to lead to the kill teams instead of the planets.
    #[prop(optional)]
    teams: bool,
    /// Whether to lead to the stories.
    #[prop(optional)]
    stories: bool,
    /// Whether to lead to the galaxy.
    #[prop(optional)]
    galaxy: bool,
) -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Not found"));
    let (place, name) = match (teams, stories) {
        _ if galaxy => ("galaxy", "galaxy"),
        (true, _) => ("teams", "kill teams"),
        (_, true) => ("stories", "stories"),
        _ => ("planets", "planets"),
    };
    view! {
        <article>
            <h1>"Not found"</h1>
            <p class="lead">{match galaxy {
                true => format!("There is no such {what}."),
                false => format!("This campaign has no such {what}."),
            }}</p>
            <div class="doit">
                <A href=open.address(&format!("/{place}")) attr:class="button quiet">{if galaxy { "Go to the galaxy".to_owned() } else { format!("Go to its {name}") }}</A>
            </div>
        </article>
    }
}
