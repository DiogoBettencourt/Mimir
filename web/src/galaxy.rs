//! The galaxy of a campaign: who holds which system and planet, where players are and fight, and
//! the way to record a game there. The rules are in the `galaxy` crate.

mod build;
mod sky;

pub use build::Build;
pub use sky::Sky;

use crate::api::{self, Problem};
use crate::campaign::Open;
use crate::components::Sending;
use crate::game::{Sides, are_two, can_play, likely_teams};
use crate::games;
use crate::planets::{Missing, count};
use crate::stories::StoriesAbout;
use ::galaxy::address::Address;
use ::galaxy::place::Place;
use ::galaxy::planets::StarSystem;
use ::galaxy::setting::Setting;
use ::galaxy::stars;
use ::galaxy::war::{Deed, Entry, Fought, RULES, Side, War, can_take_back};
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_location, use_navigate, use_params_map, use_query_map};
use shared::{LinkKind, User};

/// What the pages and the view next to them share.
#[derive(Clone, Copy)]
pub struct Galaxy {
    /// Everything that players did there.
    pub entries: RwSignal<Vec<Entry>>,
    pub war: Memo<War>,
    /// The system or the planet whose page is open.
    pub place: Memo<Option<Place>>,
    /// Whether a page about the galaxy is open.
    pub shown: Memo<bool>,
    /// Whether the view is among the planets of the system, instead of among the stars.
    pub inside: RwSignal<bool>,
    /// The system as a player is changing it, and the planet that they work on.
    pub draft: RwSignal<Option<StarSystem>>,
    pub working_on: RwSignal<Option<usize>>,
    /// What the galaxy says about the star, once it is there.
    star: RwSignal<Option<Star>>,
    /// Asks the view to show the whole galaxy, or to measure its speed.
    home: Trigger,
    measure: Trigger,
    measured: RwSignal<String>,
    /// Whether the zones show.
    zoned: RwSignal<bool>,
    /// A setting that a player wants to import, as the text of its file.
    import: RwSignal<Option<String>>,
    importing: Sending,
}

#[derive(Debug, Clone, PartialEq)]
struct Star {
    address: Address,
    /// Nothing if there is no star at this address.
    kind: Option<String>,
}

impl Galaxy {
    /// For the campaign whose address is open.
    pub fn new(entries: Vec<Entry>) -> Self {
        let entries = RwSignal::new(entries);
        let params = use_params_map();
        let path = use_location().pathname;
        Self {
            entries,
            war: Memo::new(move |_| entries.with(|entries| War::of(entries))),
            place: Memo::new(move |_| {
                params.with(|params| params.get("place").and_then(|text| text.parse().ok()))
            }),
            shown: Memo::new(move |_| path.with(|path| path.split('/').nth(3) == Some("galaxy"))),
            inside: RwSignal::new(false),
            draft: RwSignal::new(None),
            working_on: RwSignal::new(None),
            star: RwSignal::new(None),
            home: Trigger::new(),
            measure: Trigger::new(),
            measured: RwSignal::new(String::new()),
            zoned: RwSignal::new(true),
            import: RwSignal::new(None),
            importing: Sending::default(),
        }
    }
}

/// Colours that differ from each other and from the stars, one for each player.
const COLOURS: [&str; 8] = [
    "#58b2ff", "#ff8a5c", "#83da5c", "#e08cff", "#ffd24a", "#5ce0d0", "#ff7aa2", "#b9b4ff",
];

pub fn colour(open: Open, player: &str) -> &'static str {
    let place = open.details.with(|details| {
        let mut players = details.players.iter();
        players.position(|one| one.id == player)
    });
    COLOURS[place.unwrap_or_default() % COLOURS.len()]
}

/// The mark of the player who holds something, or an empty one.
#[component]
pub fn Flag(#[prop(into)] of: Option<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let colour = of.map(|player| colour(open, &player));
    view! { <i class="flag" class:none=colour.is_none() style:background=colour aria-hidden="true"></i> }
}

/// `You` or the name of a player.
fn named(open: Open, player: &str) -> String {
    match expect_context::<User>().id == player {
        true => "You".to_owned(),
        false => open.player(player),
    }
}

