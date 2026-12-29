//! A campaign: the map, which has its own section on a phone and is next to every page otherwise, its overview, and its settings.

use crate::api::{self, Problem};
use crate::campaigns::Fields;
use crate::components::{BACK, Emblem, Icon, Load, Sending, ToAccount, set_title};
use crate::galaxy::{self, Galaxy};
use crate::game::{Next, can_play};
use crate::games::{Timeline, Waiting, War};
use crate::planets::{count, holdings};
use crate::space::{self, Space};
use crate::teams;
use ::galaxy::war::Entry;
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::{use_location, use_params_map};
use shared::{
    Battle, CampaignDetails, CampaignEdit, CampaignMap, Faction, LoreSummary, NextGame, Operative,
    Planet, Team, User,
};

// Drawings of the sections: a house, a star with an orbit, a clock, a galaxy, two people and an open book.
const HOME: &str = "M4 11 12 4l8 7v9h-5v-6H9v6H4z";
const MAP: &str = "M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M18.4 4.2a1.4 1.4 0 1 0 0 2.8 1.4 1.4 0 0 0 0-2.8";
const CHRONICLE: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 7.5V12l3 2";
const GALAXY: &str = "M12 10.2a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6M8.5 14.5C5.5 11 8 6 13 6c4.5 0 8 3 8 7M15.5 9.5C18.5 13 16 18 11 18c-4.5 0-8-3-8-7";
const TEAMS: &str = "M9 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7M2.5 19.5c.3-3.5 2.8-5.5 6.5-5.5s6.2 2 6.5 5.5M15.5 4.9a3.5 3.5 0 0 1 0 6.2M18 14.6c2 .8 3.2 2.5 3.5 4.9";
pub const STORIES: &str =
    "M12 7c-2-1.6-4.7-2-8-2v13c3.3 0 6 .4 8 2 2-1.6 4.7-2 8-2V5c-3.3 0-6 .4-8 2ZM12 7v13";

/// The widest screen that counts as a phone, in CSS pixels.
pub const PHONE: f64 = 760.0;

/// What a campaign needs before it can open.
type Loaded = (CampaignDetails, CampaignMap, Vec<LoreSummary>, Vec<Entry>);

/// The campaign that is open, for everything in it.
#[derive(Clone, Copy)]
pub struct Open {
    pub details: RwSignal<CampaignDetails>,
    pub map: RwSignal<CampaignMap>,
    /// The stories that the player may read, the latest first, without the whole texts.
    pub lore: RwSignal<Vec<LoreSummary>>,
    /// The planet whose page is open, or where the game on the page was, by its place in the list.
    pub planet: Memo<Option<usize>>,
    /// The star system of that planet, or else the first one.
    pub system: Memo<Option<String>>,
    pub next_game: Memo<Option<NextGame>>,
    /// Every reported game, the latest first.
    pub battles: Memo<Vec<Battle>>,
    pub teams: Memo<Vec<Team>>,
    pub operatives: Memo<Vec<Operative>>,
    /// The planet that the mouse or the keyboard points at, on the map or on a page.
    pub pointed: RwSignal<Option<usize>>,
    /// Whether the screen is as narrow as a phone. The same width as in style.css.
    pub narrow: Memo<bool>,
    pub galaxy: Galaxy,
}

impl Open {
    pub fn id(self) -> String {
        self.details
            .with_untracked(|details| details.campaign.id.clone())
    }

    /// An address inside the campaign, such as `/players`.
    pub fn address(self, rest: &str) -> String {
        format!("/campaigns/{}{rest}", self.id())
    }

    /// Where the whole star system is on the map.
    pub fn whole_map(self) -> String {
        self.address(if self.narrow.get() { "/map" } else { "" })
    }

    /// Asks the server for how the campaign is now.
    pub async fn load(self) -> Result<Loaded, Problem> {
        let id = self.id();
        futures::try_join!(
            api::campaign(id.clone()),
            api::map(id.clone()),
            api::lore(id.clone()),
            galaxy::load(id)
        )
    }

    /// Shows the campaign as it was loaded.
    pub fn show(self, (details, map, lore, entries): Loaded) {
        // What did not change is not drawn again.
        if self.details.with_untracked(|before| before != &details) {
            self.details.set(details);
        }
        if self.map.with_untracked(|before| before != &map) {
            self.map.set(map);
        }
        if self.lore.with_untracked(|before| before != &lore) {
            self.lore.set(lore);
        }
        if self
            .galaxy
            .entries
            .with_untracked(|before| before != &entries)
        {
            self.galaxy.entries.set(entries);
        }
    }

