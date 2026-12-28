//! The kill teams of a campaign and their operatives: their pages, and adding and editing them.

use crate::api;
use crate::campaign::Open;
use crate::components::{Emblem, Load, Sending};
use crate::games;
use crate::planets::{self, Missing, count};
use crate::sheets;
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{
    Battle, Deeds, LONGEST_LINE, LONGEST_STORY, Operative as Person, OperativeEdit, RuleKind,
    SheetContent, SheetDetails, SheetSummary, TeamEdit, User,
};

/// Who leads a team and for whom it fights, such as `Lamp keepers, led by Bram for Lantern Host`.
fn about(open: Open, team: &shared::Team) -> String {
    let faction = open.faction(&team.faction_id).map(|(_, one)| one.name);
    let led = format!(
        "ed by {} for {}",
        open.player(&team.owner_id),
        faction.unwrap_or_default()
    );
    match team.kind.is_empty() {
        true => format!("L{led}"),
        false => format!("{}, l{led}", team.kind),
    }
}

/// The emblem of the faction that a team fights for.
fn emblem(open: Open, team: &shared::Team) -> Option<(usize, String)> {
    let (index, faction) = open.faction(&team.faction_id)?;
    Some((index, faction.colour))
}

/// The kill teams that `which` picks, one in each row.
pub fn list(open: Open, which: impl Fn(&shared::Team) -> bool) -> Vec<AnyView> {
    let teams = open.teams.get();
    let teams = teams.iter().filter(|team| which(team));
    let rows = teams.map(|team| {
        let address = open.address(&format!("/teams/{}", team.id));
        let (emblem, name, about) = (emblem(open, team), team.name.clone(), about(open, team));
        view! {
            <li>
                <A href=address attr:class="row">
                    <Emblem of=emblem />
                    <span><b>{name}</b><small>{about}</small></span>
                </A>
            </li>
        }
        .into_any()
    });
    rows.collect()
}

#[component]
pub fn Teams() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Teams"));
    view! {
        <article>
            <h1>"Kill teams"</h1>
            {move || open.teams.with(Vec::is_empty).then(|| view! {
                <p class="lead">"Nobody has added a kill team yet. Start with yours."</p>
            })}
            <ul>{move || list(open, |_| true)}</ul>
            <div class="doit">
                <A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A>
                <A href=open.address("/players") attr:class="button quiet">"Players and invitations"</A>
            </div>
            {move || fallen(open, |_| true, true)}
        </article>
    }
}

/// What a page about a team or an operative says about it, and what is known about it otherwise.
fn story(text: &str) -> Option<AnyView> {
    let text = text.to_owned();
    (!text.is_empty()).then(|| view! { <p class="story written">{text}</p> }.into_any())
}

/// An operative in a list, with what they did so far.
fn person(open: Open, one: &Person, battles: &[Battle]) -> impl IntoView + use<> {
    let deeds = Deeds::of(&one.id, battles);
    let games = match deeds.games.len() {
        0 => None,
        games => Some(format!(
            "{}, {}",
            count(games, "game"),
            count(deeds.kills as usize, "kill")
        )),
    };
    let role = Some(one.role.clone()).filter(|role| !role.is_empty());
    let role: Vec<_> = role.into_iter().chain(games).collect();
    let address = open.address(&format!("/operatives/{}", one.id));
    let (name, role) = (full_name(one), role.join(", "));
    view! {
        <li>
            <A href=address attr:class="row">
                <span><b>{name}</b><small>{role}</small></span>
            </A>
        </li>
    }
}

/// The fallen that `which` picks, with where they fell, or nothing if there are none.
fn fallen(open: Open, which: impl Fn(&Person) -> bool, with_team: bool) -> Option<AnyView> {
    let battles = open.battles.get();
    let operatives = open.operatives.get();
    let rows = operatives.iter().filter(|one| which(one)).filter_map(|one| {
        let battle = Deeds::of(&one.id, &battles).fell?;
        let end = fell(open, battle);
        let about = match open.team(&one.team_id).filter(|_| with_team) {
            Some(team) => format!("{}. {end}", team.name),
            None => end,
        };
        let address = open.address(&format!("/operatives/{}", one.id));
        let name = full_name(one);
        Some(view! {
            <li>
                <A href=address attr:class="row"><span><b>{name}</b><small>{about}</small></span></A>
            </li>
        })
    });
    let rows: Vec<_> = rows.collect();
    (!rows.is_empty()).then(|| view! { <h2>"In memory"</h2><ul>{rows}</ul> }.into_any())
}

