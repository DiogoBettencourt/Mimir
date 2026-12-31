//! The galaxy, which is the map of a campaign: who holds which system and planet, and where players
//! are and fight. The rules are in the `galaxy` crate.

mod build;
mod replay;
mod search;
mod sky;

pub use build::Build;
pub use replay::Replay;
pub use search::Search;
pub use sky::Sky;

pub use ::galaxy::war::Side;

use crate::api::{self, Problem};
use crate::campaign::Open;
use crate::chronicle::Happened;
use crate::components::{A, GoOn, Menu, Missing, Sending, count, use_path};
use crate::game::{self, NEEDED, Next, can_play};
use crate::games::{Asked, War as WarSoFar};
use ::galaxy::address::Address;
use ::galaxy::place::Place;
use ::galaxy::planets::StarSystem;
use ::galaxy::replay::{Beat, beats};
use ::galaxy::setting::Setting;
use ::galaxy::stars;
use ::galaxy::war::{Deed, Entry, Fought, RULES, War};
use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use shared::{Battle, CampaignDetails, LinkKind, Outcome, User};
use std::collections::BTreeSet;

/// What the pages and the view next to them share.
#[derive(Clone, Copy)]
pub struct Galaxy {
    /// Everything that players did there.
    pub entries: RwSignal<Vec<Entry>>,
    pub war: Memo<War>,
    /// The system or the planet whose page is open, or where the game on the page was.
    pub place: Memo<Option<Place>>,
    /// Whether a page about the galaxy is open.
    pub shown: Memo<bool>,
    /// Whether that page is the start of the campaign.
    pub at_home: Memo<bool>,
    /// Whether the view may show something else than the whole galaxy.
    away: RwSignal<bool>,
    /// Whether this device cannot show the galaxy in 3D. The pages work without that.
    pub flat: RwSignal<bool>,
    /// Whether that page is the search.
    pub seeking: Memo<bool>,
    /// Whether that page is the replay.
    pub replaying: Memo<bool>,
    /// The last game that the replay shows, by the ID of its report, or nothing before the first.
    pub moment: RwSignal<Option<String>>,
    /// The number of that game, or 0.
    pub step: Memo<usize>,
    /// How the replay shows each game.
    pub beats: Memo<Vec<Beat>>,
    /// Whether the replay goes on by itself, and whether it is past the last game.
    playing: RwSignal<bool>,
    ended: RwSignal<bool>,
    /// Whether the view shows the galaxy by now.
    ready: RwSignal<bool>,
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
    pub fn new(campaign: String, entries: Vec<Entry>, battles: Memo<Vec<Battle>>) -> Self {
        let entries = RwSignal::new(entries);
        let params = use_params_map();
        let path = use_path();
        let war = Memo::new(move |_| entries.with(|entries| War::of(&campaign, entries)));
        let replaying = Memo::new(move |_| path.with(|path| path.ends_with("/galaxy/replay")));
        let moment = RwSignal::new(None::<String>);
        // By the report, so that the replay stays where it is when an earlier game is taken back.
        let ended = RwSignal::new(false);
        let step = Memo::new(move |_| {
            let moment = moment.get();
            war.with(|war| {
                let mut games = war.games.iter();
                let place = games.position(|game| Some(&game.battle) == moment.as_ref());
                place.map_or(0, |place| place + 1)
            })
        });
        Self {
            entries,
            war,
            place: Memo::new(move |_| {
                if replaying.get() {
                    return None;
                }
                let param = |name| params.with(|params| params.get(name));
                let fought = || {
                    let game = param("game")?;
                    battles.with(|battles| {
                        let battle = battles.iter().find(|battle| battle.id == game)?;
                        Some(battle.place.clone())
                    })
                };
                param("place").or_else(fought)?.parse().ok()
            }),
            flat: RwSignal::new(false),
            shown: Memo::new(move |_| {
                let part = path.with(|path| path.split('/').nth(3).map(str::to_owned));
                part.is_none_or(|part| part.is_empty() || part == "galaxy")
            }),
            at_home: Memo::new(move |_| {
                path.with(|path| path.split('/').nth(3).is_none_or(str::is_empty))
            }),
            away: RwSignal::new(false),
            seeking: Memo::new(move |_| path.with(|path| path.ends_with("/galaxy/search"))),
            replaying,
            beats: Memo::new(move |_| war.with(beats)),
            moment,
            step,
            playing: RwSignal::new(false),
            ended,
            ready: RwSignal::new(false),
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
    open.details.with(|details| colour_in(details, player))
}

pub fn colour_in(details: &CampaignDetails, player: &str) -> &'static str {
    // Of the whole War, so that nobody has another colour in another campaign.
    let mut players = details.war_players.iter();
    let place = players.position(|one| one.id == player);
    COLOURS[place.unwrap_or_default() % COLOURS.len()]
}

/// The mark of the player who holds something, or an empty one.
#[component]
pub fn Flag(#[prop(into)] of: Option<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let colour = of.map(|player| colour(open, &player));
    view! { <i class="flag" class:none=colour.is_none() style:background=colour aria-hidden="true"></i> }
}

fn is_me(player: &str) -> bool {
    expect_context::<User>().id == player
}

/// `You` or the name of a player.
fn named(open: Open, player: &str) -> String {
    match is_me(player) {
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

/// The name of a planet, from its address as games have it.
pub fn name(open: Open, place: &str) -> String {
    let place = place.parse();
    place.map(|place| name_of(open, place)).unwrap_or_default()
}

/// The way to the page of a planet, and to the page of its system.
pub fn link(open: Open, place: &str) -> impl IntoView + use<> {
    let place: Place = place.parse().ok()?;
    let system = system_of(place.system);
    Some(view! {
        <A href=address_of(open, place)>{name_of(open, place)}</A>
        " in "
        <A href=address_of(open, system)>{name_of(open, system)}</A>
    })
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
pub fn known_places(open: Open) -> BTreeSet<Place> {
    let mut places = open.galaxy.war.with(|war| {
        let places = war.systems.iter().flat_map(|(system, touched)| {
            let planets = touched.claims.keys().map(|planet| Place {
                system: *system,
                planet: Some(*planet),
            });
            std::iter::once(system_of(*system)).chain(planets)
        });
        places.collect::<BTreeSet<_>>()
    });
    let add = |place: &String| place.parse::<Place>().ok();
    open.battles
        .with(|battles| places.extend(battles.iter().filter_map(|battle| add(&battle.place))));
    open.next_games
        .with(|games| places.extend(games.iter().filter_map(|game| add(&game.place))));
    places
}

/// How many systems the choice of a planet offers. The search finds the others.
const OFFERED: usize = 20;

/// Chooses the planet of a game, among those of the systems that are likely.
#[component]
pub fn PlaceField(place: RwSignal<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let war = open.galaxy.war.get_untracked();
    let asked = place.with_untracked(|place| place.parse::<Place>().ok());
    // The usual browser would show the first planet instead of one that is not there.
    if asked.is_none() {
        place.set(String::new());
    }
    let mut likely: Vec<_> = asked.iter().map(|place| place.system).collect();
    if war.warp {
        let players = untrack(|| open.holders());
        let others = players.iter().map(|one| &one.id).filter(|id| **id != me);
        let places = std::iter::once(&me).chain(others);
        likely.extend(places.map(|id| war.traveller(id).at));
    }
    let known = untrack(|| known_places(open));
    likely.extend(known.iter().map(|place| place.system));
    likely.push(war.home());
    let mut seen = BTreeSet::new();
    likely.retain(|system| seen.insert(*system));
    likely.truncate(OFFERED);
    let systems = likely.into_iter().map(|system| {
        let design = war.system(system);
        let planets = design.planets.into_iter().zip(1..).map(|(planet, number)| {
            let place = Place {
                system,
                planet: Some(number),
            };
            let name = match war.claim(place) {
                Some(claim) => {
                    let holder = named(open, &claim.holder.player).replace("You", "you");
                    format!("{}, held by {holder}", planet.name)
                }
                None => planet.name,
            };
            view! { <option value=place.to_string()>{name}</option> }
        });
        view! { <optgroup label=design.name>{planets.collect_view()}</optgroup> }
    });
    view! {
        <div class="field">
            <label for="place">"Planet"</label>
            <select id="place" required bind:value=place aria-describedby="place-hint">
                <option value="">"Choose a planet"</option>
                {systems.collect_view()}
            </select>
            <p class="hint" id="place-hint">
                "Somewhere else? "<A href=open.address("/galaxy/search")>"Search the galaxy"</A>" and start from the page of the planet."
            </p>
        </div>
    }
}

/// What a game at a place is about.
pub fn stake(open: Open, place: Place) -> String {
    let planet = name_of(open, place);
    open.galaxy.war.with(|war| {
        let Some(claim) = war.claim(place) else {
            return format!("Nobody holds {planet}, so the winner takes it.");
        };
        let needed = RULES.wins_for_held;
        match is_me(&claim.holder.player) {
            true => format!(
                "You hold {planet}. It takes {needed} wins in a row there to take it from you."
            ),
            false => {
                let holder = open.player(&claim.holder.player);
                format!(
                    "{holder} holds {planet}. It takes {needed} wins in a row there to take it."
                )
            }
        }
    })
}

/// What a game would change if it counted now, or nothing if it cannot count.
pub fn preview(open: Open, place: Place, sides: [Side; 2], outcome: Outcome) -> Option<String> {
    let winner = match outcome {
        Outcome::SideA => Some(0),
        Outcome::SideB => Some(1),
        Outcome::Draw => None,
    };
    open.galaxy.war.with(|war| {
        war.can_count(place, sides.each_ref().map(|side| side.player.as_str()))
            .ok()?;
        let fought = war.outlook(place, sides, winner)?;
        Some(change(open, &fought, false))
    })
}

/// What a game changed, or would change if a player confirmed it now.
pub fn outcome(open: Open, battle: &Battle) -> String {
    if battle.is_confirmed() {
        let games = open.galaxy.war;
        return games.with(|war| {
            let fought = war.games.iter().find(|one| one.battle == battle.id);
            fought
                .map(|one| change(open, one, true))
                .unwrap_or_default()
        });
    }
    let side = |player: &String, team: &String| Side {
        player: player.clone(),
        team: team.clone(),
    };
    let sides = [
        side(&battle.player_a_id, &battle.team_a_id),
        side(&battle.player_b_id, &battle.team_b_id),
    ];
    let place = battle.place.parse().ok();
    let text = place.and_then(|place| preview(open, place, sides, battle.outcome));
    text.unwrap_or_else(|| "It cannot count any more, because the galaxy has changed.".to_owned())
}

/// In words what a game changes, or what it `changed`.
fn change(open: Open, fought: &Fought, changed: bool) -> String {
    let place = name_of(open, fought.place);
    let holds = |player: &str| match is_me(player) {
        true => "You hold".to_owned(),
        false => format!("{} holds", open.player(player)),
    };
    let still = match &fought.before {
        Some(holder) => {
            let holder = holds(&holder.player).replace(" hold", " still hold");
            format!("{holder} {place}.")
        }
        None => format!("Nobody holds {place} yet."),
    };
    let Some(winner) = fought.winner() else {
        return format!("A draw changes nothing. {still}");
    };
    let name = named(open, &winner.player);
    let mut text = match &fought.before {
        before if fought.taken => {
            let takes = match (changed, is_me(&winner.player)) {
                (true, _) => "took",
                (false, true) => "take",
                (false, false) => "takes",
            };
            let from = before.as_ref().map(|holder| {
                let holder = named(open, &holder.player).replace("You", "you");
                format!(" from {holder}")
            });
            format!("{name} {takes} {place}{}.", from.unwrap_or_default())
        }
        _ => still,
    };
    if let Some((attacker, wins)) = &fought.siege {
        text = format!("{text} {}", needs(open, attacker, *wins));
    }
    match &fought.system {
        Some([_, Some(new)]) => format!("{text} {} most of the system now.", holds(new)),
        Some([Some(old), None]) => {
            let loses = match (changed, is_me(old)) {
                (true, _) => "lost",
                (false, true) => "lose",
                (false, false) => "loses",
            };
            format!("{text} {} {loses} the system.", named(open, old))
        }
        _ => text,
    }
}

/// How far someone is with taking a planet, such as `Ansel needs 1 more win to take it.`
fn needs(open: Open, attacker: &str, wins: u8) -> String {
    let left = count(RULES.wins_for_held.saturating_sub(wins).into(), "more win");
    let needs = if is_me(attacker) { "need" } else { "needs" };
    format!("{} {needs} {left} to take it.", named(open, attacker))
}

/// Who took the planet of a game with it, for a list, such as `. Ansel took it`.
pub fn taken(open: Open, battle: &str) -> Option<String> {
    open.galaxy.war.with(|war| {
        let fought = war.games.iter().find(|one| one.battle == battle)?;
        let winner = fought.winner().filter(|_| fought.taken)?;
        let system = match &fought.system {
            Some([_, Some(new)]) if *new == winner.player => ", and most of the system",
            _ => "",
        };
        Some(format!(". {} took it{system}", named(open, &winner.player)))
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

/// The last thing that happened, if the player did it. The page of a game takes that back.
#[component]
fn TakeBack() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let form = Sending::default();
    let last = move || {
        let entries = open.galaxy.entries.get();
        let last = entries.last().filter(|last| last.player == me)?;
        let number = last.number;
        let what = match &last.deed {
            Deed::Begin { .. } | Deed::Fight { .. } => return None,
            Deed::Design { .. } => "your last change to a planet",
            Deed::Build { .. } => "your last change to a system",
            Deed::Travel { .. } => "your last journey",
            Deed::Warp { .. } => "your last change to warp travel",
            Deed::Setting { .. } => "your last change of the setting",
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

/// How much a player holds, such as `4 planets and 1 system`.
fn held(planets: usize, systems: usize) -> String {
    match (planets, systems) {
        (0, _) => "No planets yet".to_owned(),
        (planets, 0) => count(planets, "planet"),
        _ => format!(
            "{} and {}",
            count(planets, "planet"),
            count(systems, "system")
        ),
    }
}

/// How the planets are divided, and where a player is once someone presses their name.
#[component]
pub fn Holders() -> impl IntoView {
    let open = expect_context::<Open>();
    let chosen = RwSignal::new(None::<String>);
    let players = move || open.holders();
    let bar = move || {
        let war = open.galaxy.war.get();
        let parts = players().into_iter().filter_map(|player| {
            let planets = war.planets(&player.id);
            let colour = colour(open, &player.id);
            (planets > 0)
                .then(|| view! { <i style:flex-grow=planets.to_string() style:--by=colour></i> })
        });
        let parts: Vec<_> = parts.collect();
        (!parts.is_empty()).then(|| view! { <div class="power" aria-hidden="true">{parts}</div> })
    };
    let names = move || {
        let war = open.galaxy.war.get();
        let names = players().into_iter().map(|player| {
            let planets = count(war.planets(&player.id), "planet");
            let (id, this) = (player.id.clone(), player.id.clone());
            let is_chosen = move || chosen.with(|chosen| chosen.as_ref() == Some(&this));
            let choose = move |_| {
                let id = Some(id.clone());
                chosen.update(|chosen| *chosen = if *chosen == id { None } else { id });
            };
            view! {
                <li>
                    <button type="button" aria-expanded=move || is_chosen().to_string() on:click=choose>
                        <Flag of=Some(player.id) /><b>{player.name}</b>{planets}
                    </button>
                </li>
            }
        });
        names.collect_view()
    };
    let about = move || {
        let player = chosen.get()?;
        let war = open.galaxy.war.get();
        let traveller = war.traveller(&player);
        let held = held(war.planets(&player), war.systems(&player));
        let at = war.warp.then(|| {
            let place = system_of(traveller.at);
            let (name, jumps) = (name_of(open, place), count(traveller.jumps as usize, "jump"));
            view! { ". Is at "<A href=address_of(open, place)>{name}</A>{format!(", with {jumps}")} }
        });
        Some(view! { <p class="hint">{format!("{}: {held}", open.player(&player))}{at}"."</p> })
    };
    view! {
        <div class="holders">
            {bar}
            <ul>{names}</ul>
            {about}
        </div>
    }
}

/// Who chooses where the player fights each of the others.
#[component]
pub fn Choosers() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = StoredValue::new(expect_context::<User>().id);
    let players = move || open.details.with(|details| details.players.clone());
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
    view! { <ul class="hint notes">{choosers}</ul> }
}

/// The systems that the players of this campaign know.
#[component]
pub fn Systems() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    // Every system where someone holds a planet or changed something, the fullest first.
    move || {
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
        let home = war.home();
        let first = (!war.systems.contains_key(&home)).then(|| {
            system_row(
                open,
                home,
                "Everyone starts here. Nobody holds a planet yet".to_owned(),
            )
        });
        view! { <ul>{rows}{first}</ul> }
    }
}

/// The start of a campaign: what the player does next, and how the war stands.
#[component]
pub fn Home() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    Effect::new(move |_| open.set_title("Galaxy"));
    let campaign = move || open.details.with(|details| details.campaign.clone());
    let playable = Memo::new(move |_| can_play(open));
    let me = expect_context::<User>().id;
    let has_team = Memo::new(move |_| {
        let teams = open.teams;
        teams.with(|teams| teams.iter().any(|team| team.owner_id == me))
    });
    let next = move || match open.next_games.get().into_iter().next() {
        Some(game) => view! { <Next game /> }.into_any(),
        None => {
            let campaign = campaign();
            view! {
                <h1>{campaign.name}</h1>
                {(!campaign.description.is_empty()).then(|| view! { <p class="lead written">{campaign.description}</p> })}
                {match (open.joined.get(), playable.get(), has_team.get()) {
                    // The button that joins comes before this.
                    (false, ..) => ().into_any(),
                    (true, true, _) => view! {
                        <div class="doit">
                            <A href=open.address("/next-game") attr:class="button main">"Plan the next game"</A>
                            <A href=open.address("/record") attr:class="button quiet">"Record a game"</A>
                        </div>
                    }.into_any(),
                    // The first step of a new campaign.
                    (true, false, true) => view! {
                        <p class="hint">{NEEDED}</p>
                        <div class="doit"><A href=open.war_address() attr:class="button main">"Invite a friend"</A></div>
                    }.into_any(),
                    (true, false, false) => view! {
                        <p class="hint">{NEEDED}</p>
                        <div class="doit"><A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A></div>
                    }.into_any(),
                }}
            }
            .into_any()
        }
    };
    // Without the view, a list is the way to the famous ones.
    let famous = move || {
        let war = galaxy.war.get();
        let famous = war.setting.landmarks.iter().filter_map(|one| one.address);
        let famous =
            famous.filter(|system| *system != war.home() && !war.systems.contains_key(system));
        let rows = famous.map(|system| {
            let zone = war.setting.zone(system).map(|zone| zone.name.clone());
            let planets = count(war.system(system).planets.len(), "planet");
            let about = [Some(planets), zone]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            system_row(open, system, about.join(" · "))
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <h2>"Famous systems"</h2><ul>{rows}</ul> })
    };

    view! {
        <article>
            {next}
            <Asked />
            {move || (playable.get() && !has_team.get()).then(|| view! {
                <div class="doit"><A href=open.address("/edit-team") attr:class="button quiet">"Add your kill team"</A></div>
            })}
            {move || {
                let games = open.next_games.get();
                let rows: Vec<_> = games.iter().skip(1).map(|one| game::row(open, one)).collect();
                (!rows.is_empty()).then(|| view! { <h2>"More next games"</h2><ul>{rows}</ul> })
            }}
            <h2>"Who holds what"</h2>
            <Holders />
            <WarSoFar />
            // Without the view, these lists are the way to every place.
            <Show when=move || galaxy.flat.get()>
                <h2>"Systems of this campaign"</h2>
                <p class="hint">"400 billion star systems are yours to fight for. This device cannot show them in 3D, so choose one here or search for it."</p>
                <div class="doit"><A href=open.address("/galaxy/search") attr:class="button quiet">"Search the galaxy"</A></div>
                <Systems />
                {famous}
            </Show>
        </article>
    }
}

/// Leads from the address that the galaxy had before it became the start of a campaign.
#[component]
pub fn ToHome() -> impl IntoView {
    let open = expect_context::<Open>();
    view! { <GoOn to=open.address("") /> }
}

/// What the players rarely change: the zones and famous systems, and how they travel.
#[component]
pub fn Settings() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    Effect::new(move |_| open.set_title("Galaxy settings"));
    let form = Sending::default();
    let warp = move || galaxy.war.with(|war| war.warp);
    let switch = move |_| act(open, form, Deed::Warp { on: !warp() }, || ());
    view! {
        <article>
            <h1>"Galaxy settings"</h1>
            <TakeBack />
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
                <Show when=move || !galaxy.flat.get()>
                    <button type="button" class="quiet" on:click=move |_| galaxy.measure.notify()>"Measure speed"</button>
                </Show>
            </div>
            {form.problem()}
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
        if galaxy.flat.get_untracked() {
            // Finding the stars closest to its famous systems takes the view.
            let why = "This device cannot show the galaxy in 3D, which importing a setting needs. Import it on another one.";
            return form.fail(why.to_owned());
        }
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
            <Show when=move || !galaxy.flat.get()>
                <button type="button" class="quiet" on:click=move |_| galaxy.zoned.update(|zoned| *zoned = !*zoned)>
                    {move || if galaxy.zoned.get() { "Hide the zones" } else { "Show the zones" }}
                </button>
            </Show>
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
    let siege = claim.siege.as_ref();
    let siege = siege.map(|(attacker, wins)| format!(". {}", needs(open, attacker, *wins)));
    let siege = siege.map(|text| text.trim_end_matches('.').to_owned());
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
            None => view! { <Missing what="star system" /> }.into_any(),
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
            let players = open.holders().into_iter();
            let here = players.filter(|one| war.traveller(&one.id).at == system);
            let here: Vec<_> = here.map(|one| named(open, &one.id)).collect();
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
    let build = StoredValue::new(format!("{}/build", address_of(open, place)));
    let fought_here = move |one: &Battle| {
        let place = one.place.parse::<Place>();
        place.is_ok_and(|place| place.system == system)
    };
    view! {
        <article>
            <p class="kind">{kind}</p>
            <div class="titled">
                <h1>{move || name_of(open, place)}</h1>
                <Show when=move || can_build.get().is_ok()>
                    <Menu about="More about this system"><A href=build.get_value()>"Change this system"</A></Menu>
                </Show>
            </div>
            <div class="doit">
                // Once it is there, the map has the way back.
                <Show when=move || !galaxy.flat.get() && !galaxy.inside.get()>
                    <button type="button" class="quiet" on:click=move |_| galaxy.inside.set(true)>"See its planets"</button>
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
            <Happened heading="What happened here" kind=LinkKind::Place id=place.to_string()
                which=fought_here />
        </article>
    }
}

/// Who holds a planet, and what it takes to change that now.
fn state(open: Open, place: Place) -> String {
    let siege = open.galaxy.war.with(|war| {
        let claim = war.claim(place)?;
        let (attacker, wins) = claim.siege.as_ref()?;
        let holder = named(open, &claim.holder.player);
        let holds = if holder == "You" { "hold" } else { "holds" };
        let needs = needs(open, attacker, *wins);
        Some(format!(
            "{holder} {holds} {}. {needs}",
            name_of(open, place)
        ))
    });
    siege.unwrap_or_else(|| stake(open, place))
}

#[component]
fn PlanetPage(place: Place) -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = expect_context::<User>().id;
    Effect::new(move |_| open.set_title(&name_of(open, place)));
    let system = system_of(place.system);
    let about = move || {
        let war = galaxy.war.get();
        let index = usize::from(place.planet.unwrap_or(1)) - 1;
        let design = war.system(place.system);
        let kind = design.planets.get(index).map(|one| one.kind.label());
        let team = war
            .claim(place)
            .and_then(|claim| open.team(&claim.holder.team));
        let guard = team.map(|team| {
            let address = open.address(&format!("/teams/{}", team.id));
            view! { ", guarded by "<A href=address>{team.name}</A> }
        });
        view! {
            <span>{kind}" in "<A href=address_of(open, system)>{name_of(open, system)}</A>{guard}</span>
        }
    };
    let design = StoredValue::new(format!("{}/build", address_of(open, place)));
    let can_build = Memo::new(move |_| galaxy.war.with(|war| war.can_design(&me, place)).is_ok());
    let here = StoredValue::new(place.to_string());
    let plan = open.address(&format!("/next-game?place={place}"));
    let record = StoredValue::new(open.address(&format!("/record?place={place}")));
    let planned = Memo::new(move |_| {
        let games = open.next_games.get().into_iter();
        let games = games.filter(|game| here.with_value(|here| *here == game.place));
        games.collect::<Vec<_>>()
    });
    let is_free = Memo::new(move |_| planned.with(Vec::is_empty));
    let fought_here = move |one: &Battle| here.with_value(|here| *here == one.place);
    view! {
        <article>
            <p class="kind">{about}</p>
            <div class="titled">
                <h1>{move || name_of(open, place)}</h1>
                <Show when=move || is_free.get() || can_build.get()>
                    <Menu about="More about this planet">
                        {move || is_free.get().then(|| view! { <A href=record.get_value()>"Record a game here"</A> })}
                        {move || can_build.get().then(|| view! { <A href=design.get_value()>"Change this planet"</A> })}
                    </Menu>
                </Show>
            </div>
            <p class="lead">{move || state(open, place)}</p>
            {move || planned.get().into_iter().map(|game| view! {
                <section class="planned"><Next game small=true /></section>
            }).collect_view()}
            // One thing to do at a time: with a game planned, that one.
            <Show when=move || is_free.get()>
                <div class="doit"><A href=plan.clone() attr:class="button main">"Plan a game here"</A></div>
            </Show>
            <Happened heading="What happened here" kind=LinkKind::Place id=place.to_string()
                which=fought_here />
        </article>
    }
}

/// How many planets a kill team guards, in a sentence, with their names if there are few.
#[component]
pub fn Guards(team: String) -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let places = open.galaxy.war.with(|war| guarded(war, &team));
        match places.len() {
            0 => ().into_any(),
            few @ 1..=3 => {
                let names = places.into_iter().enumerate().map(|(index, place)| {
                    let before = match index {
                        0 => "",
                        _ if index + 1 == few => " and ",
                        _ => ", ",
                    };
                    view! { {before}<A href=address_of(open, place)>{name_of(open, place)}</A> }
                });
                view! { " Guards "{names.collect_view()}"." }.into_any()
            }
            many => format!(" Guards {many} planets.").into_any(),
        }
    }
}

fn guarded(war: &War, team: &str) -> Vec<Place> {
    let claims = war.systems.iter().flat_map(|(system, touched)| {
        touched.claims.iter().map(|(planet, claim)| {
            let planet = Some(*planet);
            let system = *system;
            (Place { system, planet }, claim)
        })
    });
    let held = claims.filter(|(_, claim)| claim.holder.team == team);
    held.map(|(place, _)| place).collect()
}

/// The planets that a kill team took and still guards, on its page.
#[component]
pub fn Garrisons(team: String) -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let war = open.galaxy.war.get();
        let rows = guarded(&war, &team).into_iter().map(|place| {
            let about = format!("In {}", name_of(open, system_of(place.system)));
            let holder = war.claim(place).map(|claim| claim.holder.player.clone());
            row(open, place, holder, about)
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| {
            view! { <h2>{format!("Guards {}", count(rows.len(), "planet"))}</h2><ul>{rows}</ul> }
        })
    }
}

/// Loads what happened in the galaxy.
pub async fn load(campaign: String) -> Result<Vec<Entry>, Problem> {
    api::galaxy(campaign).await
}
