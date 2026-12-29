//! The missions for the tabletop, which every campaign shares: the list, their pages, what the
//! players agree on, and choosing one for the next game. The board itself is in `board.rs`.

use crate::api::{self, Library, Problem};
use crate::board::{Board, BuildBoard, Piece, inches};
use crate::campaign::{Open, STORIES};
use crate::components::count;
use crate::components::{Icon, Load, NEXT, Screen, Sending};
use crate::games::result;
use crate::terrain::{Changes, RemoveFrom};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{
    CampaignDetails, ErrorCode, LONGEST_LINE, LONGEST_TERM, Layout, MOST_TURNS, Mission as Written,
    MissionContent, MissionEdit, MissionKind, MissionSummary, PlayedMission as Played, Terms,
    Terrain,
};

/// The campaign that a player came from, and its next game if they are looking for a mission for
/// it. It travels along in the address, because these pages belong to no campaign.
#[derive(Clone, Default, PartialEq)]
pub struct Way {
    campaign: Option<String>,
    game: Option<String>,
}

impl Way {
    pub fn here() -> Self {
        use_query_map().with_untracked(|query| Self {
            campaign: query.get("campaign"),
            game: query.get("game"),
        })
    }

    /// The end of an address that keeps the way back.
    pub fn query(&self) -> String {
        self.parts(None)
    }

    pub fn with(&self, name: &str, value: &str) -> String {
        self.parts(Some((name, value)))
    }

    fn parts(&self, more: Option<(&str, &str)>) -> String {
        let campaign = self.campaign.as_deref().map(|id| ("campaign", id));
        let game = self.game.as_deref().map(|id| ("game", id));
        let parts: Vec<_> = [more, campaign, game]
            .into_iter()
            .flatten()
            .map(|(name, value)| {
                let value = String::from(js_sys::encode_uri_component(value));
                format!("{name}={value}")
            })
            .collect();
        match parts.is_empty() {
            true => String::new(),
            false => format!("?{}", parts.join("&")),
        }
    }

    pub fn mission(&self, id: &str, rest: &str) -> String {
        format!("/missions/{id}{rest}{}", self.query())
    }

    fn to_missions(&self) -> (String, String) {
        (format!("/missions{}", self.query()), "Missions".to_owned())
    }
}

fn kind_name(kind: MissionKind) -> &'static str {
    match kind {
        MissionKind::Assassination => "Assassination",
        MissionKind::Sabotage => "Sabotage",
        MissionKind::Rescue => "Rescue",
        MissionKind::Extraction => "Extraction",
        MissionKind::Defence => "Defence",
        MissionKind::BoardingAction => "Boarding action",
        MissionKind::BossFight => "Boss fight",
    }
}

/// What the group is missing for a board, or nothing if it owns enough.
pub fn warning(layout: &Layout, terrain: &[Terrain]) -> Option<String> {
    let needs = layout.needs(terrain);
    let missing: Vec<_> = needs
        .into_iter()
        .filter(|(one, uses)| *uses > usize::from(one.content.count))
        .map(|(one, uses)| format!("{uses} × {}, but you own {}", one.name, one.content.count))
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "This board needs more than you own: {}.",
            missing.join("; ")
        )
    })
}

/// The mission of a next game on the page of its campaign, or the way to choose one.
#[component]
pub fn MissionOf(game: String, mission: Option<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let way = Way {
        campaign: Some(open.id()),
        game: Some(game),
    };
    let row = |address: String, title: String, about: &'static str| {
        view! {
            <ul>
                <li>
                    <A href=address attr:class="row">
                        <Icon path=STORIES />
                        <span><b>{title}</b><small>{about}</small></span>
                    </A>
                </li>
            </ul>
        }
    };
    match mission {
        None => row(
            way.to_missions().0,
            "Choose a mission".to_owned(),
            "Or build one with the terrain you own",
        )
        .into_any(),
        Some(id) => {
            let address = way.mission(&id, "");
            let id = StoredValue::new(id);
            view! {
                <Load what="the mission" from=move || async move { api::mission(&id.get_value()).await }
                    show=move |mission: Written| row(address.clone(), mission.name, "The mission, with its board") />
            }
            .into_any()
        }
    }
}