/// Where and when someone fell, such as `Fell at Hoarfall, 28 December 2026`.
fn fell(open: Open, battle: &Battle) -> String {
    let planet = open.planet_name(&battle.planet_id);
    format!("Fell at {planet}, {}", games::day(battle.reported_at))
}

/// The name of an operative with the nickname, such as `Vesna “Wick”`.
pub fn full_name(one: &Person) -> String {
    match one.nickname.is_empty() {
        true => one.name.clone(),
        false => format!("{} “{}”", one.name, one.nickname),
    }
}

#[component]
pub fn Team() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let params = use_params_map();
    let team = Memo::new(move |_| open.team(&params.with(|params| params.get("team"))?));
    move || {
        let Some(team) = team.get() else {
            return view! { <Missing what="kill team" teams=true /> }.into_any();
        };
        let title = team.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let id = StoredValue::new(team.id.clone());
        let people = move || {
            let people = open.operatives.get().into_iter();
            people.filter(move |one| id.with_value(|id| id == &one.team_id))
        };
        let plays = move |battle: &Battle| {
            let teams = [&battle.team_a_id, &battle.team_b_id];
            id.with_value(|id| teams.into_iter().any(|team| team.as_ref() == Some(id)))
        };
        // While it has games, it stays.
        let used = move || {
            let next = open.next_game.get();
            let next = next
                .iter()
                .flat_map(|game| [&game.team_a_id, &game.team_b_id]);
            let next = next.flatten().any(|team| id.with_value(|id| id == team));
            next || people().next().is_some() || open.battles.with(|all| all.iter().any(plays))
        };
        let score = move || {
            open.battles.with(|all| {
                let games = all.iter().filter(|one| one.is_confirmed() && plays(one));
                let (mut games, mut won) = (games.peekable(), 0);
                games.peek()?;
                let mut played = 0;
                for game in games {
                    played += 1;
                    won += usize::from(id.with_value(|id| game.winning_team() == Some(id)));
                }
                Some(format!("{won} of {played}"))
            })
        };
        let held = move || {
            let map = open.map.get();
            let held = map.planets.iter();
            let held =
                held.filter(|one| id.with_value(|id| one.holding_team_id.as_ref() == Some(id)));
            let rows: Vec<_> = held.map(|planet| planets::row(open, planet)).collect();
            (!rows.is_empty()).then(|| {
                view! { <h2>{format!("Holds {}", count(rows.len(), "planet"))}</h2><ul>{rows}</ul> }
            })
        };
        let faction = open.address(&format!("/factions/{}", team.faction_id));
        let faction_name = open.faction(&team.faction_id).map(|(_, one)| one.name);
        view! {
            <article>
                <p class="kind"><Emblem of=emblem(open, &team) />"Kill team"</p>
                <h1>{team.name.clone()}</h1>
                {story(&team.story)}
                <dl class="facts">
                    <div><dt>"Fights for"</dt><dd><A href=faction>{faction_name}</A></dd></div>
                    <div><dt>"Led by"</dt><dd>{open.player(&team.owner_id)}</dd></div>
                    {(!team.kind.is_empty()).then(|| view! { <div><dt>"On the tabletop"</dt><dd>{team.kind.clone()}</dd></div> })}
                    {move || score().map(|score| view! { <div><dt>"Games won"</dt><dd>{score}</dd></div> })}
                </dl>
                <div class="doit">
                    {team.ktdash.clone().map(|address| view! {
                        <a href=address target="_blank" rel="noopener noreferrer" class="button quiet">"Roster in KTDash"</a>
                    })}
                    {(team.owner_id == me && team.sheet_id.is_some()).then(|| view! {
                        <A href=open.address(&format!("/play?team={}", team.id)) attr:class="button main">"Play with this team"</A>
                    })}
                    <A href=open.address(&format!("/edit-team?team={}", team.id)) attr:class="button quiet">"Edit this team"</A>
                </div>
                {held}
                {move || games::list(open, "Its games", plays)}
                <h2>"Operatives"</h2>
                <ul>{move || {
                    let battles = open.battles.get();
                    let living = people().filter(|one| Deeds::of(&one.id, &battles).fell.is_none());
                    living.map(|one| person(open, &one, &battles)).collect_view()
                }}</ul>
                <details open=untrack(|| people().next().is_none())>
                    <summary>"Add operatives"</summary>
                    <Recruit team=team.id.clone() sheet=team.sheet_id.clone() />
                </details>
                {match team.sheet_id.clone() {
                    Some(sheet) => view! { <TeamRules team=team.id.clone() sheet /> }.into_any(),
                    None => view! {
                        <h2>"Stats and rules"</h2>
                        <p class="hint">"Have the wounds, weapons, abilities, ploys and equipment of this team at hand here. You fill them in once, for every campaign."</p>
                        <div class="doit"><A href=choose_address(open, &team.id) attr:class="button quiet">"Add stats and rules"</A></div>
                    }.into_any(),
                }}
                {move || fallen(open, |one| id.with_value(|id| id == &one.team_id), false)}
                {move || (!used()).then(|| view! { <RemoveTeam id=id.get_value() /> })}
            </article>
        }
        .into_any()
    }
}

