//! The sheets with the stats and rules of kill teams, which belong to a player instead of a
//! campaign: the list of them, their pages, and how they were before.

use crate::api::{self, Problem};
use crate::components::{Icon, Load, NEXT, Screen, Sending, count};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{
    ErrorCode, LONGEST_LINE, NewSheet, Profile, Rule, RuleKind, Sheet as Filled, SheetContent,
    SheetDetails, SheetEdit, SheetSummary, User, VersionSummary, Weapon,
};

/// What players call the rules of a kind: one of them, and all of them.
pub fn words(kind: RuleKind) -> (&'static str, &'static str) {
    match kind {
        RuleKind::Ploy => ("a ploy", "Ploys"),
        RuleKind::Equipment => ("a piece of equipment", "Equipment"),
        RuleKind::Ability => ("an ability", "Abilities"),
        RuleKind::Action => ("a unique action", "Unique actions"),
        RuleKind::Weapon => ("a weapon rule", "Weapon rules"),
    }
}

/// How much is in a sheet, such as `8 operatives and 12 rules`.
pub fn size(operatives: u32, rules: u32) -> String {
    let count = |number: u32, word| count(number as usize, word);
    format!(
        "{} and {}",
        count(operatives, "operative"),
        count(rules, "rule")
    )
}

/// The sheet that is open, for everything about it.
#[derive(Clone, Copy)]
pub struct OpenSheet {
    pub details: RwSignal<SheetDetails>,
    /// Whether the ways to change it show. Until then, its owner reads it like everyone else.
    pub editing: RwSignal<bool>,
}

impl OpenSheet {
    pub fn address(self, rest: &str) -> String {
        let id = self.details.with_untracked(|one| one.sheet.id.clone());
        format!("/sheets/{id}{rest}")
    }

    pub fn content(self) -> SheetContent {
        self.details.with(|one| one.sheet.content.clone())
    }

    /// Where a page about something in the sheet leads back to.
    pub fn back(self) -> (String, String) {
        let name = self.details.with_untracked(|one| one.sheet.name.clone());
        (self.address(""), name)
    }

    /// Whether the player may change it.
    pub fn is_mine(self) -> bool {
        let me = expect_context::<User>().id;
        self.details
            .with_untracked(|one| one.sheet.can_be_changed_by(&me))
    }

    /// Saves a change of one part of the sheet. If the sheet was changed elsewhere since it was
    /// opened, such as on another device, the change is made to how it is now, unless `part` has
    /// changed too.
    pub async fn save<T: PartialEq>(
        self,
        part: impl Fn(&Filled) -> T,
        change: impl Fn(&mut Filled),
    ) -> Result<Filled, Problem> {
        let seen = self.details.with_untracked(|one| one.sheet.clone());
        let send = async |mut sheet: Filled| {
            change(&mut sheet);
            let edit = SheetEdit {
                name: sheet.name,
                content: sheet.content,
                revision: sheet.revision,
            };
            api::edit_sheet(&sheet.id, &edit).await
        };
        match send(seen.clone()).await {
            Err(Problem::Refused(error)) if error.code == ErrorCode::Conflict => {
                let now = api::sheet(seen.id.clone()).await?.sheet;
                match part(&now) == part(&seen) {
                    true => send(now).await,
                    false => Err(Problem::Refused(error)),
                }
            }
            sent => sent,
        }
    }

    pub fn show(self, sheet: Filled) {
        self.details.update(|details| details.sheet = sheet);
    }
}

/// The player's own sheets, and those of friends.
#[component]
pub fn Sheets() -> impl IntoView {
    // The menu of a campaign leads here with its address.
    let campaign = use_query_map().with_untracked(|query| query.get("campaign"));
    let (to, name) = match campaign {
        Some(id) => (format!("/campaigns/{id}"), "Campaign"),
        None => ("/".to_owned(), "Campaigns"),
    };
    view! {
        <Screen title="Stats and rules" back=(to, name.to_owned())>
            <p class="lead">"Fill in a kill team once, and use it in every campaign."</p>
            <Load what="the sheets" from=api::sheets show=list />
        </Screen>
    }
}

fn row(sheet: SheetSummary, with_owner: bool) -> impl IntoView {
    let size = size(sheet.operatives, sheet.rules);
    let about = match with_owner {
        true => format!("By {}, {size}", sheet.owner_name),
        false => size,
    };
    view! {
        <li>
            <A href=format!("/sheets/{}", sheet.id) attr:class="row">
                <span><b>{sheet.name}</b><small>{about}</small></span>
                <Icon path=NEXT />
            </A>
        </li>
    }
}