/// The name of a system or a planet, as the players know it.
pub fn name_of(open: Open, place: Place) -> String {
    let system = open.galaxy.war.with(|war| war.system(place.system));
    match place.planet {
        None => system.name,
        Some(planet) => {
            let planet = system.planets.into_iter().nth(usize::from(planet) - 1);
            planet.map(|planet| planet.name).unwrap_or_default()
        }
    }
}

pub fn address_of(open: Open, place: Place) -> String {
    open.address(&format!("/galaxy/{place}"))
}

fn system_of(system: Address) -> Place {
    Place {
        system,
        planet: None,
    }
}

/// Every place that means something to the campaign, for lists to choose from.
pub fn known_places(open: Open) -> Vec<Place> {
    open.galaxy.war.with(|war| {
        let places = war.systems.iter().flat_map(|(system, touched)| {
            let planets = touched.claims.keys().map(|planet| Place {
                system: *system,
                planet: Some(*planet),
            });
            std::iter::once(system_of(*system)).chain(planets)
        });
        places.collect()
    })
}

/// Does something in the galaxy, and then shows it as it is now.
fn act(open: Open, form: Sending, deed: Deed, done: impl FnOnce() + 'static) {
    let known = open.galaxy.war.with_untracked(|war| war.entries);
    let request = async move {
        let sent = api::add_to_galaxy(&open.id(), known, deed).await;
        // Also after a refusal, because someone else may have been faster.
        let entries = api::galaxy(open.id()).await?;
        open.galaxy.entries.try_set(entries);
        sent.map(|_| ())
    };
    form.send(request, move |()| done());
}

fn far(distance: f64) -> String {
    let rounded = match distance {
        ..100.0 => distance.round(),
        ..10_000.0 => (distance / 10.0).round() * 10.0,
        _ => (distance / 100.0).round() * 100.0,
    };
    let text = js_sys::Number::from(rounded).to_locale_string("en");
    format!("{} light years", String::from(text))
}

/// `Won by The Lamplighters`, with what it changed.
fn result(open: Open, fought: &Fought) -> String {
    let place = name_of(open, fought.place);
    let team = |side: &Side| {
        open.team(&side.team)
            .map(|team| team.name)
            .unwrap_or_default()
    };
    let [one, other] = fought.sides.each_ref().map(team);
    let Some(winner) = fought.winner().map(team) else {
        return format!("{one} and {other} drew at {place}");
    };
    let loser = if winner == one { other } else { one };
    match (fought.taken, &fought.before) {
        (true, Some(_)) => format!("{winner} took {place} from {loser}"),
        (true, None) => format!("{winner} took {place}"),
        (false, Some(before))
            if fought.winner().map(|side| &side.player) == Some(&before.player) =>
        {
            format!("{winner} held {place} against {loser}")
        }
        (false, _) => format!("{winner} beat {loser} at {place}"),
    }
}

fn game(open: Open, fought: &Fought) -> impl IntoView + use<> {
    let system = name_of(open, system_of(fought.place.system));
    let change = fought.system.as_ref().map(|change| match change {
        [_, Some(new)] => {
            let new = named(open, new);
            let holds = if new == "You" { "hold" } else { "holds" };
            format!(". {new} now {holds} the system")
        }
        [Some(old), None] => format!(". {} lost the system", named(open, old)),
        [None, None] => String::new(),
    });
    let about = format!(
        "{system}, {}{}",
        games::day(fought.at),
        change.unwrap_or_default()
    );
    let flag = fought.winner().map(|side| side.player.clone());
    let story = fought.story.clone();
    let (address, result) = (address_of(open, fought.place), result(open, fought));
    view! {
        <li>
            <A href=address attr:class="row">
                <Flag of=flag />
                <span>
                    <b>{result}</b>
                    <small>{about}</small>
                    {(!story.is_empty()).then(|| view! { <small class="opening">{story}</small> })}
                </span>
            </A>
        </li>
    }
}

/// The games that `which` picks, the latest first.
fn fights(open: Open, title: &'static str, which: impl Fn(&Fought) -> bool) -> AnyView {
    let war = open.galaxy.war.get();
    let rows = war.games.iter().rev().filter(|one| which(one));
    let rows: Vec<_> = rows.take(20).map(|one| game(open, one)).collect();
    (!rows.is_empty())
        .then(|| view! { <h2>{title}</h2><ul>{rows}</ul> })
        .into_any()
}