/// Every mission, and the ways to a new one and to the terrain.
#[component]
pub fn Missions() -> impl IntoView {
    let way = Way::here();
    let shown = RwSignal::new(0);
    let is_choosing = way.game.is_some();
    let title = if is_choosing {
        "Choose a mission"
    } else {
        "Missions"
    };
    let back = way
        .campaign
        .as_ref()
        .map(|id| (format!("/campaigns/{id}"), "Campaign".to_owned()));
    let back = back.unwrap_or_else(|| ("/".to_owned(), "Campaigns".to_owned()));
    view! {
        <Screen title=title back=back>
            <p class="lead">"Build the board from the terrain you own, and agree on what the game is about."</p>
            {move || {
                shown.get();
                let way = way.clone();
                view! { <Load what="the missions" from=api::missions show=move |all| list(all, &way) /> }
            }}
            <Changes of=Library::Missions undone=move || shown.update(|times| *times += 1) />
        </Screen>
    }
}

fn list(all: Vec<MissionSummary>, way: &Way) -> impl IntoView + use<> {
    let rows = all.into_iter().map(|one| {
        let pieces = count(one.pieces as usize, "piece");
        let about = match one.kind {
            Some(kind) => format!("{}, {pieces} of terrain", kind_name(kind)),
            None => format!("{pieces} of terrain"),
        };
        view! {
            <li>
                <A href=way.mission(&one.id, "") attr:class="row">
                    <span><b>{one.name}</b><small>{about}</small></span>
                    <Icon path=NEXT />
                </A>
            </li>
        }
    });
    let rows = rows.collect_view();
    view! {
        <div class="doit">
            <A href=format!("/missions/new{}", way.query()) attr:class="button main">"New mission"</A>
            <A href=format!("/terrain{}", way.query()) attr:class="button quiet">"Your terrain"</A>
        </div>
        {match rows.is_empty() {
            true => view! { <p class="hint intro">"There are no missions yet."</p> }.into_any(),
            false => view! { <ul class="intro">{rows}</ul> }.into_any(),
        }}
    }
}

/// A mission with what its pages need besides it.
type Loaded = (Written, Vec<Terrain>, Option<CampaignDetails>);

async fn load(id: String, campaign: Option<String>) -> Result<Loaded, Problem> {
    let campaign = async move {
        match campaign {
            Some(id) => api::campaign(id).await.map(Some),
            None => Ok(None),
        }
    };
    futures::try_join!(async { api::mission(&id).await }, api::terrain(), campaign)
}

fn id_here() -> String {
    use_params_map().with_untracked(|params| params.get("mission").unwrap_or_default())
}

/// The page of a mission, also to read while players set up the table.
#[component]
pub fn Mission() -> impl IntoView {
    let way = Way::here();
    let id = StoredValue::new(id_here());
    let campaign = StoredValue::new(way.campaign.clone().filter(|_| way.game.is_some()));
    let title = RwSignal::new("Mission".to_owned());
    let back = way.to_missions();
    view! {
        <Screen title=title back=back>
            <Load what="the mission" from=move || load(id.get_value(), campaign.get_value()) show=move |loaded: Loaded| {
                title.set(loaded.0.name.clone());
                view! { <About loaded way=way.clone() /> }
            } />
        </Screen>
    }
}

/// What everyone reads about a mission, in parts, because what players can do stands between them.
struct Told {
    about: String,
    board: AnyView,
    /// Whether the size of a piece on the board is not measured.
    guessed: bool,
    is_empty: bool,
    needs: AnyView,
    texts: AnyView,
}