fn list(sheets: Vec<SheetSummary>) -> impl IntoView {
    let me = expect_context::<User>().id;
    let (removed, sheets): (Vec<_>, Vec<_>) =
        sheets.into_iter().partition(|one| one.removed_at.is_some());
    let (mine, others): (Vec<_>, Vec<_>) = sheets.into_iter().partition(|one| one.owner_id == me);
    let mine: Vec<_> = mine.into_iter().map(|one| row(one, false)).collect();
    let others: Vec<_> = others.into_iter().map(|one| row(one, true)).collect();
    let removed: Vec<_> = removed
        .into_iter()
        .map(|one| view! { <Removed sheet=one /> })
        .collect();
    view! {
        {(!mine.is_empty()).then(|| view! { <h2>"Yours"</h2><ul>{mine}</ul> })}
        {(!others.is_empty()).then(|| view! { <h2>"From friends"</h2><ul>{others}</ul> })}
        <h2>"New sheet"</h2>
        <NewOne />
        {(!removed.is_empty()).then(|| view! {
            <h2>"Removed"</h2>
            <ul class="rows">{removed}</ul>
        })}
    }
}

/// Adds a sheet and leads to it.
fn start(form: Sending, navigate: impl Fn(&str, NavigateOptions) + 'static, new: NewSheet) {
    form.send(async move { api::add_sheet(&new).await }, move |sheet| {
        navigate(&format!("/sheets/{}", sheet.id), Default::default())
    });
}

#[component]
fn NewOne() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let form = Sending::default();
    let navigate = use_navigate();
    let add = move |event: SubmitEvent| {
        event.prevent_default();
        let new = NewSheet {
            name: name.get_untracked(),
            copy_of: None,
        };
        start(form, navigate.clone(), new);
    };
    view! {
        <form on:submit=add>
            <div class="field">
                <label for="name">"Name of the kill team"</label>
                <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name aria-describedby="name-hint" />
                <p class="hint" id="name-hint">"The kind of team that you play, not what it is called in one campaign."</p>
            </div>
            {form.problem()}
            <button type="submit" class="main" disabled=form.busy>"Start this sheet"</button>
        </form>
    }
}

#[component]
fn Removed(sheet: SheetSummary) -> impl IntoView {
    let form = Sending::default();
    let navigate = use_navigate();
    let id = sheet.id;
    let label = format!("Bring back {}", sheet.name);
    let restore = move |_| {
        let (navigate, id) = (navigate.clone(), id.clone());
        let address = format!("/sheets/{id}");
        form.send(async move { api::restore_sheet(&id).await }, move |()| {
            navigate(&address, Default::default());
        });
    };
    view! {
        <li>
            <span class="grow">{sheet.name}</span>
            {form.problem()}
            <button type="button" class="quiet" on:click=restore disabled=form.busy aria-label=label>"Bring back"</button>
        </li>
    }
}

/// Loads the sheet in the address for the pages about it.
#[component]
pub fn AboutSheet() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|params| params.get("sheet").unwrap_or_default()));
    move || {
        id.track();
        view! {
            <Load what="the sheet" from=move || api::sheet(id.get_untracked()) show=open page=true />
        }
    }
}

fn open(details: SheetDetails) -> impl IntoView {
    // While there is nothing to read, it is there to be filled in.
    let content = &details.sheet.content;
    let is_empty = |one: &Profile| stats(one).is_none() && one.weapons.is_empty();
    let editing = content.rules.is_empty() && content.operatives.iter().all(is_empty);
    provide_context(OpenSheet {
        details: RwSignal::new(details),
        editing: RwSignal::new(editing),
    });
    view! { <Outlet /> }
}

/// A stat with its name, or nothing if nobody filled it in.
fn stat(name: &'static str, value: Option<u8>, after: &'static str) -> Option<AnyView> {
    let value = format!("{}{after}", value?);
    Some(view! { <div><dt>{name}</dt><dd>{value}</dd></div> }.into_any())
}

/// The stats of an operative, or nothing if none is filled in.
pub fn stats(profile: &Profile) -> Option<AnyView> {
    let stats: Vec<_> = [
        stat("Wounds", profile.wounds, ""),
        stat("Actions", profile.actions, ""),
        stat("Movement", profile.movement, "″"),
        stat("Save", profile.save, "+"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!stats.is_empty()).then(|| view! { <dl class="facts stats">{stats}</dl> }.into_any())
}

/// The numbers of a weapon in a line, such as `4 attacks, hits on 3+, damage 2, critical 5`.
fn numbers(weapon: &Weapon) -> String {
    let parts = [
        weapon.attacks.map(|one| count(one.into(), "attack")),
        weapon.hit.map(|one| format!("hits on {one}+")),
        weapon.damage.map(|one| format!("damage {one}")),
        weapon.critical.map(|one| format!("critical {one}")),
    ];
    let line = parts.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let mut letters = line.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => line,
    }
}