/// A place in a list, with the mark of whoever holds it.
fn row(open: Open, place: Place, holder: Option<String>, about: String) -> AnyView {
    let (address, name) = (address_of(open, place), name_of(open, place));
    view! {
        <li>
            <A href=address attr:class="row">
                <Flag of=holder />
                <span><b>{name}</b><small>{about}</small></span>
            </A>
        </li>
    }
    .into_any()
}

fn system_row(open: Open, system: Address, about: String) -> AnyView {
    let holder = open
        .galaxy
        .war
        .with(|war| war.holder(system).map(str::to_owned));
    row(open, system_of(system), holder, about)
}

/// The last thing that happened, for those who may take it back.
#[component]
fn TakeBack() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let form = Sending::default();
    let last = move || {
        let entries = open.galaxy.entries.get();
        let last = entries.last().filter(|last| can_take_back(last, &me))?;
        let number = last.number;
        let what = match &last.deed {
            Deed::Plan { .. } => "the plan",
            Deed::CallOff { .. } => "calling off the game",
            Deed::Fight { .. } => "the last game",
            Deed::Design { .. } => "the last change to a planet",
            Deed::Build { .. } => "the last change to a system",
            Deed::Travel { .. } => "the last journey",
            Deed::Warp { .. } => "the last change to warp travel",
            Deed::Setting { .. } => "the last change of the setting",
        };
        let undo = move |_| {
            let request = async move {
                api::take_back(&open.id(), number).await?;
                api::galaxy(open.id()).await
            };
            form.send(request, move |entries| open.galaxy.entries.set(entries));
        };
        Some(view! {
            <div class="doit">
                <button type="button" class="quiet" on:click=undo disabled=form.busy>{format!("Take back {what}")}</button>
            </div>
        })
    };
    view! { {last} {form.problem()} }
}

