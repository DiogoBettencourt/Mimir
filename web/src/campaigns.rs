//! The player's campaigns, and the ways to get into one.

use crate::api;
use crate::components::{Load, Screen, Sending};
use crate::star_map::look;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use shared::{Campaign, NewCampaign, PlanetKind};

#[component]
pub fn Campaigns() -> impl IntoView {
    view! {
        <Screen title="Campaigns">
            <Load what="your campaigns" from=api::campaigns show=list />
        </Screen>
    }
}

fn list(campaigns: Vec<Campaign>) -> impl IntoView {
    let rows = campaigns.into_iter().map(|campaign| {
        let description = (!campaign.description.is_empty())
            .then(|| view! { <span class="hint">{campaign.description}</span> });
        view! {
            <li>
                <A href=format!("/campaigns/{}", campaign.id)>
                    <span class=format!("cover {}", cover(&campaign.id))></span>
                    <span class="words"><strong>{campaign.name}</strong>{description}</span>
                </A>
            </li>
        }
    });
    let rows = rows.collect_view();
    view! {
        {if rows.is_empty() {
            view! {
                <div class="empty">
                    <span class="cover ice"></span>
                    <p class="lead">"You are not in a campaign yet. Start one for your group, or join a friend's with the code they sent you."</p>
                </div>
            }.into_any()
        } else {
            view! { <ul class="campaigns">{rows}</ul> }.into_any()
        }}
        <div class="actions choices">
            <A href="/new" attr:class="button main">"New campaign"</A>
            <A href="/join" attr:class="button">"Join with a code"</A>
        </div>
    }
}

/// Always the same planet for the same campaign.
fn cover(id: &str) -> &'static str {
    let number = id.bytes().fold(7_u32, |number, byte| {
        (number ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    look(PlanetKind::ALL[(number >> 8) as usize % PlanetKind::ALL.len()])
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
            <p class="lead">"You start with a ready-made map of 9 systems and 4 factions, and can invite your friends right after."</p>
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
