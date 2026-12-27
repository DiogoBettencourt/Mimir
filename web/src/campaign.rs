//! A campaign: its name and sections, and its settings.

use crate::api;
use crate::campaigns::Fields;
use crate::components::{Icon, Load, Sending, set_title};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::use_params_map;
use shared::{CampaignDetails, CampaignEdit};

// Drawings of the sections: a planet on its orbit, two people, and sliders.
const MAP: &str = "M12 7.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9M7.7 13.6C4.4 15.9 2.3 18 2.9 19c.9 1.5 5.7-.4 10.7-3.3s8.9-6.2 8-7.7c-.5-.9-3-.4-6.3.8";
const PLAYERS: &str = "M9 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7M2.5 19.5c.3-3.5 2.8-5.5 6.5-5.5s6.2 2 6.5 5.5M15.5 4.9a3.5 3.5 0 0 1 0 6.2M18 14.6c2 .8 3.2 2.5 3.5 4.9";
const SETTINGS: &str = "M3.5 7.5h9M18.5 7.5h2M15.5 4.7a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6M3.5 16.5h2M11.5 16.5h9M8.5 13.7a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6";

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
                <A href=address.clone() exact=true><Icon path=MAP />"Map"</A>
                <A href=format!("{address}/players")><Icon path=PLAYERS />"Players"</A>
                <A href=format!("{address}/settings")><Icon path=SETTINGS />"Settings"</A>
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
