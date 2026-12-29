//! The Kill Team game that a campaign plays next.

use crate::api;
use crate::campaign::Open;
use crate::components::{Emblem, Sending};
use crate::missions::MissionOf;
use crate::play::mine_in;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{CampaignDetails, GamePlan, NextGame, User};

/// One side of a game: a kill team, or only a faction if the game is from before there were teams.
pub struct Side {
    pub name: String,
    /// As an `Emblem` takes it.
    pub emblem: Option<(usize, String)>,
    /// Its page.
    pub address: String,
}

pub fn side(open: Open, faction: &str, team: Option<&str>) -> Side {
    let found = open.faction(faction);
    let emblem = found
        .as_ref()
        .map(|(index, faction)| (*index, faction.colour.clone()));
    match team.and_then(|id| open.team(id)) {
        Some(team) => Side {
            name: team.name,
            emblem,
            address: open.address(&format!("/teams/{}", team.id)),
        },
        None => Side {
            name: found.map(|(_, faction)| faction.name).unwrap_or_default(),
            emblem,
            address: open.address(&format!("/factions/{faction}")),
        },
    }
}

/// Who fights whom, such as `The Lamplighters against Ninth Cog`.
pub fn sides(open: Open, game: &NextGame) -> String {
    let [one, other] = fighters(open, game).map(|side| side.name);
    format!("{one} against {other}")
}

pub fn fighters(open: Open, game: &NextGame) -> [Side; 2] {
    [
        side(open, &game.side_a_id, game.team_a_id.as_deref()),
        side(open, &game.side_b_id, game.team_b_id.as_deref()),
    ]
}

/// Whether the campaign has what a game needs.
pub fn can_play(open: Open) -> bool {
    open.teams.with(|teams| teams.len() >= 2)
        && open.map.with_untracked(|map| !map.planets.is_empty())
}

/// Instead of a form about a game, while there is nobody to play it.
#[component]
pub fn NobodyToPlay(title: &'static str) -> impl IntoView {
    let open = expect_context::<Open>();
    view! {
        <article>
            <h1>{title}</h1>
            <p class="lead">"A game is between two kill teams. Add them first."</p>
            <div class="doit"><A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A></div>
        </article>
    }
}

/// The teams that a form about a game starts with: the player's own, and the other one if there is
/// no choice. Where nothing is clear, the player chooses.
pub fn likely_teams(open: Open) -> (String, String) {
    let me = expect_context::<User>().id;
    let teams = open.teams.get_untracked();
    let mine = teams.iter().find(|team| team.owner_id == me);
    let mine = mine.map(|team| team.id.clone()).unwrap_or_default();
    let mut others = teams.into_iter().filter(|team| team.id != mine);
    let other = match (others.next(), others.next()) {
        (Some(only), None) => only.id,
        _ => String::new(),
    };
    (mine, other)
}

/// Whether both sides are chosen, and not the same.
pub fn are_two(one: RwSignal<String>, other: RwSignal<String>) -> bool {
    one.with(|one| other.with(|other| !one.is_empty() && !other.is_empty() && one != other))
}

/// Chooses the two kill teams of a game.
#[component]
pub fn Sides(one: RwSignal<String>, other: RwSignal<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let teams = open.teams.get_untracked();
    let field = |id: &'static str, label: &'static str, value: RwSignal<String>| {
        let teams = teams.iter().map(|team| {
            view! { <option value=team.id.clone()>{team.name.clone()}</option> }
        });
        view! {
            <div class="field">
                <label for=id>{label}</label>
                <select id=id required bind:value=value>
                    <option value="">"Choose a kill team"</option>
                    {teams.collect_view()}
                </select>
            </div>
        }
    };
    let same = move || one.with(|one| !one.is_empty() && other.with(|other| one == other));
    view! {
        {field("one", "One side", one)}
        {field("other", "The other side", other)}
        {move || same().then(|| view! { <p class="wrong" role="alert">"Choose two different kill teams."</p> })}
    }
}