/// Who holds what in the whole galaxy, where players are, and where they fight.
#[component]
pub fn Overview() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    Effect::new(move |_| open.set_title("Galaxy"));
    let me = StoredValue::new(expect_context::<User>().id);
    let form = Sending::default();
    let players = move || open.details.with(|details| details.players.clone());

    let plans = move || {
        let war = galaxy.war.get();
        let rows = war.plans.iter().map(|plan| {
            let sides = plan.sides.each_ref();
            let names = sides.map(|side| open.team(&side.team).map(|one| one.name).unwrap_or_default());
            let system = name_of(open, system_of(plan.place.system));
            let mine = me.with_value(|me| sides.iter().any(|side| &side.player == me));
            let both = sides.map(|side| side.player.clone());
            let call_off = move |_| {
                let players = both.clone();
                act(open, form, Deed::CallOff { players }, || ());
            };
            let title = format!("{} against {}", names[0], names[1]);
            let about = format!("At {} in {system}", name_of(open, plan.place));
            let address = address_of(open, plan.place);
            let record = format!("{}/fight?one={}&other={}", address_of(open, plan.place), sides[0].team, sides[1].team);
            view! {
                <li>
                    <A href=address attr:class="row">
                        <span>
                            <b>{title}</b>
                            <small>{about}</small>
                        </span>
                    </A>
                    {mine.then(|| view! {
                        <div class="doit close">
                            <A href=record attr:class="button quiet">"Record the result"</A>
                            <button type="button" class="quiet" on:click=call_off disabled=form.busy>"Call it off"</button>
                        </div>
                    })}
                </li>
            }
            .into_any()
        });
        let rows: Vec<AnyView> = rows.collect();
        (!rows.is_empty()).then(|| view! { <h2>"Next games"</h2><ul>{rows}</ul> })
    };

    // Who chooses where the player fights each of the others.
    let choosers = move || {
        let war = galaxy.war.get();
        let teams = open.teams.get();
        let mine = me.get_value();
        let others = players();
        let others = others
            .iter()
            .filter(|one| one.id != mine && teams.iter().any(|team| team.owner_id == one.id));
        let rows = others.map(|other| {
            let text = match war.chooser(&mine, &other.id) {
                Some(chooser) if chooser == mine => format!(
                    "You choose where you fight {}, because you have fewer planets.",
                    other.name
                ),
                Some(_) => format!(
                    "{} chooses where you fight, with fewer planets than you.",
                    other.name
                ),
                None => format!(
                    "You and {} have the same number of planets, so you agree on where you fight.",
                    other.name
                ),
            };
            view! { <li>{text}</li> }
        });
        rows.collect_view()
    };

    let holders = move || {
        let war = galaxy.war.get();
        let rows = players().into_iter().map(|player| {
            let traveller = war.traveller(&player.id);
            let held = match war.planets(&player.id) {
                0 => "No planets yet".to_owned(),
                planets => format!("{} and {}", count(planets, "planet"), count(war.systems(&player.id), "system")),
            };
            let at = war.warp.then(|| {
                let place = system_of(traveller.at);
                let (name, jumps) = (name_of(open, place), count(traveller.jumps as usize, "jump"));
                view! { <small>"Is at "<A href=address_of(open, place)>{name}</A>{format!(", with {jumps}")}</small> }
            });
            view! {
                <li class="row">
                    <Flag of=Some(player.id.clone()) />
                    <span><b>{player.name}</b><small>{held}</small>{at}</span>
                </li>
            }
        });
        rows.collect_view()
    };

    // Every system where someone holds a planet or changed something, the fullest first.
    let systems = move || {
        let war = galaxy.war.get();
        let mut systems: Vec<_> = war.systems.iter().collect();
        systems.sort_by_key(|(_, touched)| std::cmp::Reverse(touched.claims.len()));
        let rows = systems.into_iter().map(|(system, touched)| {
            let all = war.system(*system).planets.len();
            let held = match touched.claims.len() {
                0 => "Nobody holds a planet yet".to_owned(),
                held => format!("{held} of {} held", count(all, "planet")),
            };
            let holder = war.holder(*system).map(|one| {
                format!(
                    ", system held by {}",
                    named(open, one).replace("You", "you")
                )
            });
            let builder = touched
                .changed_by
                .as_ref()
                .map(|one| format!(", changed by {}", named(open, one).replace("You", "you")));
            let about = [Some(held), holder, builder]
                .into_iter()
                .flatten()
                .collect::<String>();
            system_row(open, *system, about)
        });
        let rows: Vec<_> = rows.collect();
        match rows.is_empty() {
            true => view! {
                <ul>{system_row(open, war.home(), "Everyone starts here. Nobody holds a planet yet".to_owned())}</ul>
            }.into_any(),
            false => view! { <ul>{rows}</ul> }.into_any(),
        }
    };

    let warp = move || galaxy.war.with(|war| war.warp);
    let switch = move |_| act(open, form, Deed::Warp { on: !warp() }, || ());

    let wanted = RwSignal::new(String::new());
    let wrong = RwSignal::new(false);
    let navigate = use_navigate();
    let find = move |event: SubmitEvent| {
        event.prevent_default();
        match wanted.get_untracked().parse::<Place>() {
            Ok(place) => navigate(&address_of(open, place), Default::default()),
            Err(_) => wrong.set(true),
        }
    };
    view! {
        <article>
            <h1>"Galaxy"</h1>
            <p class="lead">"400 billion star systems, and all of them are yours to fight for. Tap a star to fly there."</p>
            <div class="doit">
                <button type="button" class="quiet" on:click=move |_| galaxy.home.notify()>"Show the whole galaxy"</button>
            </div>
            {plans}
            {form.problem()}
            <h2>"Who holds what"</h2>
            <ul>{holders}</ul>
            <ul class="hint notes">{choosers}</ul>
            <h2>"Systems of this campaign"</h2>
            {systems}
            {move || fights(open, "Games", |_| true)}
            <TakeBack />
            <h2>"Find a system"</h2>
            <form class="search" on:submit=find>
                <label class="unseen" for="where">"Address of a star system"</label>
                <input id="where" required autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="Address, such as DBBJ-009P-P00E"
                    bind:value=wanted on:input=move |_| wrong.set(false) />
                <button type="submit" class="quiet">"Go there"</button>
            </form>
            <Show when=move || wrong.get()><p class="wrong" role="alert">"This is not the address of a star system."</p></Show>
            <SettingChoice />
            <h2>"Warp travel"</h2>
            <p>{move || match warp() {
                true => format!(
                    "Players travel to where they want to fight. A jump goes up to {}, and each game brings both players one more, won or lost.",
                    far(RULES.jump),
                ),
                false => "Warp travel is off. You can fight anywhere.".to_owned(),
            }}</p>
            <div class="doit">
                <button type="button" class="quiet" on:click=switch disabled=form.busy>
                    {move || if warp() { "Turn warp travel off" } else { "Turn warp travel on" }}
                </button>
                <button type="button" class="quiet" on:click=move |_| galaxy.measure.notify()>"Measure speed"</button>
            </div>
            <p class="hint" role="status">{galaxy.measured}</p>
        </article>
    }
}

