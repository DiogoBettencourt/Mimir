//! Wars: starting and joining one, and the page of a War with its campaigns, its players and its
//! invite codes.

use crate::api;
use crate::campaign::{Fields, Open};
use crate::components::{A, GoOn, Icon, Initial, Load, NEXT, Screen, Sending};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::{use_navigate, use_params_map};
use shared::{NewCampaign, NewInvite, NewWar, OpenInvite, User, WarCampaign, WarDetails};
use wasm_bindgen_futures::JsFuture;

#[component]
pub fn Join() -> impl IntoView {
    let code = RwSignal::new(String::new());
    let form = Sending::default();
    let navigate = use_navigate();
    let join = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        form.send(
            async move { api::join(&code.get_untracked()).await },
            move |joined| navigate(&format!("/wars/{}", joined.war_id), Default::default()),
        );
    };
    view! {
        <Screen title="Join a War">
            <form on:submit=join>
                <div class="field">
                    <label for="code">"Code"</label>
                    <input id="code" required bind:value=code aria-describedby="code-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
                    <p id="code-hint" class="hint">"Anyone in the War can send you one. After that, you join its campaigns without a code."</p>
                </div>
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Join"</button>
            </form>
        </Screen>
    }
}

#[component]
pub fn Create() -> impl IntoView {
    let war = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let form = Sending::default();
    let navigate = use_navigate();
    let create = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let war = NewWar {
            name: war.get_untracked(),
            campaign: NewCampaign {
                name: name.get_untracked(),
                description: description.get_untracked(),
            },
        };
        form.send(
            async move { api::create_war(&war).await },
            move |campaign| navigate(&format!("/wars/{}", campaign.war_id), Default::default()),
        );
    };
    view! {
        <Screen title="New War">
            <p class="lead">"A War is a galaxy of 400 billion star systems that nobody holds yet, and your group fights over it in campaigns. You can invite your friends right after."</p>
            <form on:submit=create>
                <NameOfWar name=war />
                <Fields label="Name of its first campaign" name description />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Start the War"</button>
            </form>
        </Screen>
    }
}

#[component]
fn NameOfWar(name: RwSignal<String>) -> impl IntoView {
    view! {
        <div class="field">
            <label for="war">"Name of the War"</label>
            <input id="war" required maxlength=NewCampaign::LONGEST_NAME bind:value=name autocomplete="off" />
        </div>
    }
}

/// Leads on from the address where a campaign had its players and codes before.
#[component]
pub fn ToWar() -> impl IntoView {
    let open = expect_context::<Open>();
    view! { <GoOn to=open.war_address() /> }
}

/// The War on the page.
#[derive(Clone, Copy)]
struct This {
    id: StoredValue<String>,
    /// Changes when the list of open codes has to load again.
    codes: RwSignal<u32>,
}

#[component]
pub fn War() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|params| params.get("war").unwrap_or_default()));
    move || {
        id.track();
        view! {
            <Load what="the War" from=move || api::war(id.get_untracked()) show=about page=true />
        }
    }
}

fn about(details: WarDetails) -> impl IntoView {
    let WarDetails {
        war,
        players,
        campaigns,
    } = details;
    let this = This {
        id: StoredValue::new(war.id),
        codes: RwSignal::new(0),
    };
    provide_context(this);
    let me = expect_context::<User>().id;
    let in_all = campaigns.iter().all(|one| one.joined.contains(&me));
    let name = RwSignal::new(war.name);
    let campaigns = campaigns.into_iter().map(|one| {
        let who = players
            .iter()
            .filter(|player| one.joined.contains(&player.id));
        let who: Vec<_> = who.map(|player| player.name.clone()).collect();
        let has_joined = one.joined.contains(&me);
        view! { <Campaign one who=who.join(", ") has_joined /> }
    });
    let campaigns = campaigns.collect_view();
    let players = players.into_iter().map(|player| {
        view! { <li><Initial name=player.name.clone() /><span class="grow">{player.name}</span></li> }
    });
    view! {
        <Screen title=name>
            <section>
                <h2>"Campaigns"</h2>
                <ul>{campaigns}</ul>
            </section>
            <section>
                <h2>"Players"</h2>
                <ul class="rows">{players.collect_view()}</ul>
            </section>
            <Invite first=in_all />
            {move || {
                this.codes.track();
                view! { <Load what="the open codes" from=move || api::invites(this.id.get_value()) show=codes /> }
            }}
            <Rename shown=name />
        </Screen>
    }
}

