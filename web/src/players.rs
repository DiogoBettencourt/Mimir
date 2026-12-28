//! Who plays in a campaign, and inviting others.

use crate::api;
use crate::campaign::Open;
use crate::components::{Initial, Load, Sending};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::{NewInvite, OpenInvite};
use wasm_bindgen_futures::JsFuture;

/// Changes when the list of open codes has to load again.
#[derive(Clone, Copy)]
struct Changes(RwSignal<u32>);

#[component]
pub fn Players() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Players"));
    let changes = Changes(RwSignal::new(0));
    provide_context(changes);
    let players = open.details.get_untracked().players.into_iter().map(|player| {
        view! { <li><Initial name=player.name.clone() /><span class="grow">{player.name}</span></li> }
    });
    view! {
        <article>
            <h1>"Players"</h1>
            <ul class="rows">{players.collect_view()}</ul>
            <Invite />
            {move || {
                changes.0.track();
                view! { <Load what="the open codes" from=move || api::invites(open.id()) show=codes /> }
            }}
        </article>
    }
}

#[component]
fn Invite() -> impl IntoView {
    let open = expect_context::<Open>();
    let changes = expect_context::<Changes>();
    let new = RwSignal::new(None::<NewInvite>);
    let form = Sending::default();
    let create = move |_| {
        form.send(
            async move { api::create_invite(&open.id()).await },
            move |invite| {
                new.set(Some(invite));
                changes.0.update(|count| *count += 1);
            },
        );
    };
    view! {
        <section>
            <h2>"Invite a friend"</h2>
            <p class="hint">"Send them a code. They enter it when they sign in, or under \"Join with a code\". Each code is for one person and lasts 30 days."</p>
            {move || new.get().map(|invite| view! { <Code code=invite.code /> })}
            {form.problem()}
            <button type="button" class=move || if new.with(Option::is_none) { "main" } else { "quiet" } on:click=create disabled=form.busy>
                {move || if new.with(Option::is_some) { "Create another code" } else { "Create a code" }}
            </button>
        </section>
    }
}

/// A new code, with a button to copy it.
#[component]
fn Code(code: String) -> impl IntoView {
    let copied = RwSignal::new("");
    let text = code.clone();
    let copy = move |_| {
        let copying = window().navigator().clipboard().write_text(&text);
        spawn_local(async move {
            copied.try_set(match JsFuture::from(copying).await {
                Ok(_) => "Copied.",
                Err(_) => "Your browser did not allow that. Select the code to copy it.",
            });
        });
    };
    view! {
        <div class="new-code">
            <div role="status">
                <p class="code">{code}</p>
                <p class="hint">"Copy it now, because it is not shown again."</p>
            </div>
            <div class="doit">
                <button type="button" class="quiet" on:click=copy>"Copy"</button>
                <p role="status" class="hint">{copied}</p>
            </div>
        </div>
    }
}

fn codes(invites: Vec<OpenInvite>) -> impl IntoView {
    (!invites.is_empty()).then(|| {
        view! {
            <section>
                <h2>"Codes not used yet"</h2>
                <ul class="rows">
                    {invites.into_iter().map(|invite| view! { <Unused invite /> }).collect_view()}
                </ul>
            </section>
        }
    })
}

#[component]
fn Unused(invite: OpenInvite) -> impl IntoView {
    let open = expect_context::<Open>();
    let changes = expect_context::<Changes>();
    let form = Sending::default();
    let label = format!("Cancel the code {}", invite.hint);
    let cancel = move |_| {
        let id = invite.id.clone();
        form.send(
            async move { api::cancel_invite(&open.id(), &id).await },
            move |()| changes.0.update(|count| *count += 1),
        );
    };
    view! {
        <li>
            <div class="grow">
                <p>{format!("{}-…", invite.hint)}</p>
                <p class="hint">
                    {format!("From {}, {}", invite.created_by, time_left(invite.expires_at))}
                </p>
                {form.problem()}
            </div>
            <button type="button" class="quiet" aria-label=label on:click=cancel disabled=form.busy>"Cancel"</button>
        </li>
    }
}

fn time_left(expires_at: i64) -> String {
    let seconds = expires_at - (js_sys::Date::now() / 1000.0) as i64;
    match seconds.max(0) / (60 * 60) {
        0 => "less than an hour left".to_owned(),
        1 => "1 hour left".to_owned(),
        hours @ 2..48 => format!("{hours} hours left"),
        hours => format!("{} days left", hours / 24),
    }
}