/// The setting of the campaign: its zones, and importing another one.
#[component]
fn SettingChoice() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let form = galaxy.importing;
    let name = move || galaxy.war.with(|war| war.setting.name.clone());
    let is_standard = Memo::new(move |_| galaxy.war.with(|war| war.setting == Setting::standard()));
    let zones = move || {
        galaxy.war.with(|war| war.setting.zones.clone()).into_iter().map(|zone| view! {
        <li><i class="flag" style:background=zone.colour aria-hidden="true"></i>{zone.name}</li>
    }).collect_view()
    };
    let input = NodeRef::<html::Input>::new();
    let chosen = move |_| {
        let file = input
            .get_untracked()
            .and_then(|input| input.files()?.get(0));
        let Some(file) = file else { return };
        leptos::task::spawn_local(async move {
            let text = wasm_bindgen_futures::JsFuture::from(file.text()).await;
            galaxy
                .import
                .try_set(text.ok().and_then(|text| text.as_string()));
            // The same file can be chosen again after it was changed.
            if let Some(Some(input)) = input.try_get_untracked() {
                input.set_value("");
            }
        });
    };
    let usual = move |_| act(open, form, Deed::Setting { setting: None }, || ());
    view! {
        <h2>"Setting"</h2>
        <p>{move || format!("This galaxy is {}.", name())}</p>
        <ul class="zones">{zones}</ul>
        <div class="doit">
            <button type="button" class="quiet" on:click=move |_| galaxy.zoned.update(|zoned| *zoned = !*zoned)>
                {move || if galaxy.zoned.get() { "Hide the zones" } else { "Show the zones" }}
            </button>
            <label class="button quiet">"Import a setting"<input class="unseen" type="file" accept=".json,application/json" node_ref=input on:change=chosen /></label>
            <Show when=move || !is_standard.get()>
                <button type="button" class="quiet" on:click=usual disabled=form.busy>"Use the usual setting"</button>
            </Show>
        </div>
        <p class="hint">"A setting is a file with zones, a rift and famous systems. Everyone in the campaign sees it. Systems where someone has fought stay as they are."</p>
        {form.problem()}
    }
}

/// How a planet stands, such as `Ice world, held by Ansel`.
fn standing(open: Open, war: &War, system: &StarSystem, place: Place) -> String {
    let index = usize::from(place.planet.unwrap_or(1)) - 1;
    let kind = system
        .planets
        .get(index)
        .map_or("", |planet| planet.kind.label());
    let Some(claim) = war.claim(place) else {
        return format!("{kind}, held by nobody");
    };
    let holder = named(open, &claim.holder.player).replace("You", "you");
    let siege = claim.siege.as_ref().map(|(attacker, wins)| {
        let left = RULES.wins_for_held.saturating_sub(*wins);
        format!(
            ". {} needs {} more to take it",
            named(open, attacker),
            count(left.into(), "win")
        )
        .replace("You needs", "You need")
    });
    format!("{kind}, held by {holder}{}", siege.unwrap_or_default())
}