fn choose_address(open: Open, team: &str) -> String {
    open.address(&format!("/team-sheet?team={team}"))
}

/// The ploys and equipment of a team, and the way to the sheet that they come from.
#[component]
fn TeamRules(team: String, sheet: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let sheet = StoredValue::new(sheet);
    let show = |details: SheetDetails| {
        let content = &details.sheet.content;
        let kinds = RuleKind::ALL.into_iter().filter(|kind| kind.is_of_team());
        let rules: Vec<_> = kinds
            .filter_map(|kind| sheets::rules(content, kind))
            .collect();
        let about = format!(
            "From the sheet {}, by {}.",
            details.sheet.name, details.owner.name
        );
        let address = format!("/sheets/{}", details.sheet.id);
        view! {
            {rules}
            <h2>"Stats and rules"</h2>
            <p class="hint">{about}</p>
            <div class="doit"><A href=address attr:class="button quiet">"Open the sheet"</A></div>
        }
    };
    view! {
        <section>
            <Load what="the stats and rules" from=move || api::sheet(sheet.get_value()) show />
            <div class="doit"><A href=choose_address(open, &team) attr:class="button quiet">"Use another sheet"</A></div>
        </section>
    }
}

/// The entry in the sheet of its team that an operative is linked to.
#[component]
fn ProfileField(sheet: String, profile: RwSignal<String>) -> impl IntoView {
    let sheet = StoredValue::new(sheet);
    let show = move |details: SheetDetails| {
        let content = details.sheet.content;
        // The entry may be gone.
        if content.profile(&profile.get_untracked()).is_none() {
            profile.set(String::new());
        }
        let options = content
            .operatives
            .into_iter()
            .map(|one| view! { <option value=one.id>{one.name}</option> });
        let options = options.collect_view();
        view! {
            <div class="field">
                <label for="profile">"Stats and rules"</label>
                <select id="profile" bind:value=profile aria-describedby="profile-hint">
                    <option value="">"Those called like the role or the name"</option>
                    {options}
                </select>
                <p class="hint" id="profile-hint">"An entry in the sheet of the team."</p>
            </div>
        }
    };
    view! { <Load what="the stats and rules" from=move || api::sheet(sheet.get_value()) show /> }
}

/// Chooses the sheet that the team in the address uses.
#[component]
pub fn ChooseSheet() -> impl IntoView {
    let open = expect_context::<Open>();
    let asked = use_query_map().with_untracked(|query| query.get("team"));
    let Some(team) = asked.and_then(|id| untrack(|| open.team(&id))) else {
        return view! { <Missing what="kill team" teams=true /> }.into_any();
    };
    Effect::new(move |_| open.set_title("Stats and rules"));
    let name = team.name.clone();
    let team = StoredValue::new(team);
    let show = move |sheets| view! { <SheetChoices sheets team=team.get_value() /> };
    view! {
        <article>
            <p class="kind">{name}</p>
            <h1>"Stats and rules"</h1>
            <Load what="the sheets" from=api::sheets show />
        </article>
    }
    .into_any()
}

