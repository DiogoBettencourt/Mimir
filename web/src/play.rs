//! What a player needs at the table: only their own kill team, to read and not to edit.

use crate::api;
use crate::campaign::Open;
use crate::components::{BACK, Icon, Load};
use crate::sheets::{self, words};
use crate::teams::full_name;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_query_map;
use shared::{
    Deeds, NextGame, Operative, Profile, RuleKind, SheetContent, SheetDetails, Team, User, Weapon,
};

/// The kill team of the player in a game, if they lead one of the two.
pub fn mine_in(open: Open, game: &NextGame) -> Option<Team> {
    let me = expect_context::<User>().id;
    let teams = [&game.team_a_id, &game.team_b_id].into_iter().flatten();
    teams
        .filter_map(|id| open.team(id))
        .find(|team| team.owner_id == me)
}

/// Fills the screen on its own, without the map and the sections of the campaign.
#[component]
pub fn Play() -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let query = use_query_map();
    Effect::new(move |_| open.set_title("Play"));
    let mine = Memo::new(move |_| {
        let mut teams = open.teams.get();
        teams.retain(|team| team.owner_id == me);
        teams
    });
    // The one in the address, or else the one in the next game, or else the only one.
    let team = Memo::new(move |_| {
        let mine = mine.get();
        let asked = query.with(|query| query.get("team"));
        let asked = mine.iter().find(|team| Some(&team.id) == asked.as_ref());
        let planned = || {
            let game = open.next_game.get()?;
            let teams = [game.team_a_id, game.team_b_id];
            mine.iter()
                .find(|team| teams.iter().flatten().any(|id| *id == team.id))
        };
        let only = || mine.first().filter(|_| mine.len() == 1);
        asked.or_else(planned).or_else(only).cloned()
    });
    move || match team.get() {
        Some(team) => view! { <Table team /> }.into_any(),
        None => {
            let rows = mine.get().into_iter().map(|team| {
                let address = open.address(&format!("/play?team={}", team.id));
                view! { <li><A href=address attr:class="row"><span><b>{team.name}</b></span></A></li> }
            });
            let rows: Vec<_> = rows.collect();
            let choice = match rows.is_empty() {
                true => view! {
                    <p class="lead">"You do not lead a kill team in this campaign yet."</p>
                    <div class="doit"><A href=open.address("/edit-team") attr:class="button main">"Add a kill team"</A></div>
                }
                .into_any(),
                false => view! { <p class="lead">"Which team do you play?"</p><ul>{rows}</ul> }.into_any(),
            };
            view! { <Bar title="Play".to_owned() />{choice} }.into_any()
        }
    }
}

/// The name of what is played, and the way out.
#[component]
pub fn Bar(title: String, #[prop(optional)] children: Option<Children>) -> impl IntoView {
    let open = expect_context::<Open>();
    view! {
        <div class="bar">
            <A href=open.address("") attr:class="tool" attr:aria-label="Stop playing"><Icon path=BACK /></A>
            <h1>{title}</h1>
            {children.map(|children| children())}
        </div>
    }
}

#[component]
fn Table(team: Team) -> impl IntoView {
    let open = expect_context::<Open>();
    let Some(sheet) = team.sheet_id else {
        let address = open.address(&format!("/team-sheet?team={}", team.id));
        return view! {
            <Bar title=team.name />
            <p class="lead">"This team has no stats and rules yet."</p>
            <div class="doit"><A href=address attr:class="button main">"Add stats and rules"</A></div>
        }
        .into_any();
    };
    let sheet = StoredValue::new(sheet);
    let id = StoredValue::new(team.id);
    let show = move |details: SheetDetails| {
        let content = details.sheet.content;
        let people = {
            let content = content.clone();
            move || {
                let battles = open.battles.get();
                let operatives = open.operatives.get().into_iter();
                let mut living = operatives
                    .filter(|one| id.with_value(|id| *id == one.team_id))
                    .filter(|one| Deeds::of(&one.id, &battles).fell.is_none())
                    .peekable();
                if living.peek().is_none() {
                    return view! { <p class="hint">"This team has no operatives yet."</p> }
                        .into_any();
                }
                living
                    .map(|one| person(&content, &one))
                    .collect_view()
                    .into_any()
            }
        };
        let kinds = RuleKind::ALL.into_iter().filter(|kind| kind.is_of_team());
        let rules: Vec<_> = kinds
            .filter_map(|kind| sheets::rules(&content, kind))
            .collect();
        // A phone shows one of the two at a time.
        if rules.is_empty() {
            return view! { <div class="table"><section>{people}</section></div> }.into_any();
        }
        let of_team = RwSignal::new(false);
        let tab = move |name: &'static str, value: bool| {
            let chosen = move || of_team.get() == value;
            let choose = move |_| {
                of_team.set(value);
                window().scroll_to_with_x_and_y(0.0, 0.0);
            };
            view! { <button type="button" aria-pressed=move || chosen().to_string() on:click=choose>{name}</button> }
        };
        view! {
            <div class="table">
                <section class:other=of_team>{people}</section>
                <section class:other=move || !of_team.get()>{rules}</section>
            </div>
            <div class="tabs">{tab("Operatives", false)}{tab("Ploys and equipment", true)}</div>
        }
        .into_any()
    };
    view! {
        <Bar title=team.name />
        <Load what="your kill team" from=move || api::sheet(sheet.get_value()) show />
    }
    .into_any()
}