/// The page of a system, or of one of its planets.
#[component]
pub fn Spot() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    move || {
        let there = |place: &Place| {
            let number = place.planet.unwrap_or(1);
            galaxy
                .war
                .with(|war| usize::from(number) <= war.system(place.system).planets.len())
        };
        let gone = |place: &Place| {
            galaxy.star.with(|star| {
                star.as_ref()
                    .is_some_and(|star| star.address == place.system && star.kind.is_none())
            })
        };
        match galaxy
            .place
            .get()
            .filter(|place| there(place) && !gone(place))
        {
            None => view! { <Missing what="star system" galaxy=true /> }.into_any(),
            Some(place) => match place.planet {
                None => view! { <SystemPage system=place.system /> }.into_any(),
                Some(_) => view! { <PlanetPage place /> }.into_any(),
            },
        }
    }
}

#[component]
fn SystemPage(system: Address) -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = expect_context::<User>().id;
    let place = system_of(system);
    Effect::new(move |_| open.set_title(&name_of(open, place)));
    let kind = move || {
        let star = galaxy.star.get().filter(|star| star.address == system);
        star.and_then(|star| star.kind)
            .unwrap_or_else(|| "Star system".to_owned())
    };
    let zone = move || {
        let zone = galaxy
            .war
            .with(|war| Some(war.setting.zone(system)?.name.clone()))?;
        Some(view! { <div><dt>"Zone"</dt><dd>{zone}</dd></div> })
    };
    let form = Sending::default();
    let holder = {
        move || {
            galaxy.war.with(|war| match war.holder(system) {
                Some(player) => named(open, player),
                None if war
                    .systems
                    .get(&system)
                    .is_some_and(|one| !one.claims.is_empty()) =>
                {
                    "Nobody holds most planets".to_owned()
                }
                None => "Nobody".to_owned(),
            })
        }
    };
    let builder = move || {
        galaxy.war.with(|war| {
            let player = war.systems.get(&system)?.changed_by.as_ref()?;
            Some(view! { <div><dt>"Last changed by"</dt><dd>{named(open, player)}</dd></div> })
        })
    };
    let planets = move || {
        let war = galaxy.war.get();
        let design = war.system(system);
        let rows = (1..=design.planets.len() as u8).map(|number| {
            let place = Place {
                system,
                planet: Some(number),
            };
            let holder = war.claim(place).map(|claim| claim.holder.player.clone());
            row(open, place, holder, standing(open, &war, &design, place))
        });
        let rows: Vec<_> = rows.collect();
        rows
    };
    let traveller = {
        let me = me.clone();
        move || {
            let war = galaxy.war.get();
            if !war.warp {
                return None;
            }
            let here = open.details.with(|details| {
                let here = details
                    .players
                    .iter()
                    .filter(|one| war.traveller(&one.id).at == system);
                here.map(|one| named(open, &one.id)).collect::<Vec<_>>()
            });
            let traveller = war.traveller(&me);
            let at = traveller.at;
            let text = if at == system {
                format!(
                    "You are here, with {} to spend.",
                    count(traveller.jumps as usize, "jump")
                )
            } else {
                let away = stars::position(at).distance(stars::position(system));
                format!(
                    "It is {} from where you are, which takes {}. You have {}.",
                    far(away),
                    count(war.jumps(&me, system) as usize, "jump"),
                    traveller.jumps,
                )
            };
            let can = at != system && war.jumps(&me, system) <= traveller.jumps;
            let go = move |_| act(open, form, Deed::Travel { to: system }, || ());
            Some(view! {
                <h2>"Warp travel"</h2>
                <p>{text}</p>
                {(!here.is_empty()).then(|| view! { <p class="hint">{format!("In this system: {}", here.join(", "))}</p> })}
                {can.then(|| view! {
                    <div class="doit"><button type="button" class="quiet" on:click=go disabled=form.busy>"Travel here"</button></div>
                })}
            })
        }
    };
    let can_build = Memo::new(move |_| galaxy.war.with(|war| war.can_build(&me, system)));
    let build = format!("{}/build", address_of(open, place));
    view! {
        <article>
            <p class="kind">{kind}</p>
            <h1>{move || name_of(open, place)}</h1>
            <div class="doit">
                <button type="button" class="quiet" on:click=move |_| galaxy.inside.update(|inside| *inside = !*inside)>
                    {move || if galaxy.inside.get() { "Back to the stars" } else { "See its planets" }}
                </button>
                <Show when=move || can_build.get().is_ok()>
                    <A href=build.clone() attr:class="button quiet">"Change this system"</A>
                </Show>
            </div>
            <dl class="facts">
                <div><dt>"Held by"</dt><dd>{holder}</dd></div>
                {builder}
                {zone}
                <div><dt>"Address"</dt><dd class="address">{system.to_string()}</dd></div>
            </dl>
            <h2>"Planets"</h2>
            <ul>{planets}</ul>
            <p class="hint">"Whoever holds more than half of the planets holds the system."</p>
            {traveller}
            {form.problem()}
            <StoriesAbout kind=LinkKind::Place id=place.to_string() />
            {move || fights(open, "Games fought here", |one| one.place.system == system)}
        </article>
    }
}