/// Tells about a mission. Only one that may still be played says what the group owns.
fn told(content: MissionContent, terrain: Vec<Terrain>, was_played: bool) -> Told {
    let MissionContent {
        kind,
        layout,
        terms,
    } = content;
    let turns = terms.turns.map(|turns| count(turns.into(), "turn"));
    let about: Vec<_> = [
        kind.map(|kind| kind_name(kind).to_owned()),
        Some(terms.killzone.clone()).filter(|one| !one.is_empty()),
        Some(format!(
            "{} × {}″",
            inches(layout.width),
            inches(layout.depth)
        )),
        turns,
    ]
    .into_iter()
    .flatten()
    .collect();
    let needed = layout.needs(&terrain);
    let guessed = needed.iter().any(|(one, _)| !one.content.is_measured);
    let rows: Vec<_> = needed
        .into_iter()
        .map(|(one, uses)| {
            let owned = usize::from(one.content.count);
            let note = (uses > owned && !was_played).then(|| format!("You own {owned}"));
            view! {
                <li class="row">
                    <Piece content=one.content.clone() />
                    <span><b>{one.name.clone()}</b>{note.map(|note| view! { <small class="wrong">{note}</small> })}</span>
                    <span class="times">{format!("{uses} ×")}</span>
                </li>
            }
        })
        .collect();
    let heading = if was_played {
        "On the board"
    } else {
        "To set up"
    };
    let needs = (!rows.is_empty()).then(|| view! { <h2>{heading}</h2><ul>{rows}</ul> });
    let is_empty =
        layout.pieces.is_empty() && layout.zones.is_empty() && layout.objectives.is_empty();
    let part = |title: &'static str, text: &str| {
        (!text.is_empty())
            .then(|| view! { <h2>{title}</h2><p class="written">{text.to_owned()}</p> })
    };
    // Twists and event cards are one on each line.
    let cards = |title: &'static str, text: &str| {
        let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let rows: Vec<_> = lines
            .map(|line| view! { <li class="rule">{line.to_owned()}</li> })
            .collect();
        (!rows.is_empty()).then(|| view! { <h2>{title}</h2><ul>{rows}</ul> })
    };
    let texts = view! {
        {part("What it is about", &terms.briefing)}
        {part("Scoring", &terms.scoring)}
        {cards("Twists", &terms.twists)}
        {cards("Event cards", &terms.events)}
        {part("What it changes afterwards", &terms.consequences)}
    };
    let terrain = StoredValue::new(terrain);
    Told {
        about: about.join(" · "),
        board: view! { <div class="on-page"><Board layout terrain /></div> }.into_any(),
        guessed,
        is_empty,
        needs: needs.into_any(),
        texts: texts.into_any(),
    }
}

#[component]
fn About(loaded: Loaded, way: Way) -> impl IntoView {
    let (mission, terrain, campaign) = loaded;
    let missing = warning(&mission.content.layout, &terrain);
    let told = told(mission.content, terrain, false);
    // The game may have been played or called off by now.
    let game = campaign.and_then(|campaign| {
        let mut games = campaign.next_games.into_iter();
        games.find(|game| Some(&game.id) == way.game.as_ref())
    });
    let is_playing = game.is_some();
    let attach = game.map(|game| {
        let is_this = game.mission_id.as_ref() == Some(&mission.id);
        let choice = (!is_this).then(|| mission.id.clone());
        view! { <Attach campaign=game.campaign_id game=game.id choice /> }
    });
    let build = if is_playing || !told.is_empty {
        "button quiet"
    } else {
        "button main"
    };
    view! {
        <p class="kind">{told.about}</p>
        {told.board}
        {missing.map(|text| view! { <p class="wrong">{text}</p> })}
        {told.guessed.then(|| view! {
            <p class="hint">"Dashed pieces are not measured yet, so they may take more or less room."</p>
        })}
        {attach}
        <div class="doit">
            <A href=way.mission(&mission.id, "/board") attr:class=build>{if told.is_empty { "Build the board" } else { "Change the board" }}</A>
            <A href=way.mission(&mission.id, "/edit") attr:class="button quiet">"Change the text"</A>
        </div>
        {told.needs}
        {told.texts}
        <RemoveFrom library=Library::Missions id=mission.id.clone() what="Remove this mission" to=way.to_missions().0 />
    }
}

/// The way from a game to the mission that it was played with.
pub fn played_mission(open: Open, game: &str, name: String) -> impl IntoView + use<> {
    let address = open.address(&format!("/games/{game}/mission"));
    view! {
        <ul>
            <li>
                <A href=address attr:class="row">
                    <Icon path=STORIES />
                    <span><b>{name}</b><small>"The mission, as it was that day"</small></span>
                </A>
            </li>
        </ul>
    }
}

