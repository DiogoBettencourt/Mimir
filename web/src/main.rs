//! Mimir's interface, which runs in the browser.

mod account;
mod api;
mod board;
mod campaign;
mod campaigns;
mod chart;
mod chronicle;
mod components;
mod galaxy;
mod game;
mod games;
mod missions;
mod planets;
mod play;
mod players;
mod sheet_form;
mod sheets;
mod space;
mod stories;
mod teams;
mod terrain;

use account::{Account, SignIn};
use campaign::{Campaign, Map, Overview, Settings};
use campaigns::{Campaigns, Create, Join};
use chronicle::Chronicle;
use components::{Load, Screen};
use game::Plan;
use games::{Game, Record};
use leptos::prelude::*;
use leptos_router::components::{A, ParentRoute, Redirect, Route, Router, Routes};
use leptos_router::path;
use missions::{EditBoard, EditMission, Mission, Missions, NewMission};
use planets::{Faction, Planet, Planets};
use play::Play;
use players::Players;
use shared::User;
use sheet_form::{EditProfile, EditRule};
use sheets::{AboutSheet, OneProfile, Sheet, Sheets, Versions};
use stories::{Stories, Story, Write};
use teams::{ChooseSheet, EditOperative, EditTeam, Operative, Team, Teams};
use terrain::{EditTerrain, Terrain};

fn main() {
    console_error_panic_hook::set_once();
    // The page shows this until the app is there.
    if let Some(start) = document().get_element_by_id("start") {
        start.remove();
    }
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    view! {
        <Router>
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
            <Route path=path!("/") view=Campaigns />
            <Route path=path!("/new") view=Create />
            <Route path=path!("/join") view=Join />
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
                <Route path=path!("") view=Overview />
                <Route path=path!("map") view=Map />
                <Route path=path!("planets") view=Planets />
                <Route path=path!("planets/:planet") view=Planet />
                <Route path=path!("galaxy") view=galaxy::Overview />
                <Route path=path!("galaxy/search") view=galaxy::Search />
                <Route path=path!("galaxy/:place") view=galaxy::Spot />
                <Route path=path!("galaxy/:place/build") view=galaxy::Build />
                <Route path=path!("galaxy/:place/fight") view=galaxy::Fight />
                <Route path=path!("factions/:faction") view=Faction />
                <Route path=path!("chronicle") view=Chronicle />
                <Route path=path!("games/:game") view=Game />
                <Route path=path!("record") view=Record />
                <Route path=path!("next-game") view=Plan />
                <Route path=path!("play") view=Play />
                <Route path=path!("teams") view=Teams />
                <Route path=path!("teams/:team") view=Team />
                <Route path=path!("edit-team") view=EditTeam />
                <Route path=path!("team-sheet") view=ChooseSheet />
                <Route path=path!("operatives/:operative") view=Operative />
                <Route path=path!("edit-operative") view=EditOperative />
                <Route path=path!("stories") view=Stories />
                <Route path=path!("stories/:story") view=Story />
                <Route path=path!("write") view=Write />
                <Route path=path!("players") view=Players />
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
            <A href="/" attr:class="button main">"Go to your campaigns"</A>
        </Screen>
    }
}
