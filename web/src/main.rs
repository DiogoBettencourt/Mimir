//! Mimir's interface, which runs in the browser.

mod api;
mod campaigns;
mod components;
mod invites;
mod screens;

use campaigns::{Campaign, Create, Settings};
use components::Load;
use invites::Invites;
use leptos::prelude::*;
use leptos_router::components::{A, Redirect, Route, Router, Routes};
use leptos_router::path;
use screens::{Codex, Home, Map, NotFound, SignIn};
use shared::User;

fn main() {
    console_error_panic_hook::set_once();
    // The page shows this until the app is there.
    if let Some(start) = document().get_element_by_id("start") {
        start.remove();
    }
    leptos::mount::mount_to_body(App);
}

/// Whether someone is signed in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    /// The API has not said yet.
    Unknown,
    SignedOut,
    SignedIn,
}

#[component]
fn App() -> impl IntoView {
    let access = RwSignal::new(Access::Unknown);
    provide_context(access);
    let unknown = move || access.get() == Access::Unknown;
    let signed_in = move || access.get() == Access::SignedIn;
    view! {
        <Router>
            <a class="skip" href="#content">"Skip to content"</a>
            <header>
                <p class="name">"Mimir"</p>
                <Show when=signed_in>
                    <nav aria-label="Main">
                        <A href="/" exact=true>"Terminal"</A>
                        <A href="/map">"Map"</A>
                        <A href="/codex">"Codex"</A>
                    </nav>
                </Show>
            </header>
            <main id="content" tabindex="-1">
                <Show when=unknown>
                    <h1>"Mimir"</h1>
                </Show>
                <Load what="your account" from=api::account show=enter />
            </main>
        </Router>
    }
}

/// The app for a player with an account, and the sign-in screen at every address for others.
fn enter(user: Option<User>) -> impl IntoView {
    let access = expect_context::<RwSignal<Access>>();
    let Some(user) = user else {
        access.set(Access::SignedOut);
        return view! { <SignIn /> }.into_any();
    };
    provide_context(user);
    access.set(Access::SignedIn);
    view! {
        <Routes fallback=NotFound>
            <Route path=path!("/") view=Home />
            <Route path=path!("/map") view=Map />
            <Route path=path!("/codex") view=Codex />
            <Route path=path!("/invites") view=Invites />
            <Route path=path!("/new-campaign") view=Create />
            <Route path=path!("/campaigns/:id") view=Campaign />
            <Route path=path!("/campaigns/:id/invites") view=Invites />
            <Route path=path!("/campaigns/:id/settings") view=Settings />
            <Route path=path!("/sign-in") view=|| view! { <Redirect path="/" /> } />
        </Routes>
    }
    .into_any()
}
