//! The ways to get into a campaign: starting and joining one.

use crate::api;
use crate::components::{Screen, Sending};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use shared::NewCampaign;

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