/// A rule with its cost, its text and where the book has it. `edit` is where it can be changed.
fn rule(rule: &Rule, edit: Option<String>) -> impl IntoView + use<> {
    let page = (!rule.page.is_empty()).then(|| format!("Book: {}", rule.page));
    let about: Vec<_> = [Some(rule.cost.clone()).filter(|one| !one.is_empty()), page]
        .into_iter()
        .flatten()
        .collect();
    let label = format!("Edit {}", rule.name);
    let text =
        (!rule.text.is_empty()).then(|| view! { <p class="written">{rule.text.clone()}</p> });
    view! {
        <li class="rule">
            <p class="name">
                <b>{rule.name.clone()}</b>
                <span>{about.join(" · ")}</span>
                {edit.map(|edit| view! { <A href=edit attr:class="edit" attr:aria-label=label>"Edit"</A> })}
            </p>
            {text}
        </li>
    }
}

/// The rules of a kind under a heading, or nothing if there are none.
pub fn rules(content: &SheetContent, kind: RuleKind) -> Option<AnyView> {
    let rows: Vec<_> = content.rules_of(kind).map(|one| rule(one, None)).collect();
    (!rows.is_empty()).then(|| view! { <h2>{words(kind).1}</h2><ul>{rows}</ul> }.into_any())
}

/// The weapons, abilities and unique actions of an operative, with everything that they say.
pub fn kit(content: &SheetContent, profile: &Profile) -> impl IntoView + use<> {
    let named = |id: &String| content.rule(id).map(|rule| rule.name.clone());
    let weapons: Vec<_> = profile
        .weapons
        .iter()
        .map(|weapon| {
            let mut special: Vec<_> = weapon.rules.iter().filter_map(named).collect();
            special.extend(Some(weapon.note.clone()).filter(|note| !note.is_empty()));
            let special = special.join(", ");
            view! {
                <li class="rule">
                    <p class="name"><b>{weapon.name.clone()}</b></p>
                    <p>{numbers(weapon)}</p>
                    {(!special.is_empty()).then(|| view! { <p class="hint">{special}</p> })}
                </li>
            }
        })
        .collect();
    // In the order of the sheet, and each once.
    let of = |kind: RuleKind| {
        let has = |id: &String| match kind {
            RuleKind::Weapon => profile.weapons.iter().any(|one| one.rules.contains(id)),
            _ => profile.rules.contains(id),
        };
        let rows: Vec<_> = content
            .rules_of(kind)
            .filter(|one| has(&one.id))
            .map(|one| rule(one, None))
            .collect();
        (!rows.is_empty()).then(|| view! { <h2>{words(kind).1}</h2><ul>{rows}</ul> })
    };
    view! {
        {(!weapons.is_empty()).then(|| view! { <h2>"Weapons"</h2><ul>{weapons}</ul> })}
        {of(RuleKind::Weapon)}
        {of(RuleKind::Ability)}
        {of(RuleKind::Action)}
        {(!profile.page.is_empty()).then(|| view! { <p class="hint book">{format!("Book: {}", profile.page)}</p> })}
    }
}