/// The mission that a game was played with, as it was then. Nobody can change it.
#[component]
pub fn PlayedMission() -> impl IntoView {
    let open = expect_context::<Open>();
    let id = use_params_map().with_untracked(|params| params.get("game").unwrap_or_default());
    let battles = open.battles.get_untracked();
    let game = battles.into_iter().find(|battle| battle.id == id);
    let game = game.map_or("a game".to_owned(), |battle| result(open, &battle));
    let address = open.address(&format!("/games/{id}"));
    let id = StoredValue::new(id);
    Effect::new(move |_| open.set_title("Mission"));
    let show = move |played: Played| {
        let game = game.clone();
        let told = told(played.mission.content, played.terrain, true);
        view! {
            <p class="kind"><span>"Played in "<A href=address.clone()>{game}</A></span></p>
            <h1>{played.mission.name}</h1>
            <p class="lead">{told.about}</p>
            {(!told.is_empty).then_some(told.board)}
            {told.guessed.then(|| view! { <p class="hint">"Dashed pieces were not measured then."</p> })}
            {told.needs}
            {told.texts}
        }
    };
    view! {
        <article>
            <Load what="the mission" from=move || async move { api::played_mission(&open.id(), &id.get_value()).await } show />
        </article>
    }
}

/// Makes this the mission of the next game, or takes it off without a `choice`.
#[component]
fn Attach(campaign: String, game: String, choice: Option<String>) -> impl IntoView {
    let form = Sending::default();
    let navigate = use_navigate();
    let is_this = choice.is_none();
    let send = move |_| {
        let (campaign, game, choice) = (campaign.clone(), game.clone(), choice.clone());
        let (navigate, address) = (navigate.clone(), format!("/campaigns/{campaign}"));
        let done = async move { api::choose_mission(&campaign, &game, choice).await };
        form.send(done, move |()| navigate(&address, Default::default()));
    };
    view! {
        {is_this.then(|| view! { <p class="lead">"This is the mission of your next game."</p> })}
        <div class="doit">
            <button type="button" class=if is_this { "quiet" } else { "main" } on:click=send disabled=form.busy>
                {if is_this { "Play without it" } else { "Play this in the next game" }}
            </button>
        </div>
        {form.problem()}
    }
}

/// Builds the board of the mission in the address.
#[component]
pub fn EditBoard() -> impl IntoView {
    let way = Way::here();
    let id = id_here();
    let back = (way.mission(&id, ""), "Mission".to_owned());
    let id = StoredValue::new(id);
    view! {
        <Screen title="Build the board" back=back>
            <Load what="the board" from=move || load(id.get_value(), None) show=move |(mission, terrain, _): Loaded| {
                view! { <BuildBoard mission terrain way=way.clone() /> }
            } />
        </Screen>
    }
}

/// Starts a mission. Its board comes next, and everything else can wait.
#[component]
pub fn NewMission() -> impl IntoView {
    let way = Way::here();
    let name = RwSignal::new(String::new());
    let kind = RwSignal::new(None);
    let form = Sending::default();
    let navigate = use_navigate();
    let back = way.to_missions();
    let add = move |event: SubmitEvent| {
        event.prevent_default();
        let edit = MissionEdit {
            name: name.get_untracked(),
            content: MissionContent {
                kind: kind.get_untracked(),
                ..MissionContent::default()
            },
            revision: 0,
        };
        let (way, navigate) = (way.clone(), navigate.clone());
        let done = async move { api::save_in::<Written>(Library::Missions, None, &edit).await };
        form.send(done, move |mission| {
            navigate(&way.mission(&mission.id, "/board"), Default::default());
        });
    };
    view! {
        <Screen title="New mission" back=back>
            <form on:submit=add>
                <NameAndKind name kind />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Build the board"</button>
            </form>
        </Screen>
    }
}

#[component]
fn NameAndKind(name: RwSignal<String>, kind: RwSignal<Option<MissionKind>>) -> impl IntoView {
    let kinds = MissionKind::ALL
        .into_iter()
        .enumerate()
        .map(|(index, one)| {
            let chosen = kind.get_untracked() == Some(one);
            view! { <option value=index.to_string() selected=chosen>{kind_name(one)}</option> }
        });
    let choose = move |event| {
        let index: Option<usize> = event_target_value(&event).parse().ok();
        kind.set(index.and_then(|index| MissionKind::ALL.get(index).copied()));
    };
    view! {
        <div class="field">
            <label for="name">"Name"</label>
            <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name />
        </div>
        <div class="field">
            <label for="kind">"Kind of mission"</label>
            <select id="kind" on:change=choose>
                <option value="">"No kind"</option>
                {kinds.collect_view()}
            </select>
        </div>
    }
}

