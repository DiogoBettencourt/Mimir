//! The factions that kill teams fight for: their list in the settings, their pages, and adding,
//! editing and removing them.

use crate::api;
use crate::campaign::Open;
use crate::components::{A, Badge, Emblem, Menu, Missing, Remove, Sending, count, emblem_of};
use crate::games;
use crate::pictures::add_icon;
use crate::stories::StoriesAbout;
use crate::teams;
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{Battle, FactionEdit, LONGEST_LINE, LinkKind, Sign};

#[component]
pub fn Faction() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    move || {
        let id = params.with(|params| params.get("faction"));
        let Some(faction) = id.and_then(|id| open.faction(&id)) else {
            return view! { <Missing what="faction" teams=true /> }.into_any();
        };
        let title = faction.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let id = StoredValue::new(faction.id.clone());
        let is_its = move |team: &shared::Team| id.with_value(|id| id == &team.faction_id);
        let fighting = move || {
            let teams = teams::list(open, is_its);
            (!teams.is_empty()).then(|| view! { <h2>"Its kill teams"</h2><ul>{teams}</ul> })
        };
        let fought = move || {
            let teams = open.teams.get();
            let fights = |battle: &Battle| {
                let mut its = teams.iter().filter(|team| is_its(team));
                its.any(|team| battle.has_team(&team.id))
            };
            games::list(open, "Its games", fights)
        };
        let edit = open.address(&format!("/edit-faction?faction={}", faction.id));
        view! {
            <article>
                <p class="kind"><Emblem of=Some(emblem_of(faction.clone())) />"Faction"</p>
                <div class="titled">
                    <h1>{faction.name}</h1>
                    <Menu about="More about this faction"><A href=edit>"Edit this faction"</A></Menu>
                </div>
                {fighting}
                <StoriesAbout kind=LinkKind::Faction id=faction.id />
                {fought}
            </article>
        }
        .into_any()
    }
}

/// Every faction of the campaign, for its settings, and the way to add one.
#[component]
pub fn Factions() -> impl IntoView {
    let open = expect_context::<Open>();
    let rows = move || {
        let teams = open.teams.get();
        let factions = open.factions.get().into_iter().map(|faction| {
            let its = teams.iter().filter(|team| team.faction_id == faction.id);
            let about = match its.count() {
                0 => "No kill team yet".to_owned(),
                teams => count(teams, "kill team"),
            };
            let address = open.address(&format!("/factions/{}", faction.id));
            let name = faction.name.clone();
            view! {
                <li>
                    <A href=address attr:class="row">
                        <Emblem of=Some(emblem_of(faction)) />
                        <span><b>{name}</b><small>{about}</small></span>
                    </A>
                </li>
            }
        });
        factions.collect_view()
    };
    view! {
        <h2>"Factions"</h2>
        <ul>{rows}</ul>
        <div class="doit"><A href=open.address("/edit-faction") attr:class="button quiet">"Add a faction"</A></div>
    }
}

/// Colours for new factions, which are easy to tell apart.
const COLOURS: [&str; 8] = [
    "#c9a0ff", "#ffe066", "#4fd8c4", "#ff8fc7", "#f3eee6", "#ff5f50", "#58b2ff", "#83da5c",
];