    /// Shows a section in the browser tab.
    pub fn set_title(self, section: &str) {
        let name = self.details.with(|details| details.campaign.name.clone());
        set_title(&format!("{section} · {name}"));
    }

    /// A faction, and its place in the list.
    pub fn faction(self, id: &str) -> Option<(usize, Faction)> {
        self.map.with_untracked(|map| {
            let mut factions = map.factions.iter().cloned().enumerate();
            factions.find(|(_, faction)| faction.id == id)
        })
    }

    /// The faction that holds a planet, and its place in the list.
    pub fn holder(self, planet: &Planet) -> Option<(usize, Faction)> {
        self.faction(planet.controller_id.as_ref()?)
    }

    pub fn team(self, id: &str) -> Option<Team> {
        self.teams
            .with(|teams| teams.iter().find(|team| team.id == id).cloned())
    }

    /// Who holds a planet, such as `The Lamplighters for Lantern Host`, or only the faction if no
    /// kill team took it.
    pub fn held_by(self, planet: &Planet) -> Option<String> {
        let (_, faction) = self.holder(planet)?;
        let team = planet.holding_team_id.as_ref();
        Some(match team.and_then(|id| self.team(id)) {
            Some(team) => format!("{} for {}", team.name, faction.name),
            None => faction.name,
        })
    }

    pub fn planet_name(self, id: &str) -> String {
        self.map.with_untracked(|map| {
            let planet = map.planets.iter().find(|planet| planet.id == id);
            planet.map(|planet| planet.name.clone()).unwrap_or_default()
        })
    }

    pub fn player(self, id: &str) -> String {
        self.details.with_untracked(|details| {
            let player = details.players.iter().find(|player| player.id == id);
            player.map(|player| player.name.clone()).unwrap_or_default()
        })
    }
}

#[component]
pub fn Campaign() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|params| params.get("id").unwrap_or_default()));
    move || {
        id.track();
        view! {
            <Load what="the campaign" from=move || load(id.get_untracked()) show=open page=true />
        }
    }
}

async fn load(id: String) -> Result<Loaded, Problem> {
    space::prepare();
    futures::try_join!(
        api::campaign(id.clone()),
        api::map(id.clone()),
        api::lore(id.clone()),
        galaxy::load(id)
    )
}

