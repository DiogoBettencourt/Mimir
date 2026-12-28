//! Filling in a sheet: the forms for an operative with its weapons, and for a rule.

use crate::components::{Screen, Sending};
use crate::sheets::{Gone, OpenSheet, kind_code, words};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{
    LONGEST_COST, LONGEST_LINE, LONGEST_NOTE, LONGEST_RULE, Profile, Rule, RuleKind, Weapon,
};

/// An ID for a new part of a sheet. It only has to differ from the others in the sheet and its
/// copies.
fn new_id() -> String {
    let letter = |_| {
        let digit = (js_sys::Math::random() * 36.0) as u32;
        char::from_digit(digit, 36).unwrap_or('0')
    };
    (0..14).map(letter).collect()
}

fn from_number(value: Option<u8>) -> RwSignal<String> {
    RwSignal::new(value.map(|one| one.to_string()).unwrap_or_default())
}

/// The number in a field, also with a plus after it as in `3+`.
fn to_number(field: RwSignal<String>) -> Option<u8> {
    field.with_untracked(|text| text.trim().trim_end_matches('+').parse().ok())
}

/// Small fields for numbers next to each other, with an ID and a label for each.
fn numbers(
    fields: impl IntoIterator<Item = (String, &'static str, RwSignal<String>)>,
) -> impl IntoView {
    let fields = fields.into_iter().map(|(id, label, value)| {
        view! {
            <div>
                <label for=id.clone()>{label}</label>
                <input id=id inputmode="numeric" pattern=r"\s*[0-9]{1,2}\s*\+?\s*" title="A number up to 99" maxlength="4" autocomplete="off" bind:value=value />
            </div>
        }
    });
    view! { <div class="numbers">{fields.collect_view()}</div> }
}

/// A field for a short text.
fn line(id: String, label: &'static str, longest: usize, value: RwSignal<String>) -> impl IntoView {
    // Only names are needed.
    let needed = label == "Name";
    view! {
        <div class="field">
            <label for=id.clone()>{label}</label>
            <input id=id required=needed maxlength=longest.to_string() autocomplete="off" bind:value=value />
        </div>
    }
}

/// The fields of a rule, except its kind.
#[derive(Clone, Copy)]
struct RuleFields {
    name: RwSignal<String>,
    cost: RwSignal<String>,
    text: RwSignal<String>,
    page: RwSignal<String>,
}

impl RuleFields {
    fn new(rule: Option<&Rule>) -> Self {
        let field =
            |of: fn(&Rule) -> &String| RwSignal::new(rule.map(of).cloned().unwrap_or_default());
        Self {
            name: field(|rule| &rule.name),
            cost: field(|rule| &rule.cost),
            text: field(|rule| &rule.text),
            page: field(|rule| &rule.page),
        }
    }

    fn rule(self, id: String, kind: RuleKind) -> Rule {
        Rule {
            id,
            kind,
            name: self.name.get_untracked(),
            cost: self.cost.get_untracked(),
            text: self.text.get_untracked(),
            page: self.page.get_untracked(),
        }
    }

    /// `id` tells the fields of several rules on one page apart.
    fn view(self, id: &str) -> impl IntoView + use<> {
        let (text, hint) = (format!("{id}-text"), format!("{id}-hint"));
        view! {
            {line(format!("{id}-name"), "Name", LONGEST_LINE, self.name)}
            <div class="field">
                <label for=text.clone()>"What it does"</label>
                <textarea id=text rows="4" maxlength=LONGEST_RULE.to_string() bind:value=self.text aria-describedby=hint.clone()></textarea>
                <p class="hint" id=hint>"In your own words, as short as you need it at the table. Please do not copy the text of the book."</p>
            </div>
            <div class="pair">
                {line(format!("{id}-cost"), "Cost", LONGEST_COST, self.cost)}
                {line(format!("{id}-page"), "Page in your book", LONGEST_COST, self.page)}
            </div>
        }
    }
}

/// A rule that was started while filling in an operative, and is saved along with it.
#[derive(Clone)]
struct Fresh {
    id: String,
    kind: RuleKind,
    /// The operative or the weapon where it was started, and where its fields are.
    host: String,
    fields: RuleFields,
}

/// The rules to choose from: those of the sheet, and the ones that are being written.
#[derive(Clone, Copy)]
struct Pool {
    known: StoredValue<Vec<Rule>>,
    fresh: RwSignal<Vec<Fresh>>,
}

impl Pool {
    /// Checkboxes for the rules of some kinds, and buttons to write new ones.
    fn view(
        self,
        kinds: &'static [RuleKind],
        host: String,
        chosen: RwSignal<Vec<String>>,
    ) -> impl IntoView {
        let tick = move |id: String, name: Signal<String>| {
            let is_it = {
                let id = id.clone();
                move || chosen.with(|chosen| chosen.contains(&id))
            };
            let change = move |event| {
                let on = event_target_checked(&event);
                chosen.update(|chosen| {
                    chosen.retain(|one| *one != id);
                    if on {
                        chosen.push(id.clone());
                    }
                });
            };
            view! {
                <label class="choice">
                    <input type="checkbox" prop:checked=is_it on:change=change />
                    <span>{name}</span>
                </label>
            }
        };
        let known = self.known.with_value(|rules| {
            let rules = rules.iter().filter(|rule| kinds.contains(&rule.kind));
            // Those that it has are in sight, and the others one step away. They stay where they are
            // when they are ticked, or the next one would move under the finger.
            let had = chosen.get_untracked();
            let (has, others): (Vec<_>, Vec<_>) = rules.partition(|rule| had.contains(&rule.id));
            let ticks = |rules: Vec<&Rule>| {
                let ticks = rules
                    .into_iter()
                    .map(|rule| tick(rule.id.clone(), Signal::stored(rule.name.clone())));
                ticks.collect::<Vec<_>>()
            };
            let (has, others) = (ticks(has), ticks(others));
            view! {
                {has}
                {(!others.is_empty()).then(|| view! {
                    <details><summary>{format!("Choose from the sheet ({})", others.len())}</summary>{others}</details>
                })}
            }
        });
        let buttons = {
            let host = host.clone();
            kinds
                .iter()
                .map(move |kind| {
                    let (kind, host) = (*kind, host.clone());
                    let add = move |_| {
                        let id = new_id();
                        chosen.update(|chosen| chosen.push(id.clone()));
                        let host = host.clone();
                        let fields = RuleFields::new(None);
                        self.fresh.update(|fresh| {
                            fresh.push(Fresh {
                                id,
                                kind,
                                host,
                                fields,
                            });
                        });
                    };
                    view! { <button type="button" class="quiet" on:click=add>{format!("Write {}", words(kind).0)}</button> }
                })
                .collect_view()
        };
        let fresh = move || {
            let fresh = self.fresh.get().into_iter();
            fresh
                .filter(|one| kinds.contains(&one.kind))
                .collect::<Vec<_>>()
        };
        let show = move |one: Fresh| {
            let name = one.fields.name;
            let shown = Signal::derive(move || match name.with(|name| name.trim().is_empty()) {
                true => "The new one".to_owned(),
                false => name.get(),
            });
            let fields = (one.host == host).then(|| {
                let id = one.id.clone();
                let drop = move |_| {
                    chosen.update(|chosen| chosen.retain(|one| *one != id));
                    self.fresh.update(|fresh| fresh.retain(|one| one.id != id));
                };
                view! {
                    <div class="part">
                        {one.fields.view(&one.id)}
                        <button type="button" class="quiet" on:click=drop>"Leave it out"</button>
                    </div>
                }
            });
            view! { {tick(one.id, shown)}{fields} }
        };
        view! {
            {known}
            <For each=fresh key=|one| one.id.clone() children=show />
            <div class="doit">{buttons}</div>
        }
    }
}

/// The fields of a weapon.
#[derive(Clone)]
struct WeaponFields {
    /// Only for this page.
    id: String,
    /// Whether it was added on this page.
    is_added: bool,
    name: RwSignal<String>,
    attacks: RwSignal<String>,
    hit: RwSignal<String>,
    damage: RwSignal<String>,
    critical: RwSignal<String>,
    note: RwSignal<String>,
    rules: RwSignal<Vec<String>>,
}

impl WeaponFields {
    fn new(weapon: Weapon, is_added: bool) -> Self {
        Self {
            id: new_id(),
            is_added,
            name: RwSignal::new(weapon.name),
            attacks: from_number(weapon.attacks),
            hit: from_number(weapon.hit),
            damage: from_number(weapon.damage),
            critical: from_number(weapon.critical),
            note: RwSignal::new(weapon.note),
            rules: RwSignal::new(weapon.rules),
        }
    }

    fn weapon(&self) -> Weapon {
        Weapon {
            name: self.name.get_untracked(),
            attacks: to_number(self.attacks),
            hit: to_number(self.hit),
            damage: to_number(self.damage),
            critical: to_number(self.critical),
            note: self.note.get_untracked(),
            rules: self.rules.get_untracked(),
        }
    }

    fn view(self, pool: Pool, remove: impl Fn(&str) + 'static) -> impl IntoView {
        let id = self.id;
        let title = move || match self.name.with(|name| name.trim().is_empty()) {
            true => "New weapon".to_owned(),
            false => self.name.get(),
        };
        // One that is there already only shows its name until it is pressed.
        let is_new = self.is_added;
        let field = |name: &str| format!("{id}-{name}");
        let rules = pool.view(&[RuleKind::Weapon], id.clone(), self.rules);
        view! {
            <details open=is_new>
            <summary>{title}</summary>
            <fieldset class="part" aria-label=title>
                {line(field("name"), "Name", LONGEST_LINE, self.name)}
                {numbers([
                    (field("attacks"), "Attacks", self.attacks),
                    (field("hit"), "Hits on", self.hit),
                    (field("damage"), "Damage", self.damage),
                    (field("critical"), "Critical", self.critical),
                ])}
                {line(field("note"), "What is special about it", LONGEST_NOTE, self.note)}
                <details>
                    <summary>"Weapon rules that others can have too"</summary>
                    {rules}
                </details>
                <button type="button" class="quiet" on:click=move |_| remove(&id)>"Remove this weapon"</button>
            </fieldset>
            </details>
        }
    }
}

/// Adds an operative to the sheet, or edits or copies the one in the address.
#[component]
pub fn EditProfile() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let query = use_query_map();
    move || {
        let (edited, copied) = query.with(|query| (query.get("operative"), query.get("copy")));
        // What is saved meanwhile must not start the form anew.
        let content = untrack(|| open.content());
        let found = |id: Option<&String>| id.and_then(|id| content.profile(id)).cloned();
        let start = match (&edited, &copied) {
            (Some(_), _) => found(edited.as_ref()),
            (None, Some(_)) => found(copied.as_ref()).map(|one| Profile {
                id: new_id(),
                name: String::new(),
                ..one
            }),
            (None, None) => Some(Profile {
                id: new_id(),
                ..Profile::default()
            }),
        };
        match start.filter(|_| open.is_mine()) {
            Some(start) => view! { <ProfileForm start is_new=edited.is_none() /> }.into_any(),
            None => view! { <Gone /> }.into_any(),
        }
    }
}