/// Adds a faction, or edits the one in the address.
#[component]
pub fn EditFaction() -> impl IntoView {
    let open = expect_context::<Open>();
    let asked = use_query_map().with_untracked(|query| query.get("faction"));
    let before = match asked {
        Some(id) => match untrack(|| open.faction(&id)) {
            Some(faction) => Some(faction),
            None => return view! { <Missing what="faction" teams=true /> }.into_any(),
        },
        None => None,
    };
    let title = match before {
        Some(_) => "Edit the faction",
        None => "Add a faction",
    };
    Effect::new(move |_| open.set_title(title));
    let is_new = before.is_none();
    let id = StoredValue::new(before.as_ref().map(|faction| faction.id.clone()));
    let start = match before.clone() {
        Some(faction) => FactionEdit {
            name: faction.name,
            colour: faction.colour,
            sign: faction.sign,
            icon: faction.icon,
        },
        // The first sign and colour that no other faction has.
        None => open.factions.with_untracked(|all| {
            let sign = |sign: &Sign| !all.iter().any(|one| one.sign == *sign);
            let colour = |colour: &&str| !all.iter().any(|one| one.colour == *colour);
            FactionEdit {
                name: String::new(),
                colour: COLOURS
                    .into_iter()
                    .find(colour)
                    .unwrap_or(COLOURS[0])
                    .to_owned(),
                sign: Sign::ALL.into_iter().find(sign).unwrap_or(Sign::ALL[0]),
                icon: None,
            }
        }),
    };
    let name = RwSignal::new(start.name);
    let colour = RwSignal::new(start.colour);
    let sign = RwSignal::new(start.sign);
    // The ID of the icon, and where the browser finds it.
    let shown = before.clone().and_then(|faction| emblem_of(faction).icon);
    let icon = RwSignal::new(start.icon.zip(shown));
    let adding = Sending::default();

    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let edit = FactionEdit {
            name: name.get_untracked(),
            colour: colour.get_untracked(),
            sign: sign.get_untracked(),
            icon: icon.get_untracked().map(|(id, _)| id),
        };
        let edit = match edit.checked() {
            Ok(edit) => edit,
            Err(why) => return form.fail(why.to_owned()),
        };
        let navigate = navigate.clone();
        let done = async move {
            let saved = match id.get_value() {
                Some(id) => {
                    api::edit_faction(&open.id(), &id, &edit).await?;
                    id
                }
                None => {
                    let saved = api::add_faction(&open.id(), &edit).await?.id;
                    // If the campaign does not load now, another try must not add it twice.
                    id.try_set_value(Some(saved.clone()));
                    saved
                }
            };
            Ok((saved, open.load().await?))
        };
        form.send(done, move |(id, loaded)| {
            open.show(loaded);
            navigate(
                &open.address(&format!("/factions/{id}")),
                Default::default(),
            );
        });
    };
    let signs = Sign::ALL.map(|one| {
        view! {
            <label>
                <input type="radio" name="sign" prop:checked=move || sign.get() == one on:change=move |_| sign.set(one) />
                {move || view! { <Emblem of=Some(Badge { sign: one, colour: colour.get(), icon: None }) /> }}
                {one.label()}
            </label>
        }
    });
    view! {
        <article>
            <h1>{title}</h1>
            <form on:submit=save>
                <div class="field">
                    <label for="name">"Name"</label>
                    <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name />
                </div>
                <div class="field">
                    <label for="colour">"Colour"</label>
                    <input id="colour" type="color" bind:value=colour />
                </div>
                <fieldset class="signs" hidden=move || icon.with(Option::is_some)>
                    <legend>"Sign"</legend>
                    {signs.collect_view()}
                </fieldset>
                <Icon icon colour adding />
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || adding.busy.get()>{if is_new { "Add this faction" } else { "Save" }}</button>
            </form>
            {before.map(|faction| view! { <RemoveFaction id=faction.id /> })}
        </article>
    }
    .into_any()
}

/// Chooses a picture as the icon of a faction. Its sign shows without one.
#[component]
fn Icon(
    icon: RwSignal<Option<(String, String)>>,
    colour: RwSignal<String>,
    adding: Sending,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let input = NodeRef::<html::Input>::new();
    on_cleanup(move || {
        if let Some((_, address)) = icon.try_get_untracked().flatten() {
            let _ = web_sys::Url::revoke_object_url(&address);
        }
    });
    let choose = move |_| {
        let Some(input) = input.get_untracked() else {
            return;
        };
        let file = input.files().and_then(|files| files.get(0));
        // So that choosing the same file again counts as a choice.
        input.set_value("");
        if let Some(file) = file {
            let request = async move { add_icon(&open.id(), &file).await };
            adding.send(request, move |one| {
                icon.set(Some((one.picture.id, one.address)));
            });
        }
    };
    let preview = move || {
        icon.get().map(|(_, address)| {
            view! { <img class="emblem" alt="The icon" style:color=colour src=address /> }
        })
    };
    let word = move || match (adding.busy.get(), icon.with(Option::is_some)) {
        (true, _) => "Adding…",
        (_, true) => "Use another icon",
        _ => "Upload an icon",
    };
    view! {
        <div class="field own-icon">
            {preview}
            <div class="doit">
                <label class="button quiet" class:busy=adding.busy>
                    {word}
                    <input class="unseen" type="file" accept="image/*" disabled=adding.busy node_ref=input on:change=choose />
                </label>
                <Show when=move || icon.with(Option::is_some)>
                    <button type="button" class="quiet" on:click=move |_| icon.set(None)>"Remove icon"</button>
                </Show>
            </div>
            {adding.problem()}
        </div>
    }
}

/// Removes a faction, or says what it is still needed for. The server also knows who held a relic.
#[component]
fn RemoveFaction(id: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let id = StoredValue::new(id);
    let needed = Memo::new(move |_| {
        let has_team = open.teams.with(|teams| {
            let mut teams = teams.iter();
            teams.any(|team| id.with_value(|id| id == &team.faction_id))
        });
        let has_story = open.lore.with(|lore| {
            let mut links = lore.iter().flat_map(|entry| &entry.links);
            links.any(|one| one.kind == LinkKind::Faction && id.with_value(|id| id == &one.id))
        });
        match (has_team, has_story) {
            (true, _) => Some("You can remove this faction once no kill team fights for it."),
            (_, true) => Some("You can remove this faction once no story links to it."),
            _ if open.factions.with(Vec::len) == 1 => {
                Some("You can remove this faction once there is another one.")
            }
            _ => None,
        }
    });
    move || match needed.get() {
        Some(why) => view! { <p class="hint after">{why}</p> }.into_any(),
        None => {
            let request = move || {
                let id = id.get_value();
                Box::pin(async move { api::remove_faction(&open.id(), &id).await }) as _
            };
            view! { <Remove what="Remove this faction" to=open.address("/settings") request /> }
                .into_any()
        }
    }
}