fn open((details, map, lore, entries): Loaded) -> impl IntoView {
    let map = RwSignal::new(map);
    let details = RwSignal::new(details);
    let lore = RwSignal::new(lore);
    let next_game = Memo::new(move |_| details.with(|details| details.next_game.clone()));
    let battles = Memo::new(move |_| details.with(|details| details.battles.clone()));
    let teams = Memo::new(move |_| details.with(|details| details.teams.clone()));
    let operatives = Memo::new(move |_| details.with(|details| details.operatives.clone()));
    let params = use_params_map();
    let planet = Memo::new(move |_| {
        let game = params.with(|params| params.get("game"));
        let fought = battles.with(|battles| {
            let battle = battles
                .iter()
                .find(|battle| Some(&battle.id) == game.as_ref());
            battle.map(|battle| battle.planet_id.clone())
        });
        let id = params.with(|params| params.get("planet")).or(fought)?;
        map.with_untracked(|map| map.planets.iter().position(|planet| planet.id == id))
    });
    let system = Memo::new(move |_| {
        map.with_untracked(|map| match planet.get() {
            Some(planet) => Some(map.planets[planet].system_id.clone()),
            None => map.systems.first().map(|system| system.id.clone()),
        })
    });
    let width = || window().inner_width().ok().and_then(|width| width.as_f64());
    let narrow = move || width().is_some_and(|width| width <= PHONE);
    let is_narrow = RwSignal::new(narrow());
    let resized = window_event_listener(leptos::ev::resize, move |_| is_narrow.set(narrow()));
    on_cleanup(move || resized.remove());
    let narrow = Memo::new(move |_| is_narrow.get());
    let open = Open {
        details,
        map,
        lore,
        planet,
        system,
        next_game,
        battles,
        teams,
        operatives,
        pointed: RwSignal::new(None),
        narrow,
        galaxy: Galaxy::new(entries),
    };
    provide_context(open);

    // Another player may have reported or confirmed a game while this one looked elsewhere.
    let back = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if !document().hidden() {
            spawn_local(async move {
                // Without an answer, the page stays as it is. The player may also have left.
                let loaded = open.load().await;
                if let (Ok(loaded), false) = (loaded, open.details.is_disposed()) {
                    open.show(loaded);
                }
            });
        }
    });
    on_cleanup(move || back.remove());

    // Next to the map, the page scrolls on its own, and the browser does not reset that.
    let read = NodeRef::<html::Main>::new();
    let path = use_location().pathname;
    Effect::new(move |_| {
        path.track();
        // What it pointed at may be gone, and says nothing about that.
        open.pointed.set(None);
        if let Some(read) = read.get_untracked() {
            read.set_scroll_top(0);
        }
    });
    // On a phone, the map only runs in its own section and over the page of a planet.
    let whole = Memo::new(move |_| narrow.get() && path.get() == open.address("/map"));
    // At the table, there is nothing on the screen but the player's own team.
    let playing = Memo::new(move |_| path.get() == open.address("/play"));
    let in_galaxy = open.galaxy.shown;
    let shown = Memo::new(move |_| {
        !playing.get()
            && (!narrow.get() || whole.get() || planet.get().is_some() || in_galaxy.get())
    });
    // Once it has started, it stays, so that it is there at once the next time.
    let started = Memo::new(move |before| before == Some(&true) || shown.get());
    view! {
        <div class="app" class:whole=whole class:playing=playing class:deep=in_galaxy class:seeking=open.galaxy.seeking>
            <header class="top">
                <A href="/" attr:class="tool" attr:aria-label="All campaigns"><Icon path=BACK /></A>
                <A href=open.address("") exact=true attr:class="brand">
                    {move || open.details.with(|details| details.campaign.name.clone())}
                </A>
                <nav aria-label="Campaign">
                    <A href=open.address("") exact=true><Icon path=HOME />"Overview"</A>
                    <A href=open.address("/map") attr:class="phone"><Icon path=MAP />"Map"</A>
                    <A href=open.address("/chronicle")><Icon path=CHRONICLE />"Chronicle"</A>
                    <A href=open.address("/galaxy")><Icon path=GALAXY />"Galaxy"</A>
                    <A href=open.address("/planets") attr:class="wide">"Planets"</A>
                    <A href=open.address("/teams")><Icon path=TEAMS />"Teams"</A>
                    <A href=open.address("/stories")><Icon path=STORIES />"Stories"</A>
                    <A href=open.address("/players") attr:class="wide">"Players"</A>
                    <A href=open.address("/settings") attr:class="wide">"Settings"</A>
                </nav>
                <ToAccount />
            </header>
            <section class="space" aria-label="Map" hidden=move || !shown.get()>
                <Show when=move || !in_galaxy.get() && started.get()><Space shown /></Show>
                <Show when=move || in_galaxy.get()><galaxy::Sky shown /></Show>
                {move || planet.get().map(|_| view! {
                    <A href=move || open.whole_map() attr:class="all"><Icon path=BACK />"All planets"</A>
                })}
            </section>
            <Timeline />
            <main id="content" class="read" tabindex="-1" node_ref=read><Outlet /></main>
        </div>
    }
}

/// The map on its own on a phone. On a wide screen it is next to every page, also to the overview.
#[component]
pub fn Map() -> impl IntoView {
    let open = expect_context::<Open>();
    move || match open.narrow.get() {
        true => {
            Effect::new(move |_| open.set_title("Map"));
            view! { <h1 class="unseen">"Map"</h1> }.into_any()
        }
        false => view! { <Overview /> }.into_any(),
    }
}

