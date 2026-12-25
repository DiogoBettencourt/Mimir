//! A campaign: its name and sections, and its settings.

use crate::api;
use crate::campaigns::Fields;
use crate::components::{Load, Sending, set_title};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::use_params_map;
use shared::{CampaignDetails, CampaignEdit};

/// The campaign that is open, for all its sections.
#[derive(Clone, Copy)]
pub struct Open(pub RwSignal<CampaignDetails>);

impl Open {
    pub fn id(self) -> String {
        self.0.with_untracked(|open| open.campaign.id.clone())
    }

    /// Shows a section in the browser tab.
    pub fn set_title(self, section: &str) {
        let name = self.0.with(|open| open.campaign.name.clone());
        set_title(&format!("{section} · {name}"));
    }
}

#[component]
pub fn Campaign() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|params| params.get("id").unwrap_or_default()));
    move || {
        id.track();
        view! {
            <Load what="the campaign" from=move || api::campaign(id.get_untracked()) show=open />
        }
    }
}

fn open(details: CampaignDetails) -> impl IntoView {
    let address = format!("/campaigns/{}", details.campaign.id);
    let open = RwSignal::new(details);
    provide_context(Open(open));
    view! {
        <div class="campaign">
            <h1>{move || open.with(|open| open.campaign.name.clone())}</h1>
            <nav class="sections" aria-label="Campaign">
                <A href=address.clone() exact=true>"Map"</A>
                <A href=format!("{address}/players")>"Players"</A>
                <A href=format!("{address}/settings")>"Settings"</A>
            </nav>
            <Outlet />
        </div>
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Settings"));
    let campaign = open.0.get_untracked().campaign;
    let name = RwSignal::new(campaign.name);
    let description = RwSignal::new(campaign.description);
    let saved = RwSignal::new("");
    let form = Sending::default();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        saved.set("");
        let before = open.0.get_untracked().campaign;
        // Only what the player changed, so that it does not undo what others change meanwhile.
        let changed = |now: String, before: &str| (now != before).then_some(now);
        let edit = CampaignEdit {
            name: changed(name.get_untracked(), &before.name),
            description: changed(description.get_untracked(), &before.description),
        };
        let sent = edit.clone();
        form.send(
            async move { api::edit_campaign(&before.id, &sent).await },
            move |()| {
                open.0.update(|open| {
                    let trimmed = |text: String| text.trim().to_owned();
                    if let Some(name) = edit.name {
                        open.campaign.name = trimmed(name);
                    }
                    if let Some(description) = edit.description {
                        open.campaign.description = trimmed(description);
                    }
                });
                saved.set("Saved.");
            },
        );
    };
    view! {
        <form class="screen" on:submit=save>
            <Fields name description />
            {form.problem()}
            <div class="actions">
                <button type="submit" class="main" disabled=form.busy>"Save"</button>
            </div>
            <p role="status">{saved}</p>
        </form>
    }
}
