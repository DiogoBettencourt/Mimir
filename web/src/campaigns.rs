//! The player's campaigns, and the ways to get into one.

use crate::api;
use crate::components::{Icon, Load, NEXT, Screen, Sending};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use shared::{Campaign, NewCampaign};

#[component]
pub fn Campaigns() -> impl IntoView {
    view! {
        <Screen title="Campaigns" first=true>
            <Load what="your campaigns" from=api::campaigns show=list />
        </Screen>
    }
}

fn list(campaigns: Vec<Campaign>) -> impl IntoView {
    let rows = campaigns.into_iter().map(|campaign| {
        let description = (!campaign.description.is_empty())
            .then(|| view! { <small>{campaign.description}</small> });
        view! {
            <li>
                <A href=format!("/campaigns/{}", campaign.id) attr:class="row">
                    <span><b>{campaign.name}</b>{description}</span>
                    <Icon path=NEXT />
                </A>
            </li>
        }
    });
    let rows = rows.collect_view();
    view! {
        {if rows.is_empty() {
            view! {
                <p class="lead">"You are not in a campaign yet. Start one for your group, or join a friend's with the code they sent you."</p>
            }.into_any()
        } else {
            view! { <ul class="campaigns">{rows}</ul> }.into_any()
        }}
        <div class="doit">
            <A href="/new" attr:class="button main">"New campaign"</A>
            <A href="/join" attr:class="button quiet">"Join with a code"</A>
            <A href="/sheets" attr:class="button quiet">"Stats and rules"</A>
            <A href="/missions" attr:class="button quiet">"Missions and terrain"</A>
        </div>
    }
}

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
            move |joined| {
                navigate(
                    &format!("/campaigns/{}", joined.campaign_id),
                    Default::default(),
                );
            },
        );
    };
    view! {
        <Screen title="Join a campaign">
            <form on:submit=join>
                <div class="field">
                    <label for="code">"Code"</label>
                    <input id="code" required bind:value=code aria-describedby="code-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
                    <p id="code-hint" class="hint">"Anyone in the campaign can send you one."</p>
                </div>
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Join"</button>
            </form>
        </Screen>
    }
}

#[component]
pub fn Create() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let form = Sending::default();
    let navigate = use_navigate();
    let create = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let campaign = NewCampaign {
            name: name.get_untracked(),
            description: description.get_untracked(),
        };
        form.send(
            async move { api::create_campaign(&campaign).await },
            move |campaign| navigate(&format!("/campaigns/{}", campaign.id), Default::default()),
        );
    };
    view! {
        <Screen title="New campaign">
            <p class="lead">"You start in a galaxy of 400 billion star systems that nobody holds yet, and can invite your friends right after."</p>
            <form on:submit=create>
                <Fields name description />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Start the campaign"</button>
            </form>
        </Screen>
    }
}

#[component]
pub fn Fields(name: RwSignal<String>, description: RwSignal<String>) -> impl IntoView {
    view! {
        <div class="field">
            <label for="name">"Name"</label>
            <input id="name" required maxlength=NewCampaign::LONGEST_NAME bind:value=name autocomplete="off" />
        </div>
        <div class="field">
            <label for="description">"Description (optional)"</label>
            <textarea id="description" rows="4" maxlength=NewCampaign::LONGEST_DESCRIPTION bind:value=description />
        </div>
    }
}
