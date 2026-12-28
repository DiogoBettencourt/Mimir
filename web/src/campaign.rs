//! A campaign: the map, which has its own section on a phone and is next to every page otherwise, its overview, and its settings.

use crate::api::{self, Problem};
use crate::campaigns::Fields;
use crate::components::{BACK, Emblem, Icon, Load, Sending, ToAccount, set_title};
use crate::game::Next;
use crate::planets::{count, holdings};
use crate::space::{self, Space};
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::{use_location, use_params_map};
use shared::{CampaignDetails, CampaignEdit, CampaignMap, Faction, NextGame, Planet};

// Drawings of the sections: a house, a star with an orbit, a planet on its orbit, two people, and sliders.
const HOME: &str = "M4 11 12 4l8 7v9h-5v-6H9v6H4z";
const MAP: &str = "M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M18.4 4.2a1.4 1.4 0 1 0 0 2.8 1.4 1.4 0 0 0 0-2.8";
const PLANETS: &str = "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM4 16c-2 4 5 2 11-3s8-9 5-10-6 1-9 3";
const PLAYERS: &str = "M9 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7M2.5 19.5c.3-3.5 2.8-5.5 6.5-5.5s6.2 2 6.5 5.5M15.5 4.9a3.5 3.5 0 0 1 0 6.2M18 14.6c2 .8 3.2 2.5 3.5 4.9";
const SETTINGS: &str = "M3.5 7.5h9M18.5 7.5h2M15.5 4.7a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6M3.5 16.5h2M11.5 16.5h9M8.5 13.7a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6";

/// The widest screen that counts as a phone, in CSS pixels.
pub const PHONE: f64 = 760.0;

/// The campaign that is open, for everything in it.
#[derive(Clone, Copy)]
pub struct Open {
    pub details: RwSignal<CampaignDetails>,
    pub map: StoredValue<CampaignMap>,
    /// The planet whose page is open, by its place in the list.
    pub planet: Memo<Option<usize>>,
    /// The star system of that planet, or else the first one.
    pub system: Memo<Option<String>>,
    pub next_game: Memo<Option<NextGame>>,
    /// The planet that the mouse or the keyboard points at, on the map or on a page.
    pub pointed: RwSignal<Option<usize>>,
    /// Whether the screen is as narrow as a phone. The same width as in style.css.
    pub narrow: Memo<bool>,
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

    /// Shows a section in the browser tab.
    pub fn set_title(self, section: &str) {
        let name = self.details.with(|details| details.campaign.name.clone());
        set_title(&format!("{section} · {name}"));
    }

    /// The faction that holds a planet, and its place in the list.
    pub fn holder(self, planet: &Planet) -> Option<(usize, Faction)> {
        let id = planet.controller_id.as_ref()?;
        self.map.with_value(|map| {
            let mut factions = map.factions.iter().cloned().enumerate();
            factions.find(|(_, faction)| &faction.id == id)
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

async fn load(id: String) -> Result<(CampaignDetails, CampaignMap), Problem> {
    space::prepare();
    futures::try_join!(api::campaign(id.clone()), api::map(id))
}

fn open((details, map): (CampaignDetails, CampaignMap)) -> impl IntoView {
    let map = StoredValue::new(map);
    let params = use_params_map();
    let planet = Memo::new(move |_| {
        let id = params.with(|params| params.get("planet"))?;
        map.with_value(|map| map.planets.iter().position(|planet| planet.id == id))
    });
    let system = Memo::new(move |_| {
        map.with_value(|map| match planet.get() {
            Some(planet) => Some(map.planets[planet].system_id.clone()),
            None => map.systems.first().map(|system| system.id.clone()),
        })
    });
    let details = RwSignal::new(details);
    let next_game = Memo::new(move |_| details.with(|details| details.next_game.clone()));
    let width = || window().inner_width().ok().and_then(|width| width.as_f64());
    let narrow = move || width().is_some_and(|width| width <= PHONE);
    let is_narrow = RwSignal::new(narrow());
    let resized = window_event_listener(leptos::ev::resize, move |_| is_narrow.set(narrow()));
    on_cleanup(move || resized.remove());
    let narrow = Memo::new(move |_| is_narrow.get());
    let open = Open {
        details,
        map,
        planet,
        system,
        next_game,
        pointed: RwSignal::new(None),
        narrow,
    };
    provide_context(open);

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
    let shown = Memo::new(move |_| !narrow.get() || whole.get() || planet.get().is_some());
    // Once it has started, it stays, so that it is there at once the next time.
    let started = Memo::new(move |before| before == Some(&true) || shown.get());
    view! {
        <div class="app" class:whole=whole>
            <header class="top">
                <A href="/" attr:class="tool" attr:aria-label="All campaigns"><Icon path=BACK /></A>
                <A href=open.address("") exact=true attr:class="brand">
                    {move || open.details.with(|details| details.campaign.name.clone())}
                </A>
                <nav aria-label="Campaign">
                    <A href=open.address("") exact=true><Icon path=HOME />"Overview"</A>
                    <A href=open.address("/map") attr:class="phone"><Icon path=MAP />"Map"</A>
                    <A href=open.address("/planets")><Icon path=PLANETS />"Planets"</A>
                    <A href=open.address("/players")><Icon path=PLAYERS />"Players"</A>
                    <A href=open.address("/settings")><Icon path=SETTINGS />"Settings"</A>
                </nav>
                <ToAccount />
            </header>
            <section class="space" aria-label="Map" hidden=move || !shown.get()>
                <Show when=move || started.get()><Space shown /></Show>
                {move || planet.get().map(|_| view! {
                    <A href=move || open.whole_map() attr:class="all"><Icon path=BACK />"All planets"</A>
                })}
            </section>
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

/// The next game, what the campaign is about, and who holds what.
#[component]
pub fn Overview() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Overview"));
    let name = move || open.details.with(|details| details.campaign.name.clone());
    let map = open.map.get_value();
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
    let free = map
        .planets
        .iter()
        .any(|planet| planet.controller_id.is_none());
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
            <p class="kind">{format!("{} and {}", count(map.planets.len(), "planet"), count(map.factions.len(), "faction"))}</p>
            {move || open.next_game.get().is_none().then(|| view! {
                <div class="doit">
                    <A href=open.address("/next-game") attr:class="button main">"Plan the next game"</A>
                </div>
            })}
            <h2>"Who holds what"</h2>
            <ul>
                {factions}
                {free.then(|| view! {
                    <li class="row">
                        <Emblem of=None />
                        <span><b>"Nobody yet"</b><small>{holdings(&map, None)}</small></span>
                    </li>
                })}
            </ul>
            <h2>{count(players.len(), "player")}</h2>
            <p class="names-of">{players.join(", ")}</p>
            <div class="doit">
                <A href=open.address("/players") attr:class="button quiet">"Invite a friend"</A>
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