/// Numbers with their names, as large as a glance from the table needs.
pub fn numbers(all: &[(&'static str, Option<u8>, &'static str)]) -> Option<AnyView> {
    let all = all.iter().filter_map(|(name, value, after)| {
        let value = format!("{}{after}", (*value)?);
        Some(view! { <span><small>{*name}</small>" "<b>{value}</b></span> })
    });
    let all: Vec<_> = all.collect();
    (!all.is_empty()).then(|| all.into_any())
}

/// An operative with the stats in sight. Pressing it opens the weapons and rules, and closes those
/// of the one that was open.
fn person(content: &SheetContent, one: &Operative) -> impl IntoView + use<> {
    let profile = content.profile_for(one);
    let stats = profile.and_then(|profile| {
        numbers(&[
            ("Wounds", profile.wounds, ""),
            ("Actions", profile.actions, ""),
            ("Movement", profile.movement, "″"),
            ("Save", profile.save, "+"),
        ])
    });
    let role = match one.role.is_empty() {
        true => profile.map(|profile| profile.name.clone()),
        false => Some(one.role.clone()),
    };
    let role = role.filter(|role| *role != one.name);
    let more = profile.map(|profile| kit(content, profile));
    view! {
        <details class="person" name="person">
            <summary>
                <span class="title"><b>{full_name(one)}</b>" "<small>{role}</small></span>
                {stats.map(|stats| view! { <span class="glance">{stats}</span> })}
            </summary>
            {more.unwrap_or_else(|| view! { <p class="hint">"Nothing is filled in for this one."</p> }.into_any())}
        </details>
    }
}

pub fn kit(content: &SheetContent, profile: &Profile) -> AnyView {
    let weapons: Vec<_> = profile
        .weapons
        .iter()
        .map(|one| weapon(content, one))
        .collect();
    let rules = |kind: RuleKind| {
        let rules = content.rules_of(kind);
        let rules = rules.filter(|rule| profile.rules.contains(&rule.id));
        let rules: Vec<_> = rules.map(|rule| sheets::rule(rule, None)).collect();
        (!rules.is_empty()).then(|| view! { <h2>{words(kind).1}</h2><ul>{rules}</ul> })
    };
    if weapons.is_empty() && profile.rules.is_empty() {
        return view! { <p class="hint">"No weapons or abilities are filled in."</p> }.into_any();
    }
    view! {
        {(!weapons.is_empty()).then(|| view! { <ul>{weapons}</ul> })}
        {rules(RuleKind::Ability)}
        {rules(RuleKind::Action)}
    }
    .into_any()
}

/// A weapon with what its rules say, so that nobody has to look for them.
fn weapon(content: &SheetContent, one: &Weapon) -> impl IntoView + use<> {
    let stats = numbers(&[
        ("Attacks", one.attacks, ""),
        ("Hits on", one.hit, "+"),
        ("Damage", one.damage, ""),
        ("Critical", one.critical, ""),
    ]);
    let rules = one.rules.iter().filter_map(|id| content.rule(id));
    let rules = rules.map(|rule| {
        let text = (!rule.text.is_empty()).then(|| format!(": {}", rule.text));
        view! { <p class="written"><b>{rule.name.clone()}</b>{text}</p> }
    });
    let note = (!one.note.is_empty()).then(|| view! { <p>{one.note.clone()}</p> });
    view! {
        <li class="rule">
            <p class="name"><b>{one.name.clone()}</b></p>
            {stats.map(|stats| view! { <span class="glance">{stats}</span> })}
            {note}
            {rules.collect_view()}
        </li>
    }
}
