//! The Kill Team games that players fight next.

use crate::api;
use crate::campaign::Open;
use crate::components::Sending;
use crate::galaxy::{self, Flag, PlaceField};
use crate::missions::MissionOf;
use crate::play::mine_in;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{CampaignDetails, GamePlan, NextGame, User};

/// One side of a game.
pub struct Side {
    /// The name of the kill team.
    pub name: String,
    /// The ID of the player who leads it in this game.
    pub player: String,
    /// The page of the kill team.
    pub address: String,
}

pub fn side(open: Open, player: &str, team: &str) -> Side {
    Side {
        name: open.team(team).map(|team| team.name).unwrap_or_default(),
        player: player.to_owned(),
        address: open.address(&format!("/teams/{team}")),
    }
}

/// Who fights whom, such as `The Lamplighters against Ninth Cog`.
pub fn sides(open: Open, game: &NextGame) -> String {
    let [one, other] = fighters(open, game).map(|side| side.name);
    format!("{one} against {other}")
}

fn fighters(open: Open, game: &NextGame) -> [Side; 2] {
    [
        side(open, &game.player_a_id, &game.team_a_id),
        side(open, &game.player_b_id, &game.team_b_id),
    ]
}

/// Whether the campaign has what a game needs: kill teams of two players.
pub fn can_play(open: Open) -> bool {
    open.teams.with(|teams| {
        let first = teams.first();
        first.is_some_and(|first| teams.iter().any(|team| team.owner_id != first.owner_id))
    })
}

pub const NEEDED: &str =
    "A game is between kill teams of two players. Add yours, and invite a friend who adds theirs.";

/// Instead of a form about a game, while there is nobody to play it.
#[component]
pub fn NobodyToPlay(title: &'static str) -> impl IntoView {
    let open = expect_context::<Open>();
    view! {
        <article>
            <h1>{title}</h1>
            <p class="lead">{NEEDED}</p>
            <div class="doit">
                <A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A>
                <A href=open.address("/players") attr:class="button quiet">"Invite a friend"</A>
            </div>
        </article>
    }
}

/// The teams that a form about a game starts with: the player's own, and that of another player if
/// there is no choice. Where nothing is clear, the player chooses.
pub fn likely_teams(open: Open) -> (String, String) {
    let me = expect_context::<User>().id;
    let teams = open.teams.get_untracked();
    let (mine, others): (Vec<_>, Vec<_>) = teams.into_iter().partition(|team| team.owner_id == me);
    let mine = mine.into_iter().next();
    let mut others = others.into_iter();
    let other = others.next().filter(|_| others.next().is_none());
    let id = |team: Option<shared::Team>| team.map(|team| team.id).unwrap_or_default();
    (id(mine), id(other))
}

/// The players who lead two teams, if both are chosen.
pub fn players(
    open: Open,
    one: RwSignal<String>,
    other: RwSignal<String>,
) -> Option<[galaxy::Side; 2]> {
    let side = |id: String| {
        let player = open.team(&id)?.owner_id;
        Some(galaxy::Side { player, team: id })
    };
    Some([side(one.get())?, side(other.get())?])
}

/// The game that two players fight next.
pub fn planned(open: Open, players: [&str; 2]) -> Option<NextGame> {
    open.next_games.with(|games| {
        let mut games = games.iter();
        let found = games.find(|game| players.iter().all(|player| game.has_player(player)));
        found.cloned()
    })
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
            let name = format!("{}, led by {}", team.name, open.player(&team.owner_id));
            view! { <option value=team.id.clone()>{name}</option> }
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
    view! {
        {field("one", "One side", one)}
        {field("other", "The other side", other)}
    }
}