const NEW: &str = "new";
const NONE: &str = "none";

#[component]
fn SheetChoices(sheets: Vec<SheetSummary>, team: shared::Team) -> impl IntoView {
    let open = expect_context::<Open>();
    let players = open.details.get_untracked().players;
    // Everyone here will see it, so it has to come from someone here.
    let usable = |one: &SheetSummary| {
        one.removed_at.is_none() && players.iter().any(|player| player.id == one.owner_id)
    };
    let sheets: Vec<_> = sheets.into_iter().filter(usable).collect();
    let before = team.sheet_id.clone();
    let chosen = RwSignal::new(before.clone().unwrap_or_else(|| NEW.to_owned()));
    let choice = move |value: String, name: String, about: String| {
        let is_it = {
            let value = value.clone();
            move || chosen.with(|chosen| *chosen == value)
        };
        view! {
            <label class="choice">
                <input type="radio" name="sheet" prop:checked=is_it on:change=move |_| chosen.set(value.clone()) />
                <span>{name}<small>{about}</small></span>
            </label>
        }
    };
    let rows = sheets.into_iter().map(|one| {
        let about = format!(
            "By {}, {}",
            one.owner_name,
            sheets::size(one.operatives, one.rules)
        );
        choice(one.id, one.name, about)
    });
    let rows = rows.collect_view();
    let form = Sending::default();
    let navigate = use_navigate();
    let team = StoredValue::new(team.id);
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let chosen = chosen.get_untracked();
        let team = team.get_value();
        let page = open.address(&format!("/teams/{team}"));
        let done = async move {
            let to = match chosen.as_str() {
                NONE => {
                    api::leave_sheet(&open.id(), &team).await?;
                    page
                }
                NEW => {
                    let sheet = api::choose_sheet(&open.id(), &team, None).await?;
                    // There is nothing in it yet but names.
                    return Ok((format!("/sheets/{}", sheet.id), None));
                }
                sheet => {
                    api::choose_sheet(&open.id(), &team, Some(sheet.to_owned())).await?;
                    page
                }
            };
            Ok((to, Some(open.load().await?)))
        };
        form.send(done, move |(to, loaded)| {
            if let Some(loaded) = loaded {
                open.show(loaded);
            }
            navigate(&to, Default::default());
        });
    };
    view! {
        <form on:submit=save>
            <fieldset>
                <legend>"Which sheet does the team use?"</legend>
                {rows}
                {choice(NEW.to_owned(), "A new one".to_owned(), "It starts with an entry for each role in the team, and is yours to fill in".to_owned())}
                {before.is_some().then(|| choice(NONE.to_owned(), "None".to_owned(), "The sheet itself stays".to_owned()))}
            </fieldset>
            {form.problem()}
            <button type="submit" class="main" disabled=form.busy>"Use this"</button>
        </form>
    }
}

/// Adds operatives one after the other, without leaving the page.
#[component]
fn Recruit(team: String, sheet: Option<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let (name, role) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let profile = RwSignal::new(String::new());
    let first = NodeRef::<html::Input>::new();
    let form = Sending::default();
    let add = move |event: SubmitEvent| {
        event.prevent_default();
        let team = team.clone();
        let operative = OperativeEdit {
            name: name.get_untracked(),
            role: role.get_untracked(),
            profile_id: Some(profile.get_untracked()).filter(|id| !id.is_empty()),
            ..OperativeEdit::default()
        };
        let done = async move { api::add_operative(&open.id(), &team, &operative).await };
        form.send(done, move |operative| {
            name.set(String::new());
            role.set(String::new());
            profile.set(String::new());
            open.details
                .update(|details| details.operatives.push(operative));
            if let Some(first) = first.try_get_untracked().flatten() {
                let _ = first.focus();
            }
        });
    };
    view! {
        <form on:submit=add>
            <div class="field">
                <label for="recruit">"Name of an operative"</label>
                <input id="recruit" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name node_ref=first />
            </div>
            <div class="field">
                <label for="role">"Role"</label>
                <input id="role" maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=role aria-describedby="role-hint" />
                <p class="hint" id="role-hint">"Such as leader, medic or sniper. You can leave it empty."</p>
            </div>
            {sheet.map(|sheet| view! { <ProfileField sheet profile /> })}
            {form.problem()}
            <button type="submit" class="quiet" disabled=form.busy>"Add this operative"</button>
        </form>
    }
}