/// A campaign of the War. Whoever has not joined it can look at it, or join it with one press.
#[component]
fn Campaign(
    one: WarCampaign,
    /// The names of those who joined it.
    who: String,
    has_joined: bool,
) -> impl IntoView {
    let campaign = one.campaign;
    let address = StoredValue::new(format!("/campaigns/{}", campaign.id));
    let id = StoredValue::new(campaign.id);
    let form = Sending::default();
    let navigate = use_navigate();
    let join = move |_| {
        let navigate = navigate.clone();
        form.send(
            async move { api::join_campaign(&id.get_value()).await },
            move |()| navigate(&address.get_value(), Default::default()),
        );
    };
    let label = format!("Join {}", campaign.name);
    view! {
        <li>
            <div class="to-join">
                <A href=address.get_value() attr:class="row">
                    <span><b>{campaign.name}</b><small>{who}</small></span>
                    {has_joined.then(|| view! { <Icon path=NEXT /> })}
                </A>
                {(!has_joined).then(|| view! {
                    <button type="button" class="main" aria-label=label on:click=join disabled=form.busy>"Join"</button>
                })}
            </div>
            {form.problem()}
        </li>
    }
}

/// Changes the name of the War, also the one that is `shown` above.
#[component]
fn Rename(shown: RwSignal<String>) -> impl IntoView {
    let this = expect_context::<This>();
    let name = RwSignal::new(shown.get_untracked());
    let saved = RwSignal::new("");
    let form = Sending::default();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        saved.set("");
        let new = name.get_untracked().trim().to_owned();
        let sent = new.clone();
        form.send(
            async move { api::rename_war(&this.id.get_value(), sent).await },
            move |()| {
                shown.set(new);
                saved.set("Saved.");
            },
        );
    };
    view! {
        <form on:submit=save>
            <NameOfWar name />
            {form.problem()}
            <button type="submit" class="quiet" disabled=form.busy>"Save"</button>
            <p role="status">{saved}</p>
        </form>
    }
}

#[component]
fn Invite(
    /// Whether this is what the page is for, because there is no campaign to join.
    first: bool,
) -> impl IntoView {
    let this = expect_context::<This>();
    let new = RwSignal::new(None::<NewInvite>);
    let form = Sending::default();
    let create = move |_| {
        form.send(
            async move { api::create_invite(&this.id.get_value()).await },
            move |invite| {
                new.set(Some(invite));
                this.codes.update(|count| *count += 1);
            },
        );
    };
    view! {
        <section>
            <h2>"Invite a friend"</h2>
            <p class="hint">"Send them a code. They enter it when they sign in, or under \"Join with a code\". Each code is for one person and lasts 30 days. It leads into the War, where they choose which campaigns they join."</p>
            {move || new.get().map(|invite| view! { <Code code=invite.code /> })}
            {form.problem()}
            <button type="button" class=move || if first && new.with(Option::is_none) { "main" } else { "quiet" } on:click=create disabled=form.busy>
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
    let this = expect_context::<This>();
    let form = Sending::default();
    let label = format!("Cancel the code {}", invite.hint);
    let cancel = move |_| {
        let id = invite.id.clone();
        form.send(
            async move { api::cancel_invite(&this.id.get_value(), &id).await },
            move |()| this.codes.update(|count| *count += 1),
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
