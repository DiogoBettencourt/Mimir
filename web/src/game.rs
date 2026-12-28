//! The Kill Team game that a campaign plays next.

use crate::api;
use crate::campaign::Open;
use crate::components::{Emblem, Sending};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{CampaignDetails, Faction, GamePlan, NextGame};

/// Who fights whom, such as `Ashen Concord against Rust Synod`.
pub fn sides(open: Open, game: &NextGame) -> String {
    let [one, other] = fighters(open, game).map(|(_, faction)| faction.name);
    format!("{one} against {other}")
}

/// The two factions, and their places in the campaign's list.
pub fn fighters(open: Open, game: &NextGame) -> [(usize, Faction); 2] {
    open.map.with_value(|map| {
        [&game.side_a_id, &game.side_b_id].map(|id| {
            let index = map.factions.iter().position(|faction| &faction.id == id);
            let index = index.unwrap_or_default();
            (index, map.factions[index].clone())
        })
    })
}

/// The next game at the top of the overview.
#[component]
pub fn Next(game: NextGame) -> impl IntoView {
    let open = expect_context::<Open>();
    let planet = open.map.with_value(|map| {
        let planet = map
            .planets
            .iter()
            .find(|planet| planet.id == game.planet_id);
        planet.map(|planet| planet.name.clone())
    });
    let rows = fighters(open, &game).map(|(index, faction)| {
        let emblem = Some((index, faction.colour));
        let name = faction.name;
        view! {
            <li>
                <A href=open.address(&format!("/factions/{}", faction.id)) attr:class="row">
                    <Emblem of=emblem />
                    <span><b>{name}</b></span>
                </A>
            </li>
        }
    });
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
        {form.problem()}
        <div class="doit">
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
    let map = open.map.get_value();
    if map.planets.is_empty() || map.factions.len() < 2 {
        return view! {
            <article>
                <h1>"Next game"</h1>
                <p class="lead">"A game needs a planet and two factions. This campaign does not have them."</p>
            </article>
        }
        .into_any();
    }
    let before = open
        .details
        .with_untracked(|details| details.next_game.clone());
    // The page of a planet leads here with the planet in the address.
    let asked = use_query_map().with_untracked(|query| query.get("planet"));
    let asked = asked.filter(|id| map.planets.iter().any(|planet| &planet.id == id));
    let first = |place: usize| map.factions[place].id.clone();
    let (planned, one, other) = match before {
        Some(game) => (Some(game.planet_id), game.side_a_id, game.side_b_id),
        None => (None, first(0), first(1)),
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
            side_a_id: one.get_untracked(),
            side_b_id: other.get_untracked(),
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
    let factions = || {
        let factions = map.factions.iter().map(|faction| {
            view! { <option value=faction.id.clone()>{faction.name.clone()}</option> }
        });
        factions.collect_view()
    };
    let same = move || one.get() == other.get();
    view! {
        <article>
            <h1>"Next game"</h1>
            <p class="lead">"Where do you fight, and who against whom? You play it on the tabletop. Here, everyone sees it coming."</p>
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
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || same()>"Plan this game"</button>
            </form>
        </article>
    }
    .into_any()
}
