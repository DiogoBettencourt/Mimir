use crate::api::{self, Problem};
use crate::components::{Empty, Load, Screen};
use leptos::prelude::*;
use leptos_router::components::A;
use shared::Health;

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <Screen title="Terminal">
            <Load what="the server's state" from=health show=connected />
        </Screen>
    }
}

async fn health() -> Result<Health, Problem> {
    api::get("health").await
}

fn connected(_: Health) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Server"</h2>
            <p>"Connected."</p>
        </section>
    }
}

#[component]
pub fn Map() -> impl IntoView {
    view! {
        <Screen title="Map">
            <Empty title="No systems charted" text="The star map appears here once there is a campaign." />
        </Screen>
    }
}

#[component]
pub fn Codex() -> impl IntoView {
    view! {
        <Screen title="Codex">
            <Empty title="No entries" text="Lore appears here once there is a campaign." />
        </Screen>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <Screen title="Not found">
            <Empty title="Nothing here" text="There is no screen at this address.">
                <A href="/">"Go to the terminal"</A>
            </Empty>
        </Screen>
    }
}
