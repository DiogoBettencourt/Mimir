//! Mimir's interface, which runs in the browser.

mod account;
mod api;
mod campaign;
mod campaigns;
mod components;
mod orbits;
mod players;
mod space;
mod star_map;

use account::{Account, SignIn};
use campaign::{Campaign, Settings};
use campaigns::{Campaigns, Create, Join};
use components::{BACK, Icon, Initial, Load, Screen};
use leptos::prelude::*;
use leptos_router::components::{A, ParentRoute, Redirect, Route, Router, Routes};
use leptos_router::hooks::use_location;
use leptos_router::path;
use players::Players;
use shared::User;
use star_map::StarMap;

fn main() {
    console_error_panic_hook::set_once();
    // The page shows this until the app is there.
    if let Some(start) = document().get_element_by_id("start") {
        start.remove();
    }
    leptos::mount::mount_to_body(App);
}

/// Who is signed in, once the API has said so.
type WhoIsIn = RwSignal<Option<Option<User>>>;

#[component]
fn App() -> impl IntoView {
    let account: WhoIsIn = RwSignal::new(None);
    provide_context(account);
    view! {
        <Router>
            <a class="skip" href="#content">"Skip to content"</a>
            {move || account.get().flatten().map(|user| view! { <Header user /> })}
            <main id="content" tabindex="-1">
                {move || account.with(Option::is_none).then(|| view! { <h1 class="wait">"Mimir"</h1> })}
                <Load what="your account" from=api::account show=enter />
            </main>
        </Router>
    }
}

/// The app for a player with an account, and the sign-in screen at every address for others.
fn enter(user: Option<User>) -> impl IntoView {
    expect_context::<WhoIsIn>().set(Some(user.clone()));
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
            <ParentRoute path=path!("/campaigns/:id") view=Campaign>
                <Route path=path!("") view=StarMap />
                <Route path=path!("players") view=Players />
                <Route path=path!("settings") view=Settings />
            </ParentRoute>
            <Route path=path!("/sign-in") view=|| view! { <Redirect path="/" /> } />
        </Routes>
    }
    .into_any()
}

#[component]
fn Header(user: User) -> impl IntoView {
    let address = use_location().pathname;
    let home = move || address.read().as_str() == "/";
    view! {
        <header>
            {move || if home() {
                view! { <span class="name">"Mimir"</span> }.into_any()
            } else {
                view! { <A href="/" attr:class="back"><Icon path=BACK />"Campaigns"</A> }.into_any()
            }}
            <A href="/account" attr:class="account" attr:aria-label="Account"><Initial name=user.name /></A>
        </header>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    view! {
        <Screen title="Not found">
            <p>"There is no screen at this address."</p>
            <A href="/" attr:class="button">"Go to your campaigns"</A>
        </Screen>
    }
}