#[component]
fn PlanetPage(place: Place) -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = expect_context::<User>().id;
    Effect::new(move |_| open.set_title(&name_of(open, place)));
    let about = move || {
        let war = galaxy.war.get();
        standing(open, &war, &war.system(place.system), place)
    };
    let held = move || {
        let war = galaxy.war.get();
        let claim = war.claim(place)?;
        let team = open.team(&claim.holder.team)?;
        Some(view! {
            <div><dt>"Garrison"</dt><dd><A href=open.address(&format!("/teams/{}", team.id))>{team.name}</A></dd></div>
        })
    };
    let holder = move || {
        galaxy.war.with(|war| {
            war.claim(place).map_or("Nobody".to_owned(), |claim| {
                named(open, &claim.holder.player)
            })
        })
    };
    let system = system_of(place.system);
    let design = format!("{}/build", address_of(open, place));
    let can_build = Memo::new(move |_| galaxy.war.with(|war| war.can_design(&me, place)));
    let plan = format!("{}/fight?plan=1", address_of(open, place));
    let record = format!("{}/fight", address_of(open, place));
    view! {
        <article>
            <p class="kind">{about}</p>
            <h1>{move || name_of(open, place)}</h1>
            <div class="doit">
                <A href=record attr:class="button quiet">"Record a game here"</A>
                <A href=plan attr:class="button quiet">"Plan a game here"</A>
                <Show when=move || can_build.get().is_ok()>
                    <A href=design.clone() attr:class="button quiet">"Change this planet"</A>
                </Show>
            </div>
            <dl class="facts">
                <div><dt>"Held by"</dt><dd>{holder}</dd></div>
                {held}
                <div><dt>"Star system"</dt><dd><A href=address_of(open, system)>{move || name_of(open, system)}</A></dd></div>
            </dl>
            <StoriesAbout kind=LinkKind::Place id=place.to_string() />
            {move || fights(open, "Games fought here", |one| one.place == place)}
        </article>
    }
}