#[component]
fn ProfileForm(start: Profile, is_new: bool) -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let content = untrack(|| open.content());
    let id = StoredValue::new(start.id.clone());
    let name = RwSignal::new(start.name);
    let (wounds, actions) = (from_number(start.wounds), from_number(start.actions));
    let (movement, save) = (from_number(start.movement), from_number(start.save));
    let page = RwSignal::new(start.page);
    let rules = RwSignal::new(start.rules);
    let weapons: Vec<_> = start
        .weapons
        .into_iter()
        .map(|one| WeaponFields::new(one, false))
        .collect();
    let weapons = RwSignal::new(weapons);
    let pool = Pool {
        known: StoredValue::new(content.rules),
        fresh: RwSignal::new(Vec::new()),
    };

    // Different weapons of the sheet, to start the next one from.
    let mut known: Vec<Weapon> = Vec::new();
    for weapon in content.operatives.into_iter().flat_map(|one| one.weapons) {
        if !known.contains(&weapon) {
            known.push(weapon);
        }
    }
    let options = known.iter().enumerate().map(|(index, weapon)| {
        view! { <option value=index.to_string()>{weapon.name.clone()}</option> }
    });
    let options = options.collect_view();
    let from = RwSignal::new(String::new());
    let copies = (!known.is_empty()).then(|| {
        view! {
            <div class="field">
                <label for="from">"Next weapon"</label>
                <select id="from" bind:value=from>
                    <option value="">"An empty one"</option>
                    {options}
                </select>
            </div>
        }
    });
    let add_weapon = move |_| {
        let index = from.with_untracked(|from| from.parse::<usize>().ok());
        let weapon = index.and_then(|index| known.get(index)).cloned();
        let weapon = WeaponFields::new(weapon.unwrap_or_default(), true);
        weapons.update(|weapons| weapons.push(weapon));
        from.set(String::new());
    };
    let remove_weapon = move |id: &str| {
        weapons.update(|weapons| weapons.retain(|one| one.id != id));
        // Its fields are gone, and nobody could finish them.
        pool.fresh
            .update(|fresh| fresh.retain(|one| one.host != id));
    };

    let form = Sending::default();
    let again = StoredValue::new(false);
    let navigate = use_navigate();
    let send = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let profile = Profile {
            id: id.get_value(),
            name: name.get_untracked(),
            wounds: to_number(wounds),
            actions: to_number(actions),
            movement: to_number(movement),
            save: to_number(save),
            weapons: weapons.with_untracked(|all| all.iter().map(WeaponFields::weapon).collect()),
            rules: rules.get_untracked(),
            page: page.get_untracked(),
        };
        let fresh = pool.fresh.get_untracked().into_iter();
        let fresh: Vec<_> = fresh.map(|one| one.fields.rule(one.id, one.kind)).collect();
        // The next form needs an address of its own to be a new one.
        let to = match again.get_value() {
            true => open.address(&format!("/edit-operative?after={}", profile.id)),
            false => open.address(&format!("/operatives/{}", profile.id)),
        };
        let done = async move {
            let part = |sheet: &shared::Sheet| sheet.content.profile(&profile.id).cloned();
            let change = |sheet: &mut shared::Sheet| {
                let content = &mut sheet.content;
                content.rules.extend(fresh.iter().cloned());
                let mut all = content.operatives.iter_mut();
                match all.find(|one| one.id == profile.id) {
                    Some(one) => one.clone_from(&profile),
                    None => content.operatives.push(profile.clone()),
                }
            };
            open.save(part, change).await
        };
        form.send(done, move |sheet| {
            open.show(sheet);
            navigate(&to, Default::default());
        });
    };
    let title = match is_new {
        true => "Add an operative",
        false => "Edit the operative",
    };
    view! {
        <Screen title back=open.back()>
            <form on:submit=send>
                {line("name".to_owned(), "Name", LONGEST_LINE, name)}
                {numbers([
                    ("wounds".to_owned(), "Wounds", wounds),
                    ("actions".to_owned(), "Actions", actions),
                    ("movement".to_owned(), "Movement", movement),
                    ("save".to_owned(), "Save", save),
                ])}
                <h2>"Weapons"</h2>
                <For each=move || weapons.get() key=|one| one.id.clone() children=move |one| one.view(pool, remove_weapon) />
                {copies}
                <button type="button" class="quiet" on:click=add_weapon>"Add a weapon"</button>
                <fieldset>
                    <legend><h2>"Abilities and unique actions"</h2></legend>
                    <p class="hint">"Each is written once, for all operatives that have it."</p>
                    {pool.view(&[RuleKind::Ability, RuleKind::Action], id.get_value(), rules)}
                </fieldset>
                {line("page".to_owned(), "Page in your book", LONGEST_COST, page)}
                {form.problem()}
                <div class="doit">
                    <button type="submit" class="main" disabled=form.busy on:click=move |_| again.set_value(false)>"Save"</button>
                    {is_new.then(|| view! {
                        <button type="submit" class="quiet" disabled=form.busy on:click=move |_| again.set_value(true)>"Save and add another"</button>
                    })}
                </div>
            </form>
            {(!is_new).then(|| view! { <Remove what="Remove this operative" id=id.get_value() /> })}
        </Screen>
    }
}

