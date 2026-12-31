//! The first page: a planet that is fought over behind the way in, and behind the player's
//! Wars, where it is the planet of the next game.

use crate::BASE;
use crate::api::{self, Problem};
use crate::components::{A, Icon, Load, Menu, NEXT, ToAccount, set_title};
use crate::galaxy;
use crate::games;
use crate::map3d::{Map3d, field, load_map_later, picture_of, save_picture, wants_calm};
use crate::page::{save_page, take_over};
use ::galaxy::address::Address;
use ::galaxy::kind::{self, Kind};
use ::galaxy::place::Place;
use ::galaxy::shape::Shape;
use ::galaxy::stars;
use ::galaxy::war::War;
use futures::future::join_all;
use leptos::ev::Custom;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::{Campaign, CampaignDetails, Planet, PlanetKind, Ships, User, WarDetails};
use wasm_bindgen::{JsCast, JsValue};

/// A planet, and the colours and ships of the two sides that fight over it.
#[derive(Clone)]
pub struct Contested {
    planet: Planet,
    sides: Option<[(&'static str, Ships); 2]>,
    /// The light of its star, if that is not like the sun.
    star: Option<[f32; 3]>,
}

/// The planet for whoever is not in a War yet. It belongs to nobody.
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
        sides: Some(["#ffc04d", "#ff4f6d"].map(|colour| (colour, Ships::default()))),
        star: None,
    }
}

impl Contested {
    /// What tells its picture from the pictures of others.
    fn key(&self) -> String {
        format!(
            "{:?} {} {:?}",
            self.planet.kind, self.planet.seed, self.sides
        )
    }

    /// The picture that comes with the app: for the sign-in screen of this very planet, otherwise
    /// of one like it.
    fn usual_picture(&self) -> String {
        let name = match self.planet.kind {
            _ if self.key() == unknown().key() => "sign-in",
            PlanetKind::Hive => "hive",
            PlanetKind::Death => "death",
            PlanetKind::Ice => "ice",
            PlanetKind::Desert => "desert",
            PlanetKind::Forge => "forge",
        };
        format!("{BASE}/pictures/{name}.webp")
    }
}

/// How far from their star the planets are, and the angle between two of them. The view flies from
/// one to the next, so they are not close together.
const DISTANCE: f32 = 12.0;
const APART: f32 = 2.4;