/// Removes something once the player has pressed twice.
#[component]
fn Remove(
    #[prop(into)] what: String,
    #[prop(into)] to: String,
    request: impl Fn() -> std::pin::Pin<Box<dyn Future<Output = Result<(), api::Problem>>>> + 'static,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let sure = RwSignal::new(false);
    let form = Sending::default();
    let navigate = use_navigate();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (request, navigate, to) = (request(), navigate.clone(), to.clone());
        let done = async move {
            request.await?;
            open.load().await
        };
        form.send(done, move |loaded| {
            // First, because this page has nothing to show afterwards.
            navigate(&to, Default::default());
            open.show(loaded);
        });
    };
    view! {
        <div class="doit">
            <button type="button" class="quiet" on:click=remove disabled=form.busy>
                {move || if sure.get() { "Yes, remove it".to_owned() } else { what.clone() }}
            </button>
        </div>
        {form.problem()}
    }
}

#[component]
fn RemoveTeam(id: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let request = move || {
        let id = id.clone();
        Box::pin(async move { api::remove_team(&open.id(), &id).await }) as _
    };
    view! { <Remove what="Remove this team" to=open.address("/teams") request /> }
}

/// Adds a kill team, or edits the one in the address.
#[component]
pub fn EditTeam() -> impl IntoView {
    let open = expect_context::<Open>();
    let asked = use_query_map().with_untracked(|query| query.get("team"));
    let before = asked.and_then(|id| untrack(|| open.team(&id)));
    let title = match before {
        Some(_) => "Edit the kill team",
        None => "Add a kill team",
    };
    Effect::new(move |_| open.set_title(title));
    let factions = open.map.get_untracked().factions;
    let players = open.details.get_untracked().players;
    let is_new = before.is_none();
    let fixed = before.as_ref().is_some_and(|team| {
        let id = Some(&team.id);
        let next = open.next_game.get_untracked();
        next.is_some_and(|game| {
            [&game.team_a_id, &game.team_b_id]
                .map(Option::as_ref)
                .contains(&id)
        }) || open.battles.with_untracked(|all| {
            let mut teams = all.iter().flat_map(|one| [&one.team_a_id, &one.team_b_id]);
            teams.any(|team| team.as_ref() == id)
        })
    });
    let id = StoredValue::new(before.as_ref().map(|team| team.id.clone()));
    let start = match before {
        Some(team) => TeamEdit {
            name: team.name,
            faction_id: team.faction_id,
            owner_id: team.owner_id,
            kind: team.kind,
            ktdash: team.ktdash.unwrap_or_default(),
            story: team.story,
        },
        None => TeamEdit {
            name: String::new(),
            faction_id: factions
                .first()
                .map(|one| one.id.clone())
                .unwrap_or_default(),
            owner_id: expect_context::<User>().id,
            kind: String::new(),
            ktdash: String::new(),
            story: String::new(),
        },
    };
    let name = RwSignal::new(start.name);
    let faction = RwSignal::new(start.faction_id);
    let owner = RwSignal::new(start.owner_id);
    let kind = RwSignal::new(start.kind);
    let ktdash = RwSignal::new(start.ktdash);
    let story = RwSignal::new(start.story);

    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let edit = TeamEdit {
            name: name.get_untracked(),
            faction_id: faction.get_untracked(),
            owner_id: owner.get_untracked(),
            kind: kind.get_untracked(),
            ktdash: ktdash.get_untracked(),
            story: story.get_untracked(),
        };
        let done = async move {
            let saved = match id.get_value() {
                Some(id) => {
                    api::edit_team(&open.id(), &id, &edit).await?;
                    id
                }
                None => {
                    let saved = api::add_team(&open.id(), &edit).await?.id;
                    // If the campaign does not load now, another try must not add it twice.
                    id.try_set_value(Some(saved.clone()));
                    saved
                }
            };
            Ok((saved, open.load().await?))
        };
        form.send(done, move |(id, loaded)| {
            open.show(loaded);
            navigate(&open.address(&format!("/teams/{id}")), Default::default());
        });
    };
    let factions = factions
        .into_iter()
        .map(|one| view! { <option value=one.id>{one.name}</option> });
    let players = players
        .into_iter()
        .map(|one| view! { <option value=one.id>{one.name}</option> });
    view! {
        <article>
            <h1>{title}</h1>
            <form on:submit=save>
                <div class="field">
                    <label for="name">"Name"</label>
                    <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name />
                </div>
                <div class="field">
                    <label for="faction">"Fights for"</label>
                    <select id="faction" bind:value=faction disabled=fixed aria-describedby=fixed.then_some("faction-hint")>{factions.collect_view()}</select>
                    {fixed.then(|| view! { <p class="hint" id="faction-hint">"A team that has games keeps its faction."</p> })}
                </div>
                <div class="field">
                    <label for="owner">"Led by"</label>
                    <select id="owner" bind:value=owner>{players.collect_view()}</select>
                </div>
                <div class="field">
                    <label for="kind">"What is it on the tabletop?"</label>
                    <input id="kind" maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=kind aria-describedby="kind-hint" />
                    <p class="hint" id="kind-hint">"The kill team that you play. You can leave it empty."</p>
                </div>
                <div class="field">
                    <label for="ktdash">"Roster in KTDash"</label>
                    <input id="ktdash" inputmode="url" autocomplete="off" autocapitalize="none" spellcheck="false" bind:value=ktdash aria-describedby="ktdash-hint" />
                    <p class="hint" id="ktdash-hint">"Its address, such as https://ktdash.app/rosters/abc. You can leave it empty."</p>
                </div>
                <Story story of="the team" />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>{if is_new { "Add this team" } else { "Save" }}</button>
            </form>
        </article>
    }
}

