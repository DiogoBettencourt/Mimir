//! Mimir's interface, which runs in the browser.

mod account;
mod api;
mod board;
mod campaign;
mod chronicle;
mod components;
mod factions;
mod front;
mod galaxy;
mod game;
mod games;
mod map3d;
mod missions;
mod page;
mod pictures;
mod sheet_form;
mod sheets;
mod stories;
mod teams;
mod terrain;
mod wars;

use account::{Account, SignIn};
use campaign::{Campaign, Settings};
use chronicle::{Chronicle, Games, Stories, ToStories};
use components::{A, Load, Screen};
use factions::{EditFaction, Faction};
use front::Wars;
use game::Plan;
use games::{Game, Record};
use leptos::prelude::*;
use leptos_router::components::{ParentRoute, Redirect, Route, Router, Routes};
use leptos_router::path;
use missions::{EditBoard, EditMission, Mission, Missions, NewMission, PlayedMission};
use shared::User;
use sheet_form::{EditProfile, EditRule};
use sheets::{AboutSheet, OneProfile, Sheet, Sheets, Versions};
use stories::{Story, Write};
use teams::{ChooseSheet, EditOperative, EditTeam, Operative, Team, TeamHistory, TeamRules, Teams};
use terrain::{EditTerrain, Terrain};
use wars::{Create, Join, ToWar, War};

/// The folder that the app is in, such as `/mimir`, if it has no address of its own. Set when it is
/// built, for the [prototype](../prototype/README.md).
const BASE: &str = match option_env!("MIMIR_BASE") {
    Some(base) => base,
    None => "",
};

fn main() {
    console_error_panic_hook::set_once();
    // The first page stays as it was on the last visit until the app has the new one.
    let path = window().location().pathname().unwrap_or_default();
    if path.strip_prefix(BASE) != Some("/") {
        page::take_over();
    }
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    view! {
        <Router base=BASE>
            <a class="skip" href="#content">"Skip to content"</a>
            <Load what="your account" from=api::account show=enter page=true />
        </Router>
    }
}

/// The app for a player with an account, and the sign-in screen at every address for others.
fn enter(user: Option<User>) -> impl IntoView {
    let Some(user) = user else {
        return view! { <SignIn /> }.into_any();
    };
    provide_context(user);
    view! {
        <Routes fallback=NotFound>
            <Route path=path!("/") view=Wars />
            <Route path=path!("/new") view=Create />
            <Route path=path!("/join") view=Join />
            <Route path=path!("/wars/:war") view=War />
            <Route path=path!("/account") view=Account />
            <Route path=path!("/sheets") view=Sheets />
            <Route path=path!("/terrain") view=Terrain />
            <Route path=path!("/terrain/edit") view=EditTerrain />
            <Route path=path!("/missions") view=Missions />
            <Route path=path!("/missions/new") view=NewMission />
            <Route path=path!("/missions/:mission") view=Mission />
            <Route path=path!("/missions/:mission/board") view=EditBoard />
            <Route path=path!("/missions/:mission/edit") view=EditMission />
            <ParentRoute path=path!("/sheets/:sheet") view=AboutSheet>
                <Route path=path!("") view=Sheet />
                <Route path=path!("operatives/:operative") view=OneProfile />
                <Route path=path!("edit-operative") view=EditProfile />
                <Route path=path!("edit-rule") view=EditRule />
                <Route path=path!("versions") view=Versions />
            </ParentRoute>
            <ParentRoute path=path!("/campaigns/:id") view=Campaign>
                <Route path=path!("") view=galaxy::Home />
                <Route path=path!("galaxy") view=galaxy::ToHome />
                <Route path=path!("galaxy/search") view=galaxy::Search />
                <Route path=path!("galaxy/replay") view=galaxy::Replay />
                <Route path=path!("galaxy/settings") view=galaxy::Settings />
                <Route path=path!("galaxy/:place") view=galaxy::Spot />
                <Route path=path!("galaxy/:place/build") view=galaxy::Build />
                <Route path=path!("factions/:faction") view=Faction />
                <Route path=path!("edit-faction") view=EditFaction />
                <Route path=path!("chronicle") view=Chronicle />
                <Route path=path!("chronicle/games") view=Games />
                <Route path=path!("chronicle/stories") view=Stories />
                <Route path=path!("games/:game") view=Game />
                <Route path=path!("games/:game/mission") view=PlayedMission />
                <Route path=path!("record") view=Record />
                <Route path=path!("next-game") view=Plan />
                <Route path=path!("teams") view=Teams />
                <Route path=path!("teams/:team") view=Team />
                <Route path=path!("teams/:team/rules") view=TeamRules />
                <Route path=path!("teams/:team/history") view=TeamHistory />
                <Route path=path!("edit-team") view=EditTeam />
                <Route path=path!("team-sheet") view=ChooseSheet />
                <Route path=path!("operatives/:operative") view=Operative />
                <Route path=path!("edit-operative") view=EditOperative />
                <Route path=path!("stories") view=ToStories />
                <Route path=path!("stories/:story") view=Story />
                <Route path=path!("write") view=Write />
                <Route path=path!("players") view=ToWar />
                <Route path=path!("settings") view=Settings />
            </ParentRoute>
            <Route path=path!("/sign-in") view=|| view! { <Redirect path="/" /> } />
        </Routes>
    }
    .into_any()
}

#[component]
fn NotFound() -> impl IntoView {
    view! {
        <Screen title="Not found">
            <p class="lead">"There is no screen at this address."</p>
            <A href="/" attr:class="button main">"Go to your Wars"</A>
        </Screen>
    }
}
