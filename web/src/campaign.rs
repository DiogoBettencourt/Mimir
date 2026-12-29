//! A campaign: the galaxy next to its pages, its overview, and its settings.

use crate::api::{self, Problem};
use crate::campaigns::Fields;
use crate::components::{BACK, Icon, Load, Sending, ToAccount, set_title};
use crate::galaxy::{self, Galaxy, Holders};
use crate::game::{self, NEEDED, Next, can_play};
use crate::games::{Timeline, Waiting, War};
use crate::teams;
use ::galaxy::war::Entry;
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::{use_location, use_params_map};
use shared::{
    Battle, CampaignDetails, CampaignEdit, Faction, LoreSummary, NextGame, Operative, Team, User,
};

// Drawings of the sections: a house, a galaxy, a clock, two people and an open book.
const HOME: &str = "M4 11 12 4l8 7v9h-5v-6H9v6H4z";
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

    /// A faction, and its place in the list.
    pub fn faction(self, id: &str) -> Option<(usize, Faction)> {
        self.details.with_untracked(|details| {
            let mut factions = details.factions.iter().cloned().enumerate();
            factions.find(|(_, faction)| faction.id == id)
        })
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
    let details = RwSignal::new(details);
    let lore = RwSignal::new(lore);
    let me = expect_context::<User>().id;
    let next_games = Memo::new(move |_| {
        let mut games = details.with(|details| details.next_games.clone());
        games.sort_by_key(|game| !game.has_player(&me));
        games
    });
    let battles = Memo::new(move |_| details.with(|details| details.battles.clone()));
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
        teams,
        operatives,
        narrow,
        galaxy: Galaxy::new(entries, battles),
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
    let path = use_location().pathname;
    Effect::new(move |_| {
        path.track();
        if let Some(read) = read.get_untracked() {
            read.set_scroll_top(0);
        }
    });
    // On a phone, the galaxy is only over its own pages, and over the page of a game.
    // At the table, there is nothing on the screen but the player's own team.
    let playing = Memo::new(move |_| path.get() == open.address("/play"));
    let in_galaxy = open.galaxy.shown;
    let shown = Memo::new(move |_| {
        !playing.get()
            && (!narrow.get()
                || !open.galaxy.flat.get()
                    && (in_galaxy.get() || open.galaxy.place.get().is_some()))
    });
    // Once it has started, it stays, so that it is there at once the next time.
    let started = Memo::new(move |before| before == Some(&true) || shown.get());
    view! {
        <div class="app" class:playing=playing class:deep=in_galaxy class:seeking=open.galaxy.seeking>
            <header class="top">
                <A href="/" attr:class="tool" attr:aria-label="All campaigns"><Icon path=BACK /></A>
                <A href=open.address("") exact=true attr:class="brand">
                    {move || open.details.with(|details| details.campaign.name.clone())}
                </A>
                <nav aria-label="Campaign">
                    <A href=open.address("") exact=true><Icon path=HOME />"Overview"</A>
                    <A href=open.address("/galaxy")><Icon path=GALAXY />"Galaxy"</A>
                    <A href=open.address("/chronicle")><Icon path=CHRONICLE />"Chronicle"</A>
                    <A href=open.address("/teams")><Icon path=TEAMS />"Teams"</A>
                    <A href=open.address("/stories")><Icon path=STORIES />"Stories"</A>
                    <A href=open.address("/players") attr:class="wide">"Players"</A>
                    <A href=open.address("/settings") attr:class="wide">"Settings"</A>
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

/// The next games, the last ones, what the campaign is about, and who holds what.
#[component]
pub fn Overview() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Overview"));
    let name = move || open.details.with(|details| details.campaign.name.clone());
    let playable = Memo::new(move |_| can_play(open));
    let me = expect_context::<User>().id;
    let has_team = Memo::new(move |_| {
        open.teams
            .with(|teams| teams.iter().any(|team| team.owner_id == me))
    });
    view! {
        <article>
            {move || match open.next_games.get().into_iter().next() {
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
            {move || (open.next_games.with(Vec::is_empty) && playable.get()).then(|| view! {
                <div class="doit">
                    <A href=open.address("/next-game") attr:class="button main">"Plan the next game"</A>
                    <A href=open.address("/record") attr:class="button quiet">"Record a game"</A>
                </div>
            })}
            // The first step of a new campaign.
            {move || (!playable.get()).then(|| view! {
                <p class="hint">{NEEDED}</p>
                <div class="doit">{match has_team.get() {
                    true => view! { <A href=open.address("/players") attr:class="button main">"Invite a friend"</A> },
                    false => view! { <A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A> },
                }}</div>
            })}
            {move || {
                let games = open.next_games.get();
                let rows: Vec<_> = games.iter().skip(1).map(|one| game::row(open, one)).collect();
                (!rows.is_empty()).then(|| view! { <h2>"More next games"</h2><ul>{rows}</ul> })
            }}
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
            <Holders />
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