/// Plans a game for a planet, or records one.
#[component]
pub fn Fight() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let query = use_query_map().get_untracked();
    let is_plan = query.get("plan").is_some();
    let title = if is_plan {
        "Plan a game"
    } else {
        "Record a game"
    };
    Effect::new(move |_| open.set_title(title));
    let Some(place) = galaxy
        .place
        .get_untracked()
        .filter(|place| place.planet.is_some())
    else {
        return view! { <Missing what="planet" galaxy=true /> }.into_any();
    };
    if !untrack(|| can_play(open)) {
        return view! { <crate::game::NobodyToPlay title /> }.into_any();
    }
    let (one, other) = match (query.get("one"), query.get("other")) {
        (Some(one), Some(other)) => (one, other),
        _ => likely_teams(open),
    };
    let (one, other) = (RwSignal::new(one), RwSignal::new(other));
    let sides = move || -> Option<[Side; 2]> {
        let side = |id: String| {
            let team = open.team(&id)?;
            Some(Side {
                player: team.owner_id,
                team: id,
            })
        };
        Some([side(one.get())?, side(other.get())?])
    };
    let winner = RwSignal::new(None::<Option<u8>>);
    let story = RwSignal::new(String::new());
    let me = StoredValue::new(expect_context::<User>().id);
    let deed = move || {
        let sides = sides()?;
        Some(match is_plan {
            true => Deed::Plan { place, sides },
            false => Deed::Fight {
                place,
                sides,
                winner: winner.get()?,
                story: story.get(),
            },
        })
    };
    // The rules say it before the player has filled in everything.
    let refused = Memo::new(move |_| {
        let sides = sides()?;
        let plan = Deed::Plan {
            place,
            sides: sides.clone(),
        };
        let game = Deed::Fight {
            place,
            sides,
            winner: None,
            story: String::new(),
        };
        let deed = if is_plan { plan } else { game };
        me.with_value(|me| galaxy.war.with(|war| war.checked(me, deed).err()))
    });
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let Some(deed) = untrack(deed) else { return };
        let navigate = navigate.clone();
        act(open, form, deed, move || {
            navigate(&address_of(open, place), Default::default())
        });
    };
    let stake = move || {
        galaxy.war.with(|war| match war.claim(place) {
        None => "Nobody holds this planet, so the winner takes it.".to_owned(),
        Some(claim) => {
            let holder = named(open, &claim.holder.player);
            let (holds, wins) = if holder == "You" { ("hold", "win") } else { ("holds", "wins") };
            format!(
                "{holder} {holds} this planet. It takes {} wins here to capture it, with no game that {holder} {wins} in between.",
                RULES.wins_for_held,
            ).replace("that You", "that you")
        }
    })
    };
    let choice = move |value: Option<u8>| {
        let name = move || match value {
            None => "Nobody, it was a draw".to_owned(),
            Some(index) => {
                let team = if index == 0 { one.get() } else { other.get() };
                let side = if index == 0 {
                    "One side"
                } else {
                    "The other side"
                };
                open.team(&team).map_or(side.to_owned(), |team| team.name)
            }
        };
        view! {
            <label class="choice">
                <input type="radio" name="winner" required prop:checked=move || winner.get() == Some(value) on:change=move |_| winner.set(Some(value)) />
                <span>{name}</span>
            </label>
        }
    };
    let ready = move || {
        are_two(one, other)
            && refused.with(Option::is_none)
            && (is_plan || winner.with(Option::is_some))
    };
    view! {
        <article>
            <h1>{title}</h1>
            <p class="lead">{move || format!("At {} in {}. ", name_of(open, place), name_of(open, system_of(place.system)))}{stake}</p>
            <form on:submit=save>
                <Sides one other />
                {(!is_plan).then(|| view! {
                    <fieldset>
                        <legend>"Who won?"</legend>
                        {choice(Some(0))}
                        {choice(Some(1))}
                        {choice(None)}
                    </fieldset>
                    <div class="field">
                        <label for="story">"What happened? You can leave this empty."</label>
                        <textarea id="story" rows="5" maxlength=::galaxy::war::LONGEST_STORY.to_string() bind:value=story></textarea>
                    </div>
                })}
                {move || refused.get().map(|why| view! { <p class="wrong" role="alert">{why}</p> })}
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || !ready()>
                    {if is_plan { "Plan this game" } else { "Save the result" }}
                </button>
            </form>
        </article>
    }
    .into_any()
}

/// What a kill team did in the galaxy, on its page.
#[component]
pub fn TeamHistory(team: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let team = StoredValue::new(team);
    let held = move || {
        let war = open.galaxy.war.get();
        let claims = war.systems.iter().flat_map(|(system, touched)| {
            touched.claims.iter().map(|(planet, claim)| {
                (
                    Place {
                        system: *system,
                        planet: Some(*planet),
                    },
                    claim,
                )
            })
        });
        let held = claims.filter(|(_, claim)| team.with_value(|team| &claim.holder.team == team));
        let rows = held.map(|(place, claim)| {
            let about = format!("In {}", name_of(open, system_of(place.system)));
            row(open, place, Some(claim.holder.player.clone()), about)
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <h2>"Its garrisons in the galaxy"</h2><ul>{rows}</ul> })
    };
    let about = move |one: &Fought| {
        team.with_value(|team| {
            let mut sides = one.sides.iter().chain(&one.before);
            sides.any(|side| &side.team == team)
        })
    };
    view! {
        {held}
        {move || fights(open, "Its games in the galaxy", about)}
    }
}

/// Loads what happened in the galaxy.
pub async fn load(campaign: String) -> Result<Vec<Entry>, Problem> {
    api::galaxy(campaign).await
}