/// Changes everything about the mission in the address except its board.
#[component]
pub fn EditMission() -> impl IntoView {
    let way = Way::here();
    let id = id_here();
    let to = way.mission(&id, "");
    let id = StoredValue::new(id);
    let back = (to.clone(), "Mission".to_owned());
    view! {
        <Screen title="Change the text" back=back>
            <Load what="the mission" from=move || async move { api::mission(&id.get_value()).await }
                show=move |mission: Written| view! { <Text mission to=to.clone() /> } />
        </Screen>
    }
}

/// Saves the name, the kind and the texts, also if someone changed the board meanwhile.
async fn save(before: Written, edit: impl Fn(&mut Written)) -> Result<Written, Problem> {
    let send = async |mut mission: Written| {
        edit(&mut mission);
        let id = mission.id;
        let edit = MissionEdit {
            name: mission.name,
            content: mission.content,
            revision: mission.revision,
        };
        api::save_in::<Written>(Library::Missions, Some(&id), &edit).await
    };
    match send(before.clone()).await {
        Err(Problem::Refused(error)) if error.code == ErrorCode::Conflict => {
            let now = api::mission(&before.id).await?;
            let texts = |one: &Written| {
                let content = &one.content;
                (one.name.clone(), content.kind, content.terms.clone())
            };
            match texts(&now) == texts(&before) {
                true => send(now).await,
                false => Err(Problem::Refused(error)),
            }
        }
        sent => sent,
    }
}

#[component]
fn Text(mission: Written, to: String) -> impl IntoView {
    let name = RwSignal::new(mission.name.clone());
    let kind = RwSignal::new(mission.content.kind);
    let terms = mission.content.terms.clone();
    let turns = RwSignal::new(
        terms
            .turns
            .map(|turns| turns.to_string())
            .unwrap_or_default(),
    );
    let killzone = RwSignal::new(terms.killzone);
    let [briefing, scoring, twists, events, consequences] = [
        terms.briefing,
        terms.scoring,
        terms.twists,
        terms.events,
        terms.consequences,
    ]
    .map(RwSignal::new);
    let form = Sending::default();
    let navigate = use_navigate();
    let send = move |event: SubmitEvent| {
        event.prevent_default();
        let terms = Terms {
            killzone: killzone.get_untracked(),
            turns: turns.get_untracked().trim().parse().ok(),
            briefing: briefing.get_untracked(),
            scoring: scoring.get_untracked(),
            twists: twists.get_untracked(),
            events: events.get_untracked(),
            consequences: consequences.get_untracked(),
        };
        let (name, kind) = (name.get_untracked(), kind.get_untracked());
        let (navigate, to) = (navigate.clone(), to.clone());
        let done = save(mission.clone(), move |mission| {
            mission.name.clone_from(&name);
            mission.content.kind = kind;
            mission.content.terms = terms.clone();
        });
        form.send(done, move |_| navigate(&to, Default::default()));
    };
    let text = |id: &'static str,
                label: &'static str,
                hint: &'static str,
                value: RwSignal<String>| {
        let hint_id = format!("{id}-hint");
        view! {
            <div class="field">
                <label for=id>{label}</label>
                <textarea id=id rows="4" maxlength=LONGEST_TERM.to_string() bind:value=value aria-describedby=hint_id.clone()></textarea>
                <p class="hint" id=hint_id>{hint}</p>
            </div>
        }
    };
    view! {
        <p class="hint intro">"Everything but the name can stay empty. Write rules in your own words, not from a rulebook."</p>
        <form on:submit=send>
            <NameAndKind name kind />
            <div class="field">
                <label for="killzone">"Killzone"</label>
                <input id="killzone" maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=killzone aria-describedby="killzone-hint" />
                <p class="hint" id="killzone-hint">"What the place is, such as a flooded market."</p>
            </div>
            <div class="field">
                <label for="turns">"How many turns"</label>
                <input id="turns" type="number" inputmode="numeric" min="1" max=MOST_TURNS.to_string() bind:value=turns />
            </div>
            {text("briefing", "What it is about", "Why the two sides fight here.", briefing)}
            {text("scoring", "Scoring", "What gives points, and who wins.", scoring)}
            {text("twists", "Twists", "One on each line. What makes this game different.", twists)}
            {text("events", "Event cards", "One on each line. Copy them onto paper before the game.", events)}
            {text("consequences", "What it changes afterwards", "What happens to the story if one side wins, or the other.", consequences)}
            {form.problem()}
            <button type="submit" class="main" disabled=form.busy>"Save"</button>
        </form>
    }
}
