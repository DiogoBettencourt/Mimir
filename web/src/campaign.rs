//! A campaign: the galaxy next to its pages, its navigation, and its settings.

use crate::BASE;
use crate::api::{self, Problem};
use crate::campaigns::Fields;
use crate::components::{
    A, Badge, Icon, Load, Menu, Sending, ToAccount, emblem_of, set_title, use_path,
};
use crate::factions::Factions;
use crate::galaxy::{self, Galaxy};
use crate::games::Timeline;
use ::galaxy::war::Entry;
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_params_map;
use shared::{
    Battle, CampaignDetails, CampaignEdit, Faction, LoreSummary, NextGame, Operative, Team, User,
};

// Drawings of the sections: a galaxy, a clock and two people. The open book is for stories.
const CHRONICLE: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 7.5V12l3 2";
const GALAXY: &str = "M12 10.2a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6M8.5 14.5C5.5 11 8 6 13 6c4.5 0 8 3 8 7M15.5 9.5C18.5 13 16 18 11 18c-4.5 0-8-3-8-7";
const TEAMS: &str = "M9 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7M2.5 19.5c.3-3.5 2.8-5.5 6.5-5.5s6.2 2 6.5 5.5M15.5 4.9a3.5 3.5 0 0 1 0 6.2M18 14.6c2 .8 3.2 2.5 3.5 4.9";
pub const STORIES: &str =
    "M12 7c-2-1.6-4.7-2-8-2v13c3.3 0 6 .4 8 2 2-1.6 4.7-2 8-2V5c-3.3 0-6 .4-8 2ZM12 7v13";

/// The widest screen that counts as a phone, in CSS pixels.
pub const PHONE: f64 = 760.0;

/// What a campaign needs before it can open.
type Loaded = (CampaignDetails, Vec<LoreSummary>, Vec<Entry>);

/// The campaign that is open, for everything in it.
#[derive(Clone, Copy)]
pub struct Open {
    pub details: RwSignal<CampaignDetails>,
    /// The stories that the player may read, the latest first, without the whole texts.
    pub lore: RwSignal<Vec<LoreSummary>>,
    /// Those of the player come first.
    pub next_games: Memo<Vec<NextGame>>,
    /// Every reported game, the latest first.
    pub battles: Memo<Vec<Battle>>,
    pub factions: Memo<Vec<Faction>>,
    pub teams: Memo<Vec<Team>>,
    pub operatives: Memo<Vec<Operative>>,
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

    /// Asks the server for how the campaign is now.
    pub async fn load(self) -> Result<Loaded, Problem> {
        let id = self.id();
        futures::try_join!(
            api::campaign(id.clone()),
            api::lore(id.clone()),
            galaxy::load(id)
        )
    }

