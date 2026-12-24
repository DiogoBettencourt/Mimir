//! Mimir's interface, which runs in the browser.

mod api;
mod components;
mod screens;

use leptos::prelude::*;
use leptos_router::components::{A, Route, Router, Routes};
use leptos_router::path;
use screens::{Codex, Home, Map, NotFound};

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
            <header>
                <p class="name">"Mimir"</p>
                <nav aria-label="Main">
                    <A href="/" exact=true>"Terminal"</A>
                    <A href="/map">"Map"</A>
                    <A href="/codex">"Codex"</A>
                </nav>
            </header>
            <main id="content" tabindex="-1">
                <Routes fallback=NotFound>
                    <Route path=path!("/") view=Home />
                    <Route path=path!("/map") view=Map />
                    <Route path=path!("/codex") view=Codex />
                </Routes>
            </main>
        </Router>
    }
}
