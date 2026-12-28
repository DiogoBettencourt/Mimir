//! The screens for starting, joining and running a campaign.

use crate::api::{self, Problem};
use crate::components::{Load, Screen};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use shared::{
    Campaign as Record, CampaignDetails, CampaignEdit, CampaignMap, Faction, NewCampaign, Planet,
};

/// The ID of the campaign in the address.
pub fn campaign_id() -> Option<String> {
    use_params_map().with_untracked(|params| params.get("id"))
}

/// The player's campaigns on the terminal, and the ways to get into one.
#[component]
pub fn Campaigns() -> impl IntoView {
    view! {
        <Load what="your campaigns" from=api::campaigns show=list />
        <Join />
    }
}

fn list(campaigns: Vec<Record>) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Campaigns"</h2>
            {if campaigns.is_empty() {
                view! { <p>"You are not in a campaign yet. Start one, or join one with a code."</p> }.into_any()
            } else {
                view! {
                    <ul class="rows">
                        {campaigns.into_iter().map(|campaign| view! {
                            <li><A href=format!("/campaigns/{}", campaign.id) attr:class="row-link">{campaign.name}</A></li>
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            <A href="/new-campaign" attr:class="button">"Start a campaign"</A>
        </section>
    }
}

#[component]
fn Join() -> impl IntoView {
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
                )
            },
        );
    };
    view! {
        <form class="panel" on:submit=join>
            <h2>"Join a campaign"</h2>
            <label for="code">"Campaign code"</label>
            <input id="code" required bind:value=code aria-describedby="code-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
            <p id="code-hint" class="hint">"Any player in the campaign can give you one."</p>
            {form.problem()}
            <button type="submit" disabled=form.busy>"Join"</button>
        </form>
    }
}

/// A form that is being sent, and what went wrong.
#[derive(Clone, Copy, Default)]
struct Sending {
    busy: RwSignal<bool>,
    problem: RwSignal<Option<String>>,
}

impl Sending {
    fn send<T: 'static>(
        self,
        request: impl Future<Output = Result<T, Problem>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        self.busy.set(true);
        self.problem.set(None);
        spawn_local(async move {
            let result = request.await;
            // Nothing happens if the player has left the screen by now.
            if self.busy.try_set(false).is_some() {
                return;
            }
            match result {
                Ok(value) => done(value),
                Err(problem) => self.problem.set(Some(problem.message())),
            }
        });
    }

    fn problem(self) -> impl IntoView {
        move || {
            let text = self.problem.get()?;
            Some(view! { <p class="wrong" role="alert">{text}</p> })
        }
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
            <form class="panel" on:submit=create>
                <p>"It starts from a ready-made map: one star system with 12 planets, and 4 factions."</p>
                <Fields name description />
                {form.problem()}
                <button type="submit" disabled=form.busy>"Start the campaign"</button>
            </form>
        </Screen>
    }
}

#[component]
fn Fields(name: RwSignal<String>, description: RwSignal<String>) -> impl IntoView {
    view! {
        <label for="name">"Name"</label>
        <input id="name" required maxlength=NewCampaign::LONGEST_NAME bind:value=name autocomplete="off" />
        <label for="description">"Description"</label>
        <textarea id="description" rows="4" maxlength=NewCampaign::LONGEST_DESCRIPTION bind:value=description aria-describedby="description-hint" />
        <p id="description-hint" class="hint">"What the campaign is about. You can leave it empty."</p>
    }
}

#[component]
pub fn Campaign() -> impl IntoView {
    let id = StoredValue::new(campaign_id().unwrap_or_default());
    view! {
        <Screen title="Campaign">
            <Load what="the campaign" from=move || api::campaign(id.get_value()) show=details />
            <Load what="the star map" from=move || api::map(id.get_value()) show=star_map />
        </Screen>
    }
}

fn details(CampaignDetails { campaign, players }: CampaignDetails) -> impl IntoView {
    let settings = format!("/campaigns/{}/settings", campaign.id);
    let invites = format!("/campaigns/{}/invites", campaign.id);
    view! {
        <section class="panel">
            <h2>{campaign.name}</h2>
            {(!campaign.description.is_empty()).then(|| view! {
                <p class="written">{campaign.description}</p>
            })}
            <A href=settings attr:class="button">"Settings"</A>
        </section>
        <section class="panel">
            <h2>"Players"</h2>
            <ul class="rows">
                {players.into_iter().map(|player| view! { <li>{player.name}</li> }).collect_view()}
            </ul>
            <A href=invites attr:class="button">"Invite to this campaign"</A>
        </section>
    }
}

/// The map as text, which also works without the 3D view.
fn star_map(map: CampaignMap) -> impl IntoView {
    let CampaignMap {
        factions,
        systems,
        planets,
        ..
    } = map;
    let system_rows = systems.into_iter().map(|system| {
        let rows = planets
            .iter()
            .filter(|planet| planet.system_id == system.id)
            .map(|planet| view! { <p class="hint">{describe(planet, &factions)}</p> })
            .collect_view();
        view! { <li><div><p>{system.name}</p>{rows}</div></li> }
    });
    let system_rows = system_rows.collect_view();
    view! {
        <section class="panel">
            <h2>"Factions"</h2>
            <ul class="rows">
                {factions.into_iter().map(|faction| view! {
                    <li class="faction">
                        <span class="colour" style:background-color=faction.colour></span>
                        {faction.name}
                    </li>
                }).collect_view()}
            </ul>
        </section>
        <section class="panel">
            <h2>"Systems"</h2>
            <ul class="rows">{system_rows}</ul>
        </section>
    }
}

fn describe(planet: &Planet, factions: &[Faction]) -> String {
    let holder = factions
        .iter()
        .find(|faction| planet.controller_id.as_ref() == Some(&faction.id));
    let kind = planet.kind.label().to_lowercase();
    match holder {
        Some(faction) => format!("{}, {kind}, held by {}", planet.name, faction.name),
        None => format!("{}, {kind}, unclaimed", planet.name),
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let id = StoredValue::new(campaign_id().unwrap_or_default());
    view! {
        <Screen title="Settings">
            <Load what="the settings" from=move || api::campaign(id.get_value()) show=settings />
        </Screen>
    }
}

fn settings(CampaignDetails { campaign, .. }: CampaignDetails) -> impl IntoView {
    let name = RwSignal::new(campaign.name.clone());
    let description = RwSignal::new(campaign.description.clone());
    let form = Sending::default();
    let navigate = use_navigate();
    let address = format!("/campaigns/{}", campaign.id);
    let back = address.clone();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let (navigate, back, id) = (navigate.clone(), back.clone(), campaign.id.clone());
        // Only what the player changed, so that it does not undo what others change meanwhile.
        let changed = |now: String, before: &str| (now != before).then_some(now);
        let edit = CampaignEdit {
            name: changed(name.get_untracked(), &campaign.name),
            description: changed(description.get_untracked(), &campaign.description),
        };
        form.send(
            async move { api::edit_campaign(&id, &edit).await },
            move |()| navigate(&back, Default::default()),
        );
    };
    view! {
        <form class="panel" on:submit=save>
            <Fields name description />
            {form.problem()}
            <button type="submit" disabled=form.busy>"Save"</button>
            <A href=address attr:class="button">"Cancel"</A>
        </form>
    }
}
