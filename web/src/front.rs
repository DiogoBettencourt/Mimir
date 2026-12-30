//! The first page: a planet that is fought over behind the way in, and behind the player's
//! campaigns, where it is the planet of the next game.

use crate::api::{self, Problem};
use crate::components::{Icon, Load, Menu, NEXT, ToAccount, set_title};
use crate::galaxy;
use crate::games;
use crate::map3d::{Map3d, field, load_map, wants_calm};
use ::galaxy::place::Place;
use ::galaxy::war::War;
use futures::future::join_all;
use leptos::ev::Custom;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use shared::{Campaign, CampaignDetails, Planet, PlanetKind, User};
use wasm_bindgen::{JsCast, JsValue};

/// A planet, and the colours of the two sides that fight over it.
#[derive(Clone)]
pub struct Contested {
    planet: Planet,
    sides: Option<[&'static str; 2]>,
}

/// The planet for whoever is not in a campaign yet. It belongs to nobody.
pub fn unknown() -> Contested {
    let planet = Planet {
        name: String::new(),
        kind: PlanetKind::Hive,
        seed: 117,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        radius: 1.0,
    };
    Contested {
        planet,
        sides: Some(["#ffc04d", "#ff4f6d"]),
    }
}

/// How far from their star the planets are, and the angle between two of them. The view flies from
/// one to the next, so they are not close together.
const DISTANCE: f32 = 12.0;
const APART: f32 = 2.4;

/// One of these planets, larger than the screen, behind the page. It only decorates the page, which
/// is the same without it.
#[component]
pub fn Backdrop(
    planets: Vec<Contested>,
    /// The place in the list of the one that shows.
    #[prop(into)]
    shown: Signal<usize>,
) -> impl IntoView {
    let wars = planets.iter().enumerate().filter_map(|(index, one)| {
        let colours = one.sides?;
        Some(serde_json::json!({ "planet": index, "colours": colours }))
    });
    let wars = serde_json::Value::from_iter(wars).to_string();
    let wars = js_sys::JSON::parse(&wars).unwrap_or_default();
    let bodies = planets.into_iter().enumerate().map(|(index, one)| {
        let (sin, cos) = (index as f32 * APART).sin_cos();
        Planet {
            x: DISTANCE * cos,
            y: 0.0,
            z: DISTANCE * sin,
            ..one.planet
        }
    });
    let bodies = serde_json::to_string(&bodies.collect::<Vec<_>>()).unwrap_or_default();

    let place = NodeRef::<html::Div>::new();
    let map = RwSignal::new_local(None::<Map3d>);
    let (ready, flat) = (RwSignal::new(false), RwSignal::new(false));
    let told =
        window_event_listener(
            Custom::new("map3d"),
            move |event: web_sys::CustomEvent| match field(&event.detail(), "type")
                .as_string()
                .as_deref()
            {
                Some("ready") => ready.set(true),
                Some("failed") => flat.set(true),
                _ => {}
            },
        );
    on_cleanup(move || {
        told.remove();
        if let Some(Some(map)) = map.try_get_untracked() {
            let _ = map.pause();
        }
    });
    Effect::new(move |_| {
        let Some(place) = place.get() else { return };
        let (bodies, wars) = (bodies.clone(), wars.clone());
        spawn_local(async move {
            let loaded = load_map().await;
            // The player may be somewhere else by now, where the map shows something else.
            let Some(index) = shown.try_get_untracked() else {
                return;
            };
            let open = |loaded: JsValue| {
                let loaded: Map3d = loaded.unchecked_into();
                loaded.open(&place, &bodies, wants_calm())?;
                loaded.set_wars(&wars)?;
                loaded.start_at(index)?;
                Ok::<_, JsValue>(loaded)
            };
            match loaded.and_then(open) {
                Ok(loaded) => map.set(Some(loaded)),
                Err(_) => flat.set(true),
            }
        });
    });
    Effect::new(move |_| {
        let shown = shown.get();
        if let Some(map) = map.get() {
            let _ = map.select_planet(Some(shown));
        }
    });
    view! {
        <div class="backdrop" class:ready=ready class:flat=flat aria-hidden="true"><div node_ref=place></div></div>
    }
}

/// What the page says about a campaign, and the planet behind it.
#[derive(Clone)]
struct Front {
    id: String,
    name: String,
    /// Such as `Next game, at Firstlight V in Firstlight`.
    about: Option<String>,
    title: String,
    /// What the campaign is about, while nobody has played.
    description: String,
    planet: Contested,
    /// How much there is to see, the least first.
    order: u8,
}

/// The player's campaigns, those with a next game first. Without an answer about one of them, its
/// name still leads there.
async fn fronts(me: String) -> Result<Vec<Front>, Problem> {
    let campaigns = api::campaigns().await?;
    let fronts = campaigns.into_iter().map(async |campaign| {
        let known = futures::try_join!(
            api::campaign(campaign.id.clone()),
            galaxy::load(campaign.id.clone())
        );
        let known = known.ok();
        let known = known.map(|(details, entries)| (details, War::of(&entries)));
        front(campaign, known, &me)
    });
    let mut fronts = join_all(fronts).await;
    fronts.sort_by_key(|front| front.order);
    Ok(fronts)
}

fn front(campaign: Campaign, known: Option<(CampaignDetails, War)>, me: &str) -> Front {
    let mut front = Front {
        id: campaign.id,
        title: campaign.name.clone(),
        name: campaign.name,
        about: None,
        description: campaign.description,
        planet: unknown(),
        order: 3,
    };
    let Some((details, war)) = known else {
        return front;
    };
    let team = |id: &str| {
        let team = details.teams.iter().find(|team| team.id == id);
        team.map(|team| team.name.as_str()).unwrap_or_default()
    };
    let mine = details.next_games.iter().find(|game| game.has_player(me));
    let next = mine.or(details.next_games.first());
    let latest = details.battles.iter().find(|battle| battle.is_confirmed());
    let colours = |one: &str, other: &str| {
        Some([one, other].map(|player| galaxy::colour_in(&details, player)))
    };
    let (place, sides) = if let Some(game) = next {
        front.order = if mine.is_some() { 0 } else { 1 };
        let [one, other] = [&game.team_a_id, &game.team_b_id].map(|id| team(id));
        front.title = format!("{one} against {other}");
        front.about = Some("Next game".to_owned());
        let sides = colours(&game.player_a_id, &game.player_b_id);
        (game.place.parse().ok(), sides)
    } else if let Some(battle) = latest {
        front.order = 2;
        let [one, other] = [&battle.team_a_id, &battle.team_b_id].map(|id| team(id));
        front.title = games::ended(battle.outcome, one, other);
        front.about = Some("Latest game".to_owned());
        // Nobody fights there any more.
        (battle.place.parse().ok(), None)
    } else {
        let start = Place {
            system: war.home(),
            planet: Some(1),
        };
        (Some(start), None)
    };
    let Some(place): Option<Place> = place else {
        return front;
    };
    let system = war.system(place.system);
    let number = usize::from(place.planet.unwrap_or(1)).saturating_sub(1);
    if let Some(planet) = system.map().into_iter().nth(number) {
        let at = format!(", at {} in {}", planet.name, system.name);
        front.about = front.about.map(|about| about + &at);
        front.planet = Contested { planet, sides };
    }
    front
}

/// The campaigns of the player, one of them large.
#[component]
pub fn Campaigns() -> impl IntoView {
    set_title("Campaigns");
    let me = expect_context::<User>().id;
    let me = StoredValue::new(me);
    view! {
        <div class="front">
            <header class="top">
                <Menu name="Mimir">
                    <A href="/new">"New campaign"</A>
                    <A href="/join">"Join with a code"</A>
                    <A href="/sheets">"Stats and rules"</A>
                    <A href="/missions">"Missions and terrain"</A>
                </Menu>
                <ToAccount />
            </header>
            <Load what="your campaigns" from=move || fronts(me.get_value()) show=show page=true />
        </div>
    }
}

fn show(fronts: Vec<Front>) -> impl IntoView {
    if fronts.is_empty() {
        return view! {
            <Backdrop planets=vec![unknown()] shown=0 />
            <main id="content" tabindex="-1">
                <h1>"Campaigns"</h1>
                <p class="lead">"You are not in a campaign yet. Start one for your group, or join a friend's with the code they sent you."</p>
                <div class="doit">
                    <A href="/new" attr:class="button main">"New campaign"</A>
                    <A href="/join" attr:class="button quiet">"Join with a code"</A>
                </div>
            </main>
        }
        .into_any();
    }
    let planets = fronts.iter().map(|front| front.planet.clone()).collect();
    let chosen = RwSignal::new(0);
    let page = NodeRef::<html::Main>::new();
    let choose = move |index| {
        chosen.set(index);
        // The button that was pressed is gone, and the page says something else now.
        if let Some(page) = page.get_untracked() {
            let _ = page.focus();
        }
    };
    let content = move || {
        let chosen = chosen.get();
        let front = fronts[chosen].clone();
        let is_new = front.about.is_none() && !front.description.is_empty();
        let others = fronts.iter().cloned().enumerate();
        let others = others.filter(|(index, _)| *index != chosen);
        let others = others.map(|(index, front)| {
            let about = front
                .about
                .or((!front.description.is_empty()).then_some(front.description));
            view! {
                <li><button type="button" class="row" on:click=move |_| choose(index)>
                    <span><b>{front.name}</b><small>{about}</small></span>
                    <Icon path=NEXT />
                </button></li>
            }
        });
        let others = others.collect_view();
        view! {
            {front.about.map(|about| view! { <p class="kind">{about}</p> })}
            <h1>{front.title}</h1>
            {is_new.then(|| view! { <p class="lead">{front.description}</p> })}
            <div class="doit">
                <A href=format!("/campaigns/{}", front.id) attr:class="button main">{format!("Open {}", front.name)}</A>
            </div>
            <ul class="others">{others}</ul>
        }
    };
    view! {
        <Backdrop planets shown=chosen />
        <main id="content" tabindex="-1" node_ref=page>{content}</main>
    }
    .into_any()
}