#[component]
fn Story(story: RwSignal<String>, of: &'static str) -> impl IntoView {
    view! {
        <div class="field">
            <label for="story">{format!("The story of {of}")}</label>
            <textarea id="story" rows="6" maxlength=LONGEST_STORY.to_string() bind:value=story aria-describedby="story-hint"></textarea>
            <p class="hint" id="story-hint">"Everyone in the campaign can read it. You can leave it empty."</p>
        </div>
    }
}

/// The operative in the address.
fn found(open: Open, id: Option<String>) -> Option<(Person, shared::Team)> {
    let id = id?;
    let operatives = open.operatives.get();
    let one = operatives.into_iter().find(|one| one.id == id)?;
    let team = open.team(&one.team_id)?;
    Some((one, team))
}

#[component]
pub fn Operative() -> impl IntoView {
    let open = expect_context::<Open>();
    let params = use_params_map();
    let shown = Memo::new(move |_| found(open, params.with(|params| params.get("operative"))));
    move || {
        let Some((one, team)) = shown.get() else {
            return view! { <Missing what="operative" teams=true /> }.into_any();
        };
        let title = one.name.clone();
        Effect::new(move |_| open.set_title(&title));
        let home = open.address(&format!("/teams/{}", team.id));
        let id = one.id.clone();
        let request = move || {
            let id = id.clone();
            Box::pin(async move { api::remove_operative(&open.id(), &id).await }) as _
        };
        let battles = open.battles.get();
        let deeds = Deeds::of(&one.id, &battles);
        let end = deeds.fell.map(|battle| fell(open, battle));
        let scars = deeds.games.iter().map(|(_, fighter)| fighter.scar.clone());
        let scars: Vec<_> = scars.filter(|scar| !scar.is_empty()).collect();
        let history = games::history(open, &deeds);
        // Also a report that nobody confirmed yet names them.
        let mut named = battles.iter().flat_map(|battle| &battle.fighters);
        let named = named.any(|fighter| fighter.operative_id == one.id);
        view! {
            <article>
                <p class="kind"><Emblem of=emblem(open, &team) /><span>"Operative of "<A href=home.clone()>{team.name.clone()}</A></span></p>
                <h1>{full_name(&one)}</h1>
                {(!one.role.is_empty()).then(|| view! { <p class="lead">{one.role.clone()}</p> })}
                {end.map(|end| view! { <p class="lead">{format!("{end}.")}</p> })}
                {story(&one.story)}
                <dl class="facts">
                    <div><dt>"Games"</dt><dd>{deeds.games.len()}</dd></div>
                    <div><dt>"Kills"</dt><dd>{deeds.kills}</dd></div>
                    <div><dt>"Times taken out"</dt><dd>{deeds.taken_out}</dd></div>
                </dl>
                <div class="doit">
                    <A href=open.address(&format!("/edit-operative?operative={}", one.id)) attr:class="button quiet">"Edit or write more"</A>
                </div>
                {team.sheet_id.clone().map(|sheet| view! { <OperativeRules one=one.clone() sheet /> })}
                {(!scars.is_empty()).then(|| view! {
                    <h2>"Scars and memories"</h2>
                    <ul class="rows">{scars.into_iter().map(|scar| view! { <li>{scar}</li> }).collect_view()}</ul>
                })}
                {(!history.is_empty()).then(|| view! { <h2>"History"</h2><ul>{history}</ul> })}
                {(!named).then(|| view! { <Remove what="Remove this operative" to=home request /> })}
            </article>
        }
        .into_any()
    }
}

