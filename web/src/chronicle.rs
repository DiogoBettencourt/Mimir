//! The chronicle: the games and the stories of a campaign as one history, and the places in it.

use crate::campaign::{Open, STORIES};
use crate::components::{GoOn, Icon, Menu, PLUS};
use crate::galaxy::Flag;
use crate::games::{self, Asked, Waiting};
use crate::stories::{self, Codex};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
use shared::{Battle, Chapter, LinkKind, LoreLink, LoreSummary, chronicle, last_game};

fn game(open: Open, battle: &Battle) -> AnyView {
    let address = open.address(&format!("/games/{}", battle.id));
    let (winner, story) = (battle.winner().map(str::to_owned), battle.story.clone());
    let (title, mut about) = (games::result(open, battle), games::about(open, battle));
    if let Some(mission) = &battle.mission_name {
        about = format!("{about}. Mission: {mission}");
    }
    view! {
        <li>
            <A href=address attr:class="row">
                <Flag of=winner />
                <span>
                    <b>{title}</b>
                    <small>{about}</small>
                    {(!story.is_empty()).then(|| view! { <small class="opening">{story}</small> })}
                </span>
            </A>
        </li>
    }
    .into_any()
}

fn story(open: Open, entry: &LoreSummary) -> AnyView {
    let address = open.address(&format!("/stories/{}", entry.id));
    let (title, opening) = (entry.title.clone(), entry.opening.clone());
    let about = stories::about(open, entry);
    view! {
        <li>
            <A href=address attr:class="row">
                <Icon path=STORIES />
                <span>
                    <b>{title}</b>
                    <small>{about}</small>
                    <small class="opening">{opening}</small>
                </span>
            </A>
        </li>
    }
    .into_any()
}

/// What the chronicle shows: everything, or only the games or the stories.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Everything,
    Games,
    Stories,
}

/// Everything that happened, the latest first.
#[component]
pub fn Chronicle() -> impl IntoView {
    view! { <Page part=Part::Everything /> }
}

#[component]
pub fn Games() -> impl IntoView {
    view! { <Page part=Part::Games /> }
}

#[component]
pub fn Stories() -> impl IntoView {
    view! { <Page part=Part::Stories /> }
}

/// Reports that wait to be confirmed come first, because they need someone.
#[component]
fn Page(part: Part) -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Chronicle"));
    view! {
        <article>
            <div class="titled">
                <h1>"Chronicle"</h1>
                <Menu name="Add" adds=true>
                    <A href=open.address("/record")>"Record a game"</A>
                    <A href=open.address("/write")>"Write a story"</A>
                </Menu>
            </div>
            <div class="tabs" role="group" aria-label="What to show">
                <A href=open.address("/chronicle") exact=true>"Everything"</A>
                <A href=open.address("/chronicle/games")>"Games"</A>
                <A href=open.address("/chronicle/stories")>"Stories"</A>
            </div>
            {match part {
                Part::Stories => view! { <Codex /> }.into_any(),
                _ => view! {
                    <Asked />
                    <Waiting />
                    <History only_games=part == Part::Games />
                }.into_any(),
            }}
        </article>
    }
}

#[component]
fn History(only_games: bool) -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let (battles, lore) = (open.battles.get(), open.lore.get());
        let chapters = chronicle(&battles, &lore).into_iter().rev();
        let rows = chapters.filter_map(|chapter| match chapter {
            Chapter::Game(battle) => Some(game(open, battle)),
            Chapter::Story(entry) => (!only_games).then(|| story(open, entry)),
        });
        let rows: Vec<_> = rows.collect();
        match (rows.is_empty(), only_games) {
            (true, true) => view! { <p class="lead">"No game counts yet. Record your first one."</p> }.into_any(),
            (true, false) => view! {
                <p class="lead">"Nothing has happened yet. Record your first game, or write how it all began."</p>
            }
            .into_any(),
            (false, _) => view! { <ol class="chronicle" reversed>{rows}</ol> }.into_any(),
        }
    }
}