/// One of these planets, larger than the screen, behind the page. It only decorates the page, which
/// is the same without it. A picture shows until the planet is drawn completely, or for good where
/// that does not work: of this planet on the last visit, or else of one like it.
#[component]
pub fn Backdrop(
    planets: Vec<Contested>,
    /// The place in the list of the one that shows.
    #[prop(into)]
    shown: Signal<usize>,
) -> impl IntoView {
    let first = shown.get_untracked();
    let key = planets[first].key();
    let is_unknown = key == unknown().key();
    let pictures: Vec<_> = planets
        .iter()
        .map(|one| (one.key(), one.usual_picture()))
        .collect();
    let pictures = StoredValue::new(pictures);
    let planet = move || pictures.with_value(|pictures| pictures[shown.get()].0.clone());
    let fought: Vec<_> = planets.iter().map(|one| one.sides.is_some()).collect();
    let fought = move || (fought[shown.get()] && !is_unknown).then_some("");
    let usual = move || pictures.with_value(|pictures| pictures[shown.get()].1.clone());
    let picture = move || picture_of(&planet()).unwrap_or_else(usual);
    let sunlight = kind::colour(5_800.0);
    let stars: Vec<_> = planets
        .iter()
        .map(|one| one.star.unwrap_or(sunlight))
        .collect();
    let stars = StoredValue::new(stars);
    let wars = planets.iter().enumerate().filter_map(|(index, one)| {
        let sides = one.sides?;
        let (colours, ships) = (sides.map(|side| side.0), sides.map(|side| side.1));
        Some(serde_json::json!({ "planet": index, "colours": colours, "ships": ships }))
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
    let (drawn, complete) = (RwSignal::new(false), RwSignal::new(false));
    // The first drawing is less sharp than the picture. A flight to another planet is not in it.
    let ready = move || complete.get() || drawn.get() && shown.get() != first;
    let told =
        window_event_listener(
            Custom::new("map3d"),
            move |event: web_sys::CustomEvent| match field(&event.detail(), "type")
                .as_string()
                .as_deref()
            {
                Some("ready") => drawn.set(true),
                Some("complete") => {
                    let canvas = place
                        .get_untracked()
                        .and_then(|place| place.first_element_child());
                    if let (false, true, false, Some(canvas)) = (
                        complete.get_untracked(),
                        shown.get_untracked() == first,
                        is_unknown,
                        canvas,
                    ) {
                        save_picture(&key, &canvas);
                    }
                    complete.set(true);
                }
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
        take_over();
        save_page();
        let (bodies, wars) = (bodies.clone(), wars.clone());
        spawn_local(async move {
            let loaded = load_map_later().await;
            // The player may be somewhere else by now, where the map shows something else.
            let Some(index) = shown.try_get_untracked() else {
                return;
            };
            let open = |loaded: JsValue| {
                let loaded: Map3d = loaded.unchecked_into();
                loaded.open(&place, &bodies, wants_calm())?;
                loaded.set_wars(&wars)?;
                let [red, green, blue] = stars.with_value(|stars| stars[index]);
                loaded.set_star(red, green, blue)?;
                loaded.start_at(index)?;
                Ok::<_, JsValue>(loaded)
            };
            if let Ok(loaded) = loaded.and_then(open) {
                map.set(Some(loaded));
            }
        });
    });
    Effect::new(move |_| {
        let shown = shown.get();
        if let Some(map) = map.get() {
            let [red, green, blue] = stars.with_value(|stars| stars[shown]);
            let _ = map.set_star(red, green, blue);
            let _ = map.select_planet(Some(shown));
        }
    });
    view! {
        <div class="backdrop" class:ready=ready aria-hidden="true">
            <img src=picture alt="" decoding="sync" data-planet=planet data-usual=usual data-fought=fought />
            <div node_ref=place></div>
        </div>
    }
}

/// What the page says about a War, from the campaign in it with the most to see, and the planet
/// behind it.
#[derive(Clone)]
struct Front {
    id: String,
    name: String,
    /// The ID of that campaign.
    campaign: String,
    /// Such as `Next game, at Firstlight V in Firstlight`.
    about: Option<String>,
    title: String,
    /// What the campaign is about, while nobody has played.
    description: String,
    planet: Contested,
    /// How much there is to see, the least first.
    order: u8,
}

/// The player's Wars, those with a next game first. Without an answer about a campaign, its War still
/// has its name here.
async fn fronts(me: String) -> Result<Vec<Front>, Problem> {
    let wars = api::wars().await?;
    let mut fronts = join_all(wars.into_iter().map(|war| lead(war, &me))).await;
    fronts.sort_by_key(|front| front.as_ref().map(|front| front.order));
    Ok(fronts.into_iter().flatten().collect())
}

/// What there is to say about a War. It has at least one campaign, the latest first.
async fn lead(war: WarDetails, me: &str) -> Option<Front> {
    let name = &war.war.name;
    let fronts = war.campaigns.into_iter().map(async |one| {
        let campaign = one.campaign;
        let known = futures::try_join!(
            api::campaign(campaign.id.clone()),
            galaxy::load(campaign.id.clone())
        );
        let known = known.ok();
        let known = known.map(|(details, entries)| (details, War::of(&campaign.id, &entries)));
        front(name, campaign, known, me)
    });
    let fronts = join_all(fronts).await;
    fronts.into_iter().min_by_key(|front| front.order)
}

/// The light of a star, as it is in the galaxy.
fn light_of(system: Address) -> Option<[f32; 3]> {
    let star = stars::find(&Shape::new(), system)?;
    let kind = Kind::of(system.cell.level(), star);
    Some(kind::colour(kind.heat))
}

fn front(name: &str, campaign: Campaign, known: Option<(CampaignDetails, War)>, me: &str) -> Front {
    let mut front = Front {
        id: campaign.war_id,
        name: name.to_owned(),
        campaign: campaign.id,
        title: name.to_owned(),
        about: None,
        description: campaign.description,
        planet: unknown(),
        order: 3,
    };
    let Some((details, war)) = known else {
        return front;
    };
    let find = |id: &str| details.teams.iter().find(|team| team.id == id);
    let team = |id: &str| find(id).map(|team| team.name.as_str()).unwrap_or_default();
    let ships = |id: &str| find(id).map(|team| team.ships).unwrap_or_default();
    let mine = details.next_games.iter().find(|game| game.has_player(me));
    let next = mine.or(details.next_games.first());
    let latest = details.battles.iter().find(|battle| battle.is_confirmed());
    let (place, sides) = if let Some(game) = next {
        front.order = if mine.is_some() { 0 } else { 1 };
        let [one, other] = [&game.team_a_id, &game.team_b_id].map(|id| team(id));
        front.title = format!("{one} against {other}");
        front.about = Some("Next game".to_owned());
        let sides = [
            (&game.player_a_id, &game.team_a_id),
            (&game.player_b_id, &game.team_b_id),
        ];
        let sides = sides.map(|(player, team)| (galaxy::colour_in(&details, player), ships(team)));
        (game.place.parse().ok(), Some(sides))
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
        front.planet = Contested {
            planet,
            sides,
            star: light_of(place.system),
        };
    }
    front
}

/// The Wars of the player, one of them large.
#[component]
pub fn Wars() -> impl IntoView {
    set_title("Wars");
    on_cleanup(take_over);
    let me = expect_context::<User>().id;
    let me = StoredValue::new(me);
    view! {
        <div class="front">
            <header class="top">
                <Menu name="Mimir">
                    <A href="/new">"New War"</A>
                    <A href="/join">"Join with a code"</A>
                    <A href="/sheets">"Stats and rules"</A>
                    <A href="/missions">"Missions and terrain"</A>
                </Menu>
                <ToAccount />
            </header>
            <Load what="your Wars" from=move || fronts(me.get_value()) show=show page=true />
        </div>
    }
}

fn show(fronts: Vec<Front>) -> impl IntoView {
    if fronts.is_empty() {
        return view! {
            <Backdrop planets=vec![unknown()] shown=0 />
            <main id="content" tabindex="-1">
                <h1>"Wars"</h1>
                <p class="lead">"You are not in a War yet. Start one for your group, or join a friend's with the code they sent you."</p>
                <div class="doit">
                    <A href="/new" attr:class="button main">"New War"</A>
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
                <A href=format!("/wars/{}", front.id) attr:class="button main">{format!("Open {}", front.name)}</A>
                <A href=format!("/campaigns/{}", front.campaign) attr:class="button quiet">"Go to the campaign"</A>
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