/// Removes an operative or a rule from the sheet once the player has pressed twice. No two parts
/// have the same ID.
#[component]
fn Remove(what: &'static str, id: String) -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let sure = RwSignal::new(false);
    let form = Sending::default();
    let navigate = use_navigate();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (id, navigate) = (id.clone(), navigate.clone());
        let done = async move {
            // Whatever it says now, it should go.
            let change = |sheet: &mut shared::Sheet| {
                sheet.content.operatives.retain(|one| one.id != id);
                sheet.content.rules.retain(|one| one.id != id);
            };
            open.save(|_| (), change).await
        };
        form.send(done, move |sheet| {
            // First, because this page has nothing to show afterwards.
            navigate(&open.address(""), Default::default());
            open.show(sheet);
        });
    };
    view! {
        <div class="doit">
            <button type="button" class="quiet" on:click=remove disabled=form.busy>
                {move || if sure.get() { "Yes, remove it" } else { what }}
            </button>
        </div>
        {form.problem()}
    }
}

/// Adds a rule of the kind in the address to the sheet, or edits the one in the address.
#[component]
pub fn EditRule() -> impl IntoView {
    let open = expect_context::<OpenSheet>();
    let (id, code) = use_query_map().with_untracked(|query| (query.get("rule"), query.get("kind")));
    let content = untrack(|| open.content());
    let before = id.as_ref().and_then(|id| content.rule(id)).cloned();
    if !open.is_mine() || (id.is_some() && before.is_none()) {
        return view! { <Gone /> }.into_any();
    }
    let is_new = before.is_none();
    let kinds = || RuleKind::ALL.into_iter();
    let asked = kinds().find(|kind| Some(kind_code(*kind)) == code.as_deref());
    let start = before.as_ref().map(|rule| rule.kind).or(asked);
    let start = start.unwrap_or(RuleKind::Ability);
    let kind = RwSignal::new(kind_code(start).to_owned());
    let chosen = move || {
        let code = kind.get();
        kinds().find(|one| kind_code(*one) == code).unwrap_or(start)
    };
    let fields = RuleFields::new(before.as_ref());
    let id = id.unwrap_or_else(new_id);
    let has: Vec<_> = content
        .operatives
        .iter()
        .filter(|one| one.rules.contains(&id))
        .map(|one| one.id.clone())
        .collect();
    let before_has = StoredValue::new(has.clone());
    let has = RwSignal::new(has);
    let people = StoredValue::new(content.operatives);
    let who = move || {
        let kind = chosen();
        if !kind.is_of_operative() || people.with_value(Vec::is_empty) {
            return None;
        }
        let ticks = people.with_value(|people| {
            let ticks = people.iter().map(|one| {
                let (id, name) = (one.id.clone(), one.name.clone());
                let is_it = {
                    let id = id.clone();
                    move || has.with(|has| has.contains(&id))
                };
                let change = move |event| {
                    let on = event_target_checked(&event);
                    has.update(|has| {
                        has.retain(|one| *one != id);
                        if on {
                            has.push(id.clone());
                        }
                    });
                };
                view! {
                    <label class="choice">
                        <input type="checkbox" prop:checked=is_it on:change=change />
                        <span>{name}</span>
                    </label>
                }
            });
            ticks.collect_view()
        });
        Some(view! { <fieldset><legend>"Who has it?"</legend>{ticks}</fieldset> })
    };
    let form = Sending::default();
    let navigate = use_navigate();
    let to_remove = (!is_new).then(|| id.clone());
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let rule = fields.rule(id.clone(), untrack(chosen));
        let (has, had) = (has.get_untracked(), before_has.get_value());
        let done = async move {
            let part = |sheet: &shared::Sheet| sheet.content.rule(&rule.id).cloned();
            let change = |sheet: &mut shared::Sheet| {
                let content = &mut sheet.content;
                match content.rules.iter_mut().find(|one| one.id == rule.id) {
                    Some(one) => one.clone_from(&rule),
                    None => content.rules.push(rule.clone()),
                }
                // Only for operatives where the player changed it.
                for one in &mut content.operatives {
                    let (now, before) = (has.contains(&one.id), had.contains(&one.id));
                    if now != before {
                        one.rules.retain(|id| *id != rule.id);
                        one.rules.extend(now.then(|| rule.id.clone()));
                    }
                }
            };
            open.save(part, change).await
        };
        form.send(done, move |sheet| {
            open.show(sheet);
            navigate(&open.address(""), Default::default());
        });
    };
    let title = match is_new {
        true => format!("Add {}", words(start).0),
        false => "Edit the rule".to_owned(),
    };
    let options = kinds().map(|kind| {
        let (one, _) = words(kind);
        view! { <option value=kind_code(kind)>{one}</option> }
    });
    view! {
        <Screen title back=open.back()>
            <form on:submit=save>
                {fields.view("rule")}
                {who}
                {(!is_new).then(|| view! {
                    <div class="field">
                        <label for="kind">"It is"</label>
                        <select id="kind" bind:value=kind>{options.collect_view()}</select>
                    </div>
                })}
                {form.problem()}
                <button type="submit" class="main" disabled=form.busy>"Save"</button>
            </form>
            {to_remove.map(|id| view! { <Remove what="Remove this rule" id /> })}
        </Screen>
    }
    .into_any()
}