/// The next game at the top of the overview.
#[component]
pub fn Next(game: NextGame) -> impl IntoView {
    let open = expect_context::<Open>();
    let planet = open.planet_name(&game.planet_id);
    let factions = [&game.side_a_id, &game.side_b_id].map(|id| open.faction(id));
    let mut factions = factions
        .map(|found| found.map(|(_, faction)| faction.name))
        .into_iter();
    let rows = fighters(open, &game).map(|side| {
        // Only a side without a team already has the name of its faction.
        let faction = factions.next().flatten().filter(|name| name != &side.name);
        view! {
            <li>
                <A href=side.address attr:class="row">
                    <Emblem of=side.emblem />
                    <span><b>{side.name}</b>{faction.map(|name| view! { <small>{format!("For {name}")}</small> })}</span>
                </A>
            </li>
        }
    });
    // Before the game, playing it comes first.
    let plays = mine_in(open, &game).is_some();
    let record = if plays { "button quiet" } else { "button main" };
    let form = Sending::default();
    let call_off = move |_| {
        form.send(
            async move { api::call_off_game(&open.id()).await },
            move |()| open.details.update(|details| details.next_game = None),
        );
    };
    view! {
        <p class="kind">
            "Next game, at "
            <A href=open.address(&format!("/planets/{}", game.planet_id))>{planet}</A>
        </p>
        <h1>{sides(open, &game)}</h1>
        <ul class="fighters">{rows.collect_view()}</ul>
        <MissionOf game=game.id.clone() mission=game.mission_id.clone() />
        {form.problem()}
        <div class="doit">
            {plays.then(|| view! { <A href=open.address("/play") attr:class="button main">"Play this game"</A> })}
            <A href=open.address("/record") attr:class=record>"Record the result"</A>
            <A href=open.address("/next-game") attr:class="button quiet">"Change the plan"</A>
            <button type="button" class="quiet" on:click=call_off disabled=form.busy>"Call it off"</button>
        </div>
    }
}

/// Where the next game is, and who fights.
#[component]
pub fn Plan() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Next game"));
    let map = open.map.get_untracked();
    if !untrack(|| can_play(open)) {
        return view! { <NobodyToPlay title="Next game" /> }.into_any();
    }
    let before = open
        .details
        .with_untracked(|details| details.next_game.clone());
    // The page of a planet leads here with the planet in the address.
    let asked = use_query_map().with_untracked(|query| query.get("planet"));
    let asked = asked.filter(|id| map.planets.iter().any(|planet| &planet.id == id));
    let (planned, one, other) = match before {
        Some(game) => (
            Some(game.planet_id),
            game.team_a_id.unwrap_or_default(),
            game.team_b_id.unwrap_or_default(),
        ),
        None => {
            let (one, other) = likely_teams(open);
            (None, one, other)
        }
    };
    let planet = asked.or(planned);
    let planet = RwSignal::new(planet.unwrap_or_else(|| map.planets[0].id.clone()));
    let (one, other) = (RwSignal::new(one), RwSignal::new(other));

    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let plan = GamePlan {
            planet_id: planet.get_untracked(),
            team_a_id: one.get_untracked(),
            team_b_id: other.get_untracked(),
        };
        let done = async move {
            api::plan_game(&open.id(), &plan).await?;
            // Someone else may have planned at the same time, so this asks what counts now.
            api::campaign(open.id()).await
        };
        form.send(done, move |details: CampaignDetails| {
            open.details.set(details);
            navigate(&open.address(""), Default::default());
        });
    };
    let planets = map.planets.iter().map(|planet| {
        view! { <option value=planet.id.clone()>{planet.name.clone()}</option> }
    });
    let planets = planets.collect_view();
    view! {
        <article>
            <h1>"Next game"</h1>
            <p class="lead">"Where do you fight, and who against whom? You play it on the tabletop. Here, everyone sees it coming."</p>
            <form on:submit=save>
                <div class="field">
                    <label for="planet">"Planet"</label>
                    <select id="planet" bind:value=planet>{planets}</select>
                </div>
                <Sides one other />
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || !are_two(one, other)>"Plan this game"</button>
            </form>
        </article>
    }
    .into_any()
}