/// The next game, the last ones, what the campaign is about, and who holds what.
#[component]
pub fn Overview() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Overview"));
    let name = move || open.details.with(|details| details.campaign.name.clone());
    let holders = move || {
        let map = open.map.get();
        let factions = map.factions.iter().enumerate().map(|(index, faction)| {
            let emblem = Some((index, faction.colour.clone()));
            let (name, held) = (faction.name.clone(), holdings(&map, Some(&faction.id)));
            view! {
                <li>
                    <A href=open.address(&format!("/factions/{}", faction.id)) attr:class="row">
                        <Emblem of=emblem />
                        <span><b>{name}</b><small>{held}</small></span>
                    </A>
                </li>
            }
        });
        let factions = factions.collect_view();
        let mut planets = map.planets.iter();
        let free = planets.any(|planet| planet.controller_id.is_none());
        view! {
            <ul>
                {factions}
                {free.then(|| view! {
                    <li class="row">
                        <Emblem of=None />
                        <span><b>"Nobody yet"</b><small>{holdings(&map, None)}</small></span>
                    </li>
                })}
            </ul>
        }
    };
    let (planets, factions) = open
        .map
        .with_untracked(|map| (map.planets.len(), map.factions.len()));
    let playable = Memo::new(move |_| can_play(open));
    let me = expect_context::<User>().id;
    let has_team = Memo::new(move |_| {
        open.teams
            .with(|teams| teams.iter().any(|team| team.owner_id == me))
    });
    let players = open.details.with_untracked(|details| {
        let names = details.players.iter().map(|player| player.name.clone());
        names.collect::<Vec<_>>()
    });
    view! {
        <article>
            {move || match open.next_game.get() {
                Some(game) => view! {
                    <Next game />
                    <h2>{name}</h2>
                }.into_any(),
                None => view! { <h1>{name}</h1> }.into_any(),
            }}
            {move || {
                let text = open.details.with(|details| details.campaign.description.clone());
                (!text.is_empty()).then(|| view! { <p class="lead written">{text}</p> })
            }}
            <p class="kind">{format!("{} and {}", count(planets, "planet"), count(factions, "faction"))}</p>
            {move || (open.next_game.get().is_none() && playable.get()).then(|| view! {
                <div class="doit">
                    <A href=open.address("/next-game") attr:class="button main">"Plan the next game"</A>
                    <A href=open.address("/record") attr:class="button quiet">"Record a game"</A>
                </div>
            })}
            // The first step of a new campaign.
            {move || (!playable.get()).then(|| view! {
                <p class="hint">"A game is between two kill teams. Add yours, and invite a friend who adds theirs."</p>
                <div class="doit"><A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A></div>
            })}
            <Waiting />
            <War />
            {move || {
                let teams = teams::list(open, |_| true);
                (!teams.is_empty()).then(|| view! { <h2>"Kill teams"</h2><ul>{teams}</ul> })
            }}
            {move || (playable.get() && !has_team.get()).then(|| view! {
                <div class="doit"><A href=open.address("/edit-team") attr:class="button quiet">"Add your kill team"</A></div>
            })}
            <h2>"Who holds what"</h2>
            {holders}
            <div class="doit"><A href=open.address("/planets") attr:class="button quiet">"List of planets"</A></div>
            <h2>{count(players.len(), "player")}</h2>
            <p class="names-of">{players.join(", ")}</p>
            <div class="doit">
                <A href=open.address("/players") attr:class="button quiet">"Invite a friend"</A>
                <A href=open.address("/settings") attr:class="button quiet">"Campaign settings"</A>
                <A href=format!("/missions?campaign={}", open.id()) attr:class="button quiet">"Missions and terrain"</A>
            </div>
        </article>
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Settings"));
    let campaign = open.details.get_untracked().campaign;
    let name = RwSignal::new(campaign.name);
    let description = RwSignal::new(campaign.description);
    let saved = RwSignal::new("");
    let form = Sending::default();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        saved.set("");
        let before = open.details.get_untracked().campaign;
        // Only what the player changed, so that it does not undo what others change meanwhile.
        let changed = |now: String, before: &str| (now != before).then_some(now);
        let edit = CampaignEdit {
            name: changed(name.get_untracked(), &before.name),
            description: changed(description.get_untracked(), &before.description),
        };
        let sent = edit.clone();
        form.send(
            async move { api::edit_campaign(&before.id, &sent).await },
            move |()| {
                open.details.update(|details| {
                    let trimmed = |text: String| text.trim().to_owned();
                    if let Some(name) = edit.name {
                        details.campaign.name = trimmed(name);
                    }
                    if let Some(description) = edit.description {
                        details.campaign.description = trimmed(description);
                    }
                });
                saved.set("Saved.");
            },
        );
    };
    view! {
        <article>
            <h1>"Settings"</h1>
            <form on:submit=save>
                <Fields name description />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Save"</button>
                <p role="status">{saved}</p>
            </form>
        </article>
    }
}