/// Everything that a sheet says.
#[component]
pub fn Sheet() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let mine = open.is_mine();
    let title = move || open.details.with(|one| one.sheet.name.clone());
    let editing = move || mine && open.editing.get();
    let content = move || open.content();
    let operatives = move || {
        let content = content();
        let rows = content.operatives.iter().map(|one| {
            let mut about = Vec::new();
            about.extend(one.wounds.map(|wounds| count(wounds.into(), "wound")));
            if !one.weapons.is_empty() {
                about.push(count(one.weapons.len(), "weapon"));
            }
            let about = match about.is_empty() {
                true => "Only a name so far".to_owned(),
                false => about.join(", "),
            };
            let (name, address) = (one.name.clone(), open.address(&format!("/operatives/{}", one.id)));
            view! {
                <li>
                    <A href=address attr:class="row"><span><b>{name}</b><small>{about}</small></span><Icon path=NEXT /></A>
                </li>
            }
        });
        rows.collect_view()
    };
    let kinds = move || {
        let content = content();
        let sections = RuleKind::ALL.into_iter().map(|kind| {
            if !editing() {
                return rules(&content, kind);
            }
            let rows: Vec<_> = content
                .rules_of(kind)
                .map(|one| rule(one, Some(open.address(&format!("/edit-rule?rule={}", one.id)))))
                .collect();
            let (one, all) = words(kind);
            let code = kind_code(kind);
            Some(view! {
                <h2>{all}</h2>
                <ul>{rows}</ul>
                <div class="doit">
                    <A href=open.address(&format!("/edit-rule?kind={code}")) attr:class="button quiet">{format!("Add {one}")}</A>
                </div>
            }.into_any())
        });
        sections.collect::<Vec<_>>()
    };
    let used = move || {
        let teams = open.details.with(|one| one.teams.clone());
        let rows: Vec<_> = teams.into_iter().map(|team| view! {
            <li>
                <A href=format!("/campaigns/{}/teams/{}", team.campaign_id, team.team_id) attr:class="row">
                    <span><b>{team.team_name}</b><small>{team.campaign_name}</small></span>
                    <Icon path=NEXT />
                </A>
            </li>
        }).collect();
        match rows.is_empty() {
            true => view! { <p class="hint">"No team in your campaigns uses it yet. Open the page of your team in a campaign to choose it there."</p> }.into_any(),
            false => view! { <ul>{rows}</ul> }.into_any(),
        }
    };
    let owner = open.details.with_untracked(|one| one.owner.name.clone());
    let empty = move || {
        open.details
            .with(|one| one.sheet.content.operatives.is_empty())
    };
    view! {
        <Screen title=Signal::derive(title) back=("/sheets".to_owned(), "Stats and rules".to_owned())>
            {move || match mine {
                true if !editing() => ().into_any(),
                true => view! { <p class="hint intro">"Only names are needed. Start with the wounds, and add the rest when you like. Write rules in your own words instead of copying them, because your friends can read them here."</p> }.into_any(),
                false => view! { <p class="hint intro">{format!("Filled in by {owner}.")}</p> }.into_any(),
            }}
            {mine.then(|| view! {
                <div class="doit">
                    <button type="button" class="quiet" on:click=move |_| open.editing.update(|on| *on = !*on)>
                        {move || if editing() { "Done editing" } else { "Edit this sheet" }}
                    </button>
                </div>
            })}
            <h2>"Operatives"</h2>
            <ul>{operatives}</ul>
            {move || (!editing() && empty()).then(|| view! { <p class="hint">"There are none yet."</p> })}
            {move || editing().then(|| view! {
                <div class="doit">
                    <A href=open.address("/edit-operative") attr:class="button main">"Add an operative"</A>
                </div>
            })}
            {kinds}
            <h2>"Used by"</h2>
            {used}
            {move || match mine {
                true if !editing() => ().into_any(),
                true => view! { <Own /> }.into_any(),
                false => view! { <h2>"Make it yours"</h2><Copy /> }.into_any(),
            }}
        </Screen>
    }
}

/// How the address of a new rule names its kind.
pub fn kind_code(kind: RuleKind) -> &'static str {
    match kind {
        RuleKind::Ploy => "ploy",
        RuleKind::Equipment => "equipment",
        RuleKind::Ability => "ability",
        RuleKind::Action => "action",
        RuleKind::Weapon => "weapon",
    }
}

/// Copies the sheet that is open.
#[component]
fn Copy() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let form = Sending::default();
    let navigate = use_navigate();
    let copy = move |_| {
        let (id, name) = open
            .details
            .with_untracked(|one| (one.sheet.id.clone(), one.sheet.name.clone()));
        // The end of a long name makes room.
        let name: String = name.chars().take(LONGEST_LINE - 7).collect();
        let new = NewSheet {
            name: format!("{name} (copy)"),
            copy_of: Some(id),
        };
        start(form, navigate.clone(), new);
    };
    view! {
        <div class="doit">
            <button type="button" class="quiet" on:click=copy disabled=form.busy>"Copy this sheet"</button>
        </div>
        {form.problem()}
    }
}

