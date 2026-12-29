//! The page of a faction, which kill teams fight for.

use crate::campaign::Open;
use crate::components::{Emblem, Missing};
use crate::games;
use crate::stories::StoriesAbout;
use crate::teams;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use shared::{Battle, LinkKind};

#[component]
pub fn Faction() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    move || {
        let id = params.with(|params| params.get("faction"));
        let Some((index, faction)) = id.and_then(|id| open.faction(&id)) else {
            return view! { <Missing what="faction" teams=true /> }.into_any();
        };
        let title = faction.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let id = StoredValue::new(faction.id.clone());
        let is_its = move |team: &shared::Team| id.with_value(|id| id == &team.faction_id);
        let fighting = move || {
            let teams = teams::list(open, is_its);
            (!teams.is_empty()).then(|| view! { <h2>"Its kill teams"</h2><ul>{teams}</ul> })
        };
        let fought = move || {
            let teams = open.teams.get();
            let fights = |battle: &Battle| {
                let mut its = teams.iter().filter(|team| is_its(team));
                its.any(|team| battle.has_team(&team.id))
            };
            games::list(open, "Its games", fights)
        };
        view! {
            <article>
                <p class="kind"><Emblem of=Some((index, faction.colour)) />"Faction"</p>
                <h1>{faction.name}</h1>
                {fighting}
                <StoriesAbout kind=LinkKind::Faction id=faction.id />
                {fought}
            </article>
        }
        .into_any()
    }
}