    /// Shows the campaign as it was loaded.
    pub fn show(self, (details, lore, entries): Loaded) {
        // What did not change is not drawn again.
        if self.details.with_untracked(|before| before != &details) {
            self.details.set(details);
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

    pub fn faction(self, id: &str) -> Option<Faction> {
        self.factions
            .with(|factions| factions.iter().find(|one| one.id == id).cloned())
    }

    /// What [`Emblem`](crate::components::Emblem) shows for a faction.
    pub fn emblem(self, faction: Faction) -> Badge {
        emblem_of(&self.id(), faction)
    }

    pub fn team(self, id: &str) -> Option<Team> {
        self.teams
            .with(|teams| teams.iter().find(|team| team.id == id).cloned())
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
    futures::try_join!(
        api::campaign(id.clone()),
        api::lore(id.clone()),
        galaxy::load(id)
    )
}

fn open((details, lore, entries): Loaded) -> impl IntoView {
    let id = details.campaign.id.clone();
    let details = RwSignal::new(details);
    let lore = RwSignal::new(lore);
    let me = expect_context::<User>().id;
    let next_games = Memo::new(move |_| {
        let mut games = details.with(|details| details.next_games.clone());
        games.sort_by_key(|game| !game.has_player(&me));
        games
    });
    let battles = Memo::new(move |_| details.with(|details| details.battles.clone()));
    let factions = Memo::new(move |_| details.with(|details| details.factions.clone()));
    let teams = Memo::new(move |_| details.with(|details| details.teams.clone()));
    let operatives = Memo::new(move |_| details.with(|details| details.operatives.clone()));
    let width = || window().inner_width().ok().and_then(|width| width.as_f64());
    let narrow = move || width().is_some_and(|width| width <= PHONE);
    let is_narrow = RwSignal::new(narrow());
    let resized = window_event_listener(leptos::ev::resize, move |_| is_narrow.set(narrow()));
    on_cleanup(move || resized.remove());
    let narrow = Memo::new(move |_| is_narrow.get());
    let open = Open {
        details,
        lore,
        next_games,
        battles,
        factions,
        teams,
        operatives,
        narrow,
        galaxy: Galaxy::new(id, entries, battles),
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

    // Next to the galaxy, the page scrolls on its own, and the browser does not reset that.
    let read = NodeRef::<html::Main>::new();
    let path = use_path();
    Effect::new(move |_| {
        path.track();
        if let Some(read) = read.get_untracked() {
            read.set_scroll_top(0);
        }
    });
    // On a phone, the galaxy is only over its own pages, and over the page of a game.
    let in_galaxy = open.galaxy.shown;
    // The mission of a game has a board of its own to show.
    let has_board = move || path.with(|path| path.ends_with("/mission"));
    let shown = Memo::new(move |_| {
        !narrow.get()
            || !open.galaxy.flat.get()
                && (in_galaxy.get() || open.galaxy.place.get().is_some() && !has_board())
    });
    // Once it has started, it stays, so that it is there at once the next time.
    let started = Memo::new(move |before| before == Some(&true) || shown.get());
    // A game or a story is part of the chronicle.
    let in_chronicle = move || {
        path.with(|path| {
            let part = path.split('/').nth(3).unwrap_or_default();
            ["chronicle", "games", "stories", "write"].contains(&part)
        })
    };
    view! {
        <div class="app" class:deep=in_galaxy class:home=open.galaxy.at_home class:seeking=open.galaxy.seeking class:replaying=open.galaxy.replaying>
            <header class="top">
                <Menu name=Signal::derive(move || open.details.with(|details| details.campaign.name.clone()))>
                    <A href=open.address("/players")>"Players and invites"</A>
                    <A href=format!("/missions?campaign={}", open.id())>"Missions and terrain"</A>
                    <A href=format!("/sheets?campaign={}", open.id())>"Stats and rules"</A>
                    <A href=open.address("/galaxy/settings")>"Galaxy settings"<small>"Zones, setting, warp travel"</small></A>
                    <A href=open.address("/settings")>"Campaign settings"<small>"Name, description, factions"</small></A>
                    <A href="/">"All campaigns"</A>
                </Menu>
                <nav aria-label="Campaign">
                    // Its own pages belong to it too, and the router only knows the address of the first one.
                    <a href=format!("{BASE}{}", open.address("")) aria-current=move || in_galaxy.get().then_some("page")><Icon path=GALAXY />"Galaxy"</a>
                    <a href=format!("{BASE}{}", open.address("/chronicle")) aria-current=move || in_chronicle().then_some("page")><Icon path=CHRONICLE />"Chronicle"</a>
                    <A href=open.address("/teams")><Icon path=TEAMS />"Teams"</A>
                </nav>
                <ToAccount />
            </header>
            <section class="space" aria-label="Galaxy" hidden=move || !shown.get()>
                <Show when=move || started.get()><galaxy::Sky shown /></Show>
            </section>
            <Timeline />
            <main id="content" class="read" tabindex="-1" node_ref=read><Outlet /></main>
        </div>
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
            <Factions />
        </article>
    }
}