/// The stats, weapons and abilities of an operative, from the sheet of its team.
#[component]
fn OperativeRules(one: Person, sheet: String) -> impl IntoView {
    let sheet = StoredValue::new(sheet);
    let show = move |details: SheetDetails| {
        let content: &SheetContent = &details.sheet.content;
        let Some(profile) = content.profile_for(&one) else {
            return view! {
                <h2>"Stats and rules"</h2>
                <p class="hint">"The sheet of the team has no entry called like this role or name. Edit the operative to choose one."</p>
            }
            .into_any();
        };
        view! {
            <h2>"Stats and rules"</h2>
            {(profile.name.to_lowercase() != one.role.to_lowercase()).then(|| view! { <p class="hint">{format!("As {}", profile.name)}</p> })}
            {sheets::stats(profile)}
            {sheets::kit(content, profile)}
        }
        .into_any()
    };
    view! {
        <section><Load what="the stats and rules" from=move || api::sheet(sheet.get_value()) show /></section>
    }
}

/// Edits the operative in the address.
#[component]
pub fn EditOperative() -> impl IntoView {
    let open = expect_context::<Open>();
    let asked = use_query_map().with_untracked(|query| query.get("operative"));
    let Some((one, team)) = untrack(|| found(open, asked)) else {
        return view! { <Missing what="operative" teams=true /> }.into_any();
    };
    Effect::new(move |_| open.set_title("Edit the operative"));
    let id = StoredValue::new(one.id);
    let name = RwSignal::new(one.name);
    let nickname = RwSignal::new(one.nickname);
    let role = RwSignal::new(one.role);
    let story = RwSignal::new(one.story);
    let profile = RwSignal::new(one.profile_id.unwrap_or_default());
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let edit = OperativeEdit {
            name: name.get_untracked(),
            nickname: nickname.get_untracked(),
            role: role.get_untracked(),
            story: story.get_untracked(),
            profile_id: Some(profile.get_untracked()).filter(|id| !id.is_empty()),
        };
        let id = id.get_value();
        let address = open.address(&format!("/operatives/{id}"));
        let done = async move {
            api::edit_operative(&open.id(), &id, &edit).await?;
            open.load().await
        };
        form.send(done, move |loaded| {
            open.show(loaded);
            navigate(&address, Default::default());
        });
    };
    let line = |id: &'static str, label: &'static str, value: RwSignal<String>| {
        view! {
            <div class="field">
                <label for=id>{label}</label>
                <input id=id required=id == "name" maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=value />
            </div>
        }
    };
    view! {
        <article>
            <h1>"Edit the operative"</h1>
            <form on:submit=save>
                {line("name", "Name", name)}
                {line("nickname", "Nickname", nickname)}
                {line("role", "Role", role)}
                {team.sheet_id.map(|sheet| view! { <ProfileField sheet profile /> })}
                <Story story of="the operative" />
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Save"</button>
            </form>
        </article>
    }
    .into_any()
}