/// A next game with what players can do about it.
#[component]
pub fn Next(
    game: NextGame,
    /// Whether the page is about something else, such as the planet.
    #[prop(optional)]
    small: bool,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let rows = fighters(open, &game).map(|side| {
        let led = format!("Led by {}", open.player(&side.player));
        view! {
            <li>
                <A href=side.address attr:class="row">
                    <Flag of=side.player />
                    <span><b>{side.name}</b><small>{led}</small></span>
                </A>
            </li>
        }
    });
    // Before the game, playing it comes first.
    let mine = mine_in(open, &game);
    let play = mine.as_ref().map(|team| {
        let address = open.address(&format!("/play?team={}", team.id));
        view! { <A href=address attr:class="button main">"Play this game"</A> }
    });
    let record = if mine.is_some() {
        "button quiet"
    } else {
        "button main"
    };
    let change = mine.is_some().then(|| {
        let address = open.address(&format!("/next-game?next={}", game.id));
        view! { <A href=address attr:class="button quiet">"Change the plan"</A> }
    });
    let form = Sending::default();
    let id = game.id.clone();
    let call_off = move |_| {
        let (id, gone) = (id.clone(), id.clone());
        form.send(
            async move { api::call_off_game(&open.id(), &id).await },
            move |()| {
                open.details
                    .update(|details| details.next_games.retain(|game| game.id != gone));
            },
        );
    };
    view! {
        {match small {
            true => view! { <h2>{format!("Next game: {}", sides(open, &game))}</h2> }.into_any(),
            false => view! {
                <p class="kind"><span>"Next game, at "{galaxy::link(open, &game.place)}</span></p>
                <h1>{sides(open, &game)}</h1>
            }
            .into_any(),
        }}
        <ul class="fighters">{rows.collect_view()}</ul>
        <MissionOf game=game.id.clone() mission=game.mission_id.clone() />
        {form.problem()}
        <div class="doit">
            {play}
            <A href=open.address(&format!("/record?next={}", game.id)) attr:class=record>"Record the result"</A>
            {change}
            <button type="button" class="quiet" on:click=call_off disabled=form.busy>"Call it off"</button>
        </div>
    }
}

/// A next game in a list.
pub fn row(open: Open, game: &NextGame) -> impl IntoView + use<> {
    let about = format!("At {}", galaxy::name(open, &game.place));
    let (address, sides) = (
        open.address(&format!("/galaxy/{}", game.place)),
        sides(open, game),
    );
    view! {
        <li>
            <A href=address attr:class="row">
                <span><b>{sides}</b><small>{about}</small></span>
            </A>
        </li>
    }
}

/// Where two players fight next, and with which teams.
#[component]
pub fn Plan() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Next game"));
    if !untrack(|| can_play(open)) {
        return view! { <NobodyToPlay title="Next game" /> }.into_any();
    }
    // The page of a planet leads here with the planet in the address, and a plan with its ID.
    let query = use_query_map().get_untracked();
    let before = query.get("next").and_then(|id| {
        let games = open.next_games.get_untracked();
        games.into_iter().find(|game| game.id == id)
    });
    let (place, one, other) = match before {
        Some(game) => (game.place, game.team_a_id, game.team_b_id),
        None => {
            let (one, other) = likely_teams(open);
            (query.get("place").unwrap_or_default(), one, other)
        }
    };
    let (place, one, other) = (
        RwSignal::new(place),
        RwSignal::new(one),
        RwSignal::new(other),
    );
    let me = StoredValue::new(expect_context::<User>().id);
    // The rules say it before the player sends anything.
    let refused = Memo::new(move |_| {
        let place = place.with(|place| place.parse().ok())?;
        let sides = players(open, one, other)?;
        let players = sides.each_ref().map(|side| side.player.as_str());
        me.with_value(|me| {
            let war = open.galaxy.war;
            war.with(|war| war.can_plan(me, place, players).err())
        })
    });
    let replaces = move || {
        let sides = players(open, one, other)?;
        let [one, other] = sides.each_ref().map(|side| side.player.as_str());
        let game = planned(open, [one, other]).filter(|_| one != other)?;
        let at = galaxy::name(open, &game.place);
        Some(
            view! { <p class="hint">{format!("These two players plan to fight at {at}. This takes its place.")}</p> },
        )
    };

    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let plan = GamePlan {
            place: place.get_untracked(),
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
    let ready = move || {
        are_two(one, other) && !place.with(String::is_empty) && refused.with(Option::is_none)
    };
    view! {
        <article>
            <h1>"Next game"</h1>
            <p class="lead">"Where do you fight, and with which kill teams? You play it on the tabletop. Here, everyone sees it coming."</p>
            <form on:submit=save>
                <PlaceField place />
                <Sides one other />
                {replaces}
                {move || refused.get().map(|why| view! { <p class="wrong" role="alert">{why}</p> })}
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || !ready()>"Plan this game"</button>
            </form>
        </article>
    }
    .into_any()
}