/// What only the owner of the sheet can do with it as a whole.
#[component]
fn Own() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let name = RwSignal::new(open.details.with_untracked(|one| one.sheet.name.clone()));
    let saved = RwSignal::new("");
    let form = Sending::default();
    let rename = move |event: SubmitEvent| {
        event.prevent_default();
        saved.set("");
        let name = name.get_untracked();
        let done = async move {
            open.save(|one| one.name.clone(), |one| one.name.clone_from(&name))
                .await
        };
        form.send(done, move |sheet| {
            open.show(sheet);
            saved.set("Saved.");
        });
    };
    let navigate = use_navigate();
    let sure = RwSignal::new(false);
    let removing = Sending::default();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (navigate, id) = (
            navigate.clone(),
            open.details.with_untracked(|one| one.sheet.id.clone()),
        );
        removing.send(async move { api::remove_sheet(&id).await }, move |()| {
            navigate("/sheets", Default::default());
        });
    };
    view! {
        <h2>"This sheet"</h2>
        <form on:submit=rename>
            <div class="field">
                <label for="name">"Name"</label>
                <input id="name" required maxlength=LONGEST_LINE.to_string() autocomplete="off" bind:value=name />
            </div>
            {form.problem()}
            <button type="submit" class="quiet" disabled=form.busy>"Rename"</button>
            <p role="status">{saved}</p>
        </form>
        <div class="doit">
            <A href=open.address("/versions") attr:class="button quiet">"Earlier versions"</A>
        </div>
        <Copy />
        <div class="doit">
            <button type="button" class="quiet" on:click=remove disabled=removing.busy>
                {move || if sure.get() { "Yes, remove it" } else { "Remove this sheet" }}
            </button>
        </div>
        {removing.problem()}
    }
}

/// What the sheet says about a kind of operative.
#[component]
pub fn OneProfile() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let params = use_params_map();
    move || {
        let content = open.content();
        let id = params.with(|params| params.get("operative").unwrap_or_default());
        let Some(one) = content.profile(&id) else {
            return view! { <Gone /> }.into_any();
        };
        let (stats, kit, name) = (stats(one), kit(&content, one), one.name.clone());
        let nothing = stats.is_none() && one.weapons.is_empty() && one.rules.is_empty();
        view! {
            <Screen title=name back=open.back()>
                {nothing.then(|| view! { <p class="hint intro">"Nothing is filled in yet."</p> })}
                {stats}
                {open.is_mine().then(|| view! {
                    <div class="doit">
                        <A href=open.address(&format!("/edit-operative?operative={id}")) attr:class="button quiet">"Edit"</A>
                        {open.editing.get().then(|| view! {
                            <A href=open.address(&format!("/edit-operative?copy={id}")) attr:class="button quiet">"Copy to a new operative"</A>
                        })}
                    </div>
                })}
                {kit}
            </Screen>
        }
        .into_any()
    }
}

/// For an address of something that the sheet does not have.
#[component]
pub fn Gone() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    view! {
        <Screen title="Not found" back=open.back()>
            <p class="lead">"The sheet does not have this, or you cannot change it."</p>
            <div class="doit"><A href=open.address("") attr:class="button quiet">"Go to the sheet"</A></div>
        </Screen>
    }
}

/// How the sheet was before its latest changes.
#[component]
pub fn Versions() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    if !open.is_mine() {
        return view! { <Gone /> }.into_any();
    }
    let id = StoredValue::new(open.details.with_untracked(|one| one.sheet.id.clone()));
    let load = move || async move { api::sheet_versions(&id.get_value()).await };
    view! {
        <Screen title="Earlier versions" back=open.back()>
            <p class="hint intro">"Mimir keeps how the sheet was before each of its last 30 changes. Going back is a change too, so you can take it back."</p>
            <Load what="the versions" from=load show=versions />
        </Screen>
    }
    .into_any()
}

fn versions(versions: Vec<VersionSummary>) -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let form = Sending::default();
    let navigate = use_navigate();
    let rows: Vec<_> = versions
        .into_iter()
        .map(|version| {
            let navigate = navigate.clone();
            let time = moment(version.updated_at);
            let label = format!("Go back to {time}");
            let go = move |_| {
                let navigate = navigate.clone();
                let id = open.details.with_untracked(|one| one.sheet.id.clone());
                let done = async move { api::go_back(&id, version.revision).await };
                form.send(done, move |sheet| {
                    open.show(sheet);
                    navigate(&open.address(""), Default::default());
                });
            };
            view! {
                <li>
                    <span class="grow"><b>{time}</b><br />{version.name}", "{size(version.operatives, version.rules)}</span>
                    <button type="button" class="quiet" on:click=go disabled=form.busy aria-label=label>"Go back"</button>
                </li>
            }
        })
        .collect();
    match rows.is_empty() {
        true => view! { <p class="hint intro">"It was not changed yet."</p> }.into_any(),
        false => view! { {form.problem()}<ul class="rows">{rows}</ul> }.into_any(),
    }
}

/// A day and time as the player's own clock shows it.
fn moment(seconds: i64) -> String {
    let date = js_sys::Date::new(&(seconds as f64 * 1000.0).into());
    let time = format!("{:02}:{:02}", date.get_hours(), date.get_minutes());
    format!("{}, {time}", crate::games::day(seconds))
}
