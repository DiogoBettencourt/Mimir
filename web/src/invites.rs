//! The screen where players invite others.

use crate::api::{self, Problem};
use crate::campaigns::campaign_id;
use crate::components::{Load, Screen};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::{NewInvite, OpenInvite};
use wasm_bindgen_futures::JsFuture;

/// What the parts of the screen share.
#[derive(Clone, Copy)]
struct Changes {
    /// Changes when the list of open codes has to load again.
    count: RwSignal<u32>,
    /// The campaign that the codes lead into, if any.
    campaign: StoredValue<Option<String>>,
}

#[component]
pub fn Invites() -> impl IntoView {
    let changes = Changes {
        count: RwSignal::new(0),
        campaign: StoredValue::new(campaign_id()),
    };
    let load = move || api::invites(changes.campaign.get_value());
    provide_context(changes);
    view! {
        <Screen title="Invites">
            <Create />
            {move || {
                changes.count.track();
                view! { <Load what="the open codes" from=load show=open /> }
            }}
        </Screen>
    }
}

#[component]
fn Create() -> impl IntoView {
    let changes = expect_context::<Changes>();
    let campaign = changes.campaign.get_value();
    let text = match campaign {
        Some(_) => {
            "A code lets one person join this campaign, and creates an account if they have none. It works once, for 30 days."
        }
        None => {
            "A code lets one person create an account. It works once, for 30 days. To bring someone into a campaign, create the code on the campaign's screen instead."
        }
    };
    let result = RwSignal::new(None::<Result<NewInvite, Problem>>);
    let busy = RwSignal::new(false);
    let create = move |_| {
        busy.set(true);
        let campaign = campaign.clone();
        spawn_local(async move {
            let created = api::create_invite(campaign.as_deref()).await;
            if created.is_ok() {
                changes.count.try_update(|count| *count += 1);
            }
            result.try_set(Some(created));
            busy.try_set(false);
        });
    };
    view! {
        <section class="panel">
            <h2>"Invite a player"</h2>
            <p>{text}</p>
            {move || result.get().map(|result| match result {
                Ok(invite) => view! { <Code code=invite.code /> }.into_any(),
                Err(problem) => view! {
                    <p class="wrong" role="alert">{problem.message()}</p>
                }.into_any(),
            })}
            <button type="button" on:click=create disabled=busy>"Create a code"</button>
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
        <div role="status" class="new-code">
            <p class="code">{code}</p>
            <p>"Send it to them now. It is not shown again."</p>
        </div>
        <button type="button" on:click=copy>"Copy the code"</button>
        <p role="status" class="hint">{copied}</p>
    }
}

fn open(invites: Vec<OpenInvite>) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Open codes"</h2>
            {if invites.is_empty() {
                view! { <p class="hint">"There are none."</p> }.into_any()
            } else {
                view! {
                    <ul class="rows">
                        {invites.into_iter().map(|invite| view! { <Open invite /> }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn Open(invite: OpenInvite) -> impl IntoView {
    let changes = expect_context::<Changes>();
    let problem = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let label = format!("Cancel the code {}", invite.hint);
    let cancel = move |_| {
        busy.set(true);
        let id = invite.id.clone();
        let campaign = changes.campaign.get_value();
        spawn_local(async move {
            match api::cancel_invite(campaign.as_deref(), &id).await {
                Ok(()) => {
                    changes.count.try_update(|count| *count += 1);
                }
                Err(error) => {
                    problem.try_set(Some(error.message()));
                    busy.try_set(false);
                }
            }
        });
    };
    view! {
        <li>
            <div>
                <p>{format!("{}-…", invite.hint)}</p>
                <p class="hint">
                    {format!("By {}, {}", invite.created_by, time_left(invite.expires_at))}
                </p>
                {move || problem.get().map(|text| view! { <p class="wrong" role="alert">{text}</p> })}
            </div>
            <button type="button" aria-label=label on:click=cancel disabled=busy>"Cancel"</button>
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