/// Leads from the address that the stories had before they became a part of the chronicle.
#[component]
pub fn ToStories() -> impl IntoView {
    let open = expect_context::<Open>();
    let search = use_location().search.get_untracked();
    let query = if search.is_empty() { "" } else { "?" };
    let to = open.address(&format!("/chronicle/stories{query}{search}"));
    view! { <GoOn to /> }
}

/// What happened at a place or to someone, the latest first: the games that `which` picks, and the
/// stories about it, with the way to write one.
#[component]
pub fn Happened(
    heading: &'static str,
    kind: LinkKind,
    #[prop(into)] id: String,
    which: impl Fn(&Battle) -> bool + Send + 'static,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let write = open.address(&stories::write_about(kind, &id));
    let link = LoreLink { kind, id };
    let rows = move || {
        let (battles, lore) = (open.battles.get(), open.lore.get());
        let games = battles
            .iter()
            .filter(|battle| battle.is_confirmed() && which(battle))
            .map(|battle| (battle.reported_at, game(open, battle)));
        // A story without a place in the chronicle is where it was written.
        let stories = lore
            .iter()
            .filter(|entry| entry.links.contains(&link))
            .map(|entry| {
                let at = entry.chronicle_at.unwrap_or(entry.created_at);
                (at, story(open, entry))
            });
        // A story that follows a game has the time of that game, so it is above it.
        let mut rows: Vec<_> = stories.chain(games).collect();
        rows.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        match rows.is_empty() {
            true => view! { <p class="hint">"Nothing yet."</p> }.into_any(),
            false => {
                let rows: Vec<_> = rows.into_iter().map(|(_, row)| row).collect();
                view! { <ul class="chronicle">{rows}</ul> }.into_any()
            }
        }
    };
    view! {
        <div class="titled">
            <h2>{heading}</h2>
            <A href=write attr:class="again"><Icon path=PLUS />"Write a story"</A>
        </div>
        {rows}
    }
}

/// The last game until a time, such as `The Lamplighters beat Ninth Cog, 28 December 2026`, or
/// nothing before the first one.
pub fn game_until(open: Open, time: i64) -> Option<String> {
    open.battles
        .with(|battles| last_game(battles, time).map(|battle| dated(open, battle)))
}

fn dated(open: Open, battle: &Battle) -> String {
    let day = games::day(battle.reported_at);
    format!("{}, {day}", games::result(open, battle))
}

/// The place after everything so far.
pub fn latest(open: Open) -> i64 {
    open.battles
        .with_untracked(|battles| battles.first().map_or(0, |battle| battle.reported_at))
}

const NOWHERE: &str = "nowhere";
const START: &str = "start";

/// Chooses a place in the chronicle. A time that nobody touches stays exactly as it is.
#[component]
pub fn Place(
    id: &'static str,
    at: RwSignal<Option<i64>>,
    /// What to call no place at all, if that is a choice.
    #[prop(optional)]
    nowhere: Option<&'static str>,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let battles = StoredValue::new(open.battles.get_untracked());
    let chosen = move || match at.get() {
        None => NOWHERE.to_owned(),
        Some(time) => battles.with_value(|battles| {
            last_game(battles, time).map_or(START.to_owned(), |battle| battle.id.clone())
        }),
    };
    let choose = move |event| {
        let value = event_target_value(&event);
        at.set(match value.as_str() {
            NOWHERE => None,
            START => Some(0),
            id => battles.with_value(|battles| {
                let battle = battles.iter().find(|battle| battle.id == id);
                battle.map(|battle| battle.reported_at)
            }),
        });
    };
    let games = battles.with_value(|battles| {
        let games = battles
            .iter()
            .map(|battle| (battle.id.clone(), format!("After {}", dated(open, battle))));
        let games = games.map(|(id, name)| view! { <option value=id>{name}</option> });
        games.collect_view()
    });
    view! {
        <select id=id prop:value=chosen on:change=choose>
            {nowhere.map(|name| view! { <option value=NOWHERE>{name}</option> })}
            {games}
            <option value=START>"Before the first game"</option>
        </select>
    }
}
