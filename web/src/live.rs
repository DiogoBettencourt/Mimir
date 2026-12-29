//! The next game while it is played: both kill teams, wounds, the turn, the score and the mission,
//! on the phones of both players at once.
//!
//! It keeps what the players tell it, and applies none of the rules.

use crate::api::{self, Problem};
use crate::campaign::Open;
use crate::components::Load;
use crate::game::fighters;
use crate::games::Waiting;
use crate::planets::count;
use crate::play::{Bar, kit, mine_in, numbers};
use crate::sheets;
use crate::teams::full_name;
use js_sys::{Date, Function, Promise, Reflect};
use leptos::ev::SubmitEvent;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use shared::{
    Condition, Deeds, ErrorCode, Live, Mission, NextGame, Operative, RuleKind, SheetContent, Sync,
    Team,
};
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// How often a phone asks what the other one changed.
const EVERY: Duration = Duration::from_secs(3);

#[component]
pub fn Battle() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Battle"));
    move || {
        match open.next_game.get() {
        Some(game) => view! { <Playing game /> }.into_any(),
        None => view! {
            <Bar title="Battle".to_owned() />
            <p class="lead">"No game is being played. The last one was reported or called off."</p>
            <Waiting />
            <div class="doit"><A href=open.address("") attr:class="button quiet">"Go to the campaign"</A></div>
        }
        .into_any(),
    }
    }
}

/// A kill team with what its player filled in.
#[derive(Clone)]
struct Side {
    team: Team,
    sheet: SheetContent,
}

#[component]
fn Playing(game: NextGame) -> impl IntoView {
    let open = expect_context::<Open>();
    // The player's own team comes first, whichever side of the plan it is.
    let mine = mine_in(open, &game);
    let team = |id: &Option<String>| id.as_ref().and_then(|id| open.team(id));
    let sides = match (team(&game.team_a_id), team(&game.team_b_id)) {
        (Some(one), Some(other)) if mine.as_ref() == Some(&other) => [other, one],
        (Some(one), Some(other)) => [one, other],
        // Planned before there were kill teams.
        _ => {
            return view! {
                <Bar title="Battle".to_owned() />
                <p class="lead">"This game has no kill teams yet."</p>
                <div class="doit"><A href=open.address("/next-game") attr:class="button main">"Choose the teams"</A></div>
            }
            .into_any();
        }
    };
    let is_mine = mine.is_some();
    let place = open.planet_name(&game.planet_id);
    let id = StoredValue::new(game.id);
    let sides = StoredValue::new(sides);
    let load = move || async move {
        let [one, other] = sides.get_value();
        let (campaign, game) = (open.id(), id.get_value());
        let (state, one, other) =
            futures::try_join!(api::live(&campaign, &game), filled(one), filled(other))?;
        Ok((state, [one, other]))
    };
    let show = move |(state, sides): (Live, [Side; 2])| {
        let place = place.clone();
        view! { <Board game=id.get_value() place state sides is_mine /> }
    };
    view! { <Load what="the game" from=load show /> }.into_any()
}

async fn filled(team: Team) -> Result<Side, Problem> {
    let sheet = match &team.sheet_id {
        Some(id) => api::sheet(id.clone()).await?.sheet.content,
        None => SheetContent::default(),
    };
    Ok(Side { team, sheet })
}

/// This phone's part in the game.
#[derive(Clone, Copy)]
struct Phone {
    open: Open,
    game: StoredValue<String>,
    sync: RwSignal<Sync>,
    /// How the game stands, with what this phone has not sent yet.
    shown: Memo<Live>,
    asking: StoredValue<bool>,
    /// When the server answered last, and the time now, in milliseconds.
    heard: RwSignal<f64>,
    now: RwSignal<f64>,
    /// Whether the last request had no answer.
    lost: RwSignal<bool>,
    problem: RwSignal<Option<String>>,
}

impl Phone {
    fn new(open: Open, game: String, state: Live) -> Self {
        let sync = RwSignal::new(Sync::new(state, unsent(&game)));
        let phone = Self {
            open,
            game: StoredValue::new(game),
            sync,
            shown: Memo::new(move |_| sync.with(Sync::shown)),
            asking: StoredValue::new(false),
            heard: RwSignal::new(Date::now()),
            now: RwSignal::new(Date::now()),
            lost: RwSignal::new(false),
            problem: RwSignal::new(None),
        };
        let every = set_interval_with_handle(
            move || {
                phone.now.set(Date::now());
                // A phone in a pocket asks nothing.
                if !document().hidden() {
                    phone.ask();
                }
            },
            EVERY,
        );
        let back = window_event_listener(leptos::ev::visibilitychange, move |_| {
            if !document().hidden() {
                phone.ask();
            }
        });
        let online = window_event_listener(leptos::ev::online, move |_| phone.ask());
        on_cleanup(move || {
            if let Ok(every) = every {
                every.clear();
            }
            back.remove();
            online.remove();
        });
        if !phone.sync.with_untracked(Sync::unsent).is_empty() {
            phone.ask();
        }
        phone
    }

    /// Shows a change at once, and sends it.
    fn change(self, change: &Live) {
        self.problem.set(None);
        self.sync.update(|sync| sync.change(change));
        self.keep();
        self.ask();
    }

    fn about(self, operative: &str, condition: Condition) {
        self.change(&Live::about(operative, condition));
    }

    /// Keeps what is not sent on this phone, also when the page is closed.
    fn keep(self) {
        let unsent = self.sync.with_untracked(Sync::unsent);
        self.game.with_value(|game| keep(game, &unsent));
    }

    /// Sends what waits, or only asks what is new. Changes made meanwhile follow right after.
    fn ask(self) {
        if self.asking.try_get_value() != Some(false) {
            return;
        }
        self.asking.set_value(true);
        spawn_local(async move {
            while self.exchange().await {}
            self.asking.try_set_value(false);
        });
    }

    /// One request. Says whether more has to be sent right away.
    async fn exchange(self) -> bool {
        // Nothing that is shown depends on what is on its way.
        let Some(sent) = self.sync.try_update_untracked(Sync::send) else {
            return false;
        };
        let (campaign, game) = (self.open.id(), self.game.get_value());
        let answer = match sent.is_empty() {
            true => api::live(&campaign, &game).await,
            false => api::change_live(&campaign, &game, &sent).await,
        };
        if self.sync.is_disposed() {
            // The player left the page. What arrived must not be sent again the next time, because
            // the other phone may have changed it since.
            if answer.is_ok() && unsent(&game) == sent {
                keep(&game, &Live::default());
            }
            return false;
        }
        let more = match answer {
            Ok(state) => {
                self.sync.update(|sync| sync.arrived(state));
                self.heard.set(Date::now());
                self.lost.set(false);
                !self.sync.with_untracked(Sync::unsent).is_empty()
            }
            Err(Problem::Refused(error)) if error.code == ErrorCode::NotFound => {
                // Someone reported the game or called it off.
                self.sync.update(Sync::refused);
                keep(&game, &Live::default());
                if let Ok(loaded) = self.open.load().await
                    && !self.open.details.is_disposed()
                {
                    self.open.show(loaded);
                }
                return false;
            }
            Err(Problem::Refused(error))
                if matches!(error.code, ErrorCode::Invalid | ErrorCode::Forbidden) =>
            {
                self.sync.update(Sync::refused);
                self.problem.set(Some(error.message));
                false
            }
            Err(problem) => {
                self.sync.update(Sync::failed);
                self.lost.set(true);
                // Without an answer there is only one thing to say, which the page does.
                self.problem.set(match problem {
                    Problem::Refused(error) if error.code == ErrorCode::SignedOut => {
                        Some(error.message)
                    }
                    _ => None,
                });
                false
            }
        };
        self.keep();
        more
    }
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

fn name(game: &str) -> String {
    format!("mimir-live-{game}")
}

/// What an earlier visit could not send.
fn unsent(game: &str) -> Live {
    let kept = storage().and_then(|storage| storage.get_item(&name(game)).ok().flatten());
    kept.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// If the browser refuses to keep anything, the page still works while it is open.
fn keep(game: &str, unsent: &Live) {
    let Some(storage) = storage() else {
        return;
    };
    let _ = match (unsent.is_empty(), serde_json::to_string(unsent)) {
        (false, Ok(text)) => storage.set_item(&name(game), &text),
        _ => storage.remove_item(&name(game)),
    };
}

/// Keeps the screen on while the page is open. Browsers without a way to do that, and phones that
/// save power, let it turn off as always.
fn stay_awake() {
    let lock = StoredValue::new_local(None::<JsValue>);
    let ask = move || {
        spawn_local(async move {
            let Some(got) = wake_lock().await else {
                return;
            };
            if lock.is_disposed() {
                release(&got);
            } else if let Some(before) = lock.try_update_value(|lock| lock.replace(got)).flatten() {
                release(&before);
            }
        });
    };
    ask();
    // The browser takes it back whenever the page is hidden.
    let back = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if !document().hidden() {
            ask();
        }
    });
    on_cleanup(move || {
        back.remove();
        if let Some(Some(lock)) = lock.try_get_value() {
            release(&lock);
        }
    });
}

fn call(on: &JsValue, name: &str, with: Option<&str>) -> Option<Promise> {
    let function: Function = Reflect::get(on, &name.into()).ok()?.dyn_into().ok()?;
    let result = match with {
        Some(value) => function.call1(on, &value.into()),
        None => function.call0(on),
    };
    result.ok()?.dyn_into().ok()
}

async fn wake_lock() -> Option<JsValue> {
    let lock = Reflect::get(&window().navigator(), &"wakeLock".into()).ok()?;
    if lock.is_undefined() {
        return None;
    }
    JsFuture::from(call(&lock, "request", Some("screen"))?)
        .await
        .ok()
}

fn release(lock: &JsValue) {
    // It says nothing about how that went.
    let _ = call(lock, "release", None);
}

/// What a phone shows one at a time, and a wide screen next to each other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    First,
    Rules,
    Second,
    Game,
}

#[component]
fn Board(
    game: String,
    /// The planet that they fight over.
    place: String,
    state: Live,
    sides: [Side; 2],
    /// Whether the first side is the player's own.
    is_mine: bool,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let phone = Phone::new(open, game, state);
    stay_awake();
    let part = RwSignal::new(Part::First);
    let choose = move |value: Part| {
        part.set(value);
        window().scroll_to_with_x_and_y(0.0, 0.0);
    };
    let tab = move |name: String, value: Part| {
        let chosen = move || (part.get() == value).to_string();
        view! { <button type="button" aria-pressed=chosen on:click=move |_| choose(value)><span>{name}</span></button> }
    };
    let names = match is_mine {
        true => ["My team".to_owned(), "Opponent".to_owned()],
        false => sides.each_ref().map(|side| side.team.name.clone()),
    };
    let [first, second] = names;
    let teams = StoredValue::new(sides.each_ref().map(|side| side.team.clone()));
    let rules = team_rules(&sides[0].sheet);
    let their_rules = team_rules(&sides[1].sheet);
    let has_rules = !rules.is_empty();
    let [one, other] = sides;
    let now = move || {
        let state = phone.shown.get();
        let [one, other] =
            teams.with_value(|teams| teams.each_ref().map(|one| state.score(&one.id)));
        view! {
            <b>{format!("Turn {}", state.turn())}</b>
            <span aria-label=format!("Score {one} to {other}") role="img">{format!("{one} : {other}")}</span>
        }
    };
    let hidden = move |value: Part| move || part.get() != value;
    view! {
        <Bar title=place>
            <button type="button" class="now" on:click=move |_| choose(Part::Game)>{now}</button>
        </Bar>
        <Connection phone />
        <div class="table battle">
            <section class:other=hidden(Part::First)><People phone side=one /></section>
            {has_rules.then(|| view! { <section class="rules" class:other=hidden(Part::Rules)>{rules}</section> })}
            <section class="second" class:other=hidden(Part::Second)><People phone side=other />{their_rules}</section>
            <section class="second" class:other=hidden(Part::Game)><TheGame phone teams /></section>
        </div>
        <div class="tabs">
            {tab(first, Part::First)}
            {has_rules.then(|| tab("Ploys".to_owned(), Part::Rules))}
            {tab(second, Part::Second)}
            {tab("Mission".to_owned(), Part::Game)}
        </div>
    }
}

fn team_rules(sheet: &SheetContent) -> Vec<AnyView> {
    let kinds = RuleKind::ALL.into_iter().filter(|kind| kind.is_of_team());
    kinds
        .filter_map(|kind| sheets::rules(sheet, kind))
        .collect()
}

/// Says that the phone has no connection, what it has not sent, and how old everything else is.
#[component]
fn Connection(phone: Phone) -> impl IntoView {
    let lost = move || {
        if !phone.lost.get() {
            return None;
        }
        let minutes = ((phone.now.get() - phone.heard.get()) / 60_000.0).max(0.0) as usize;
        let age = match minutes {
            0 => "less than a minute old".to_owned(),
            minutes => format!("{} old", count(minutes, "minute")),
        };
        let names = phone.sync.with(|sync| not_sent(phone.open, &sync.unsent()));
        let waits = match names.is_empty() {
            true => "Go on playing: your changes are sent later.".to_owned(),
            false => format!("Not sent yet: {}.", names.join(", ")),
        };
        Some(format!("No connection. {waits} The rest is {age}."))
    };
    let lost = Memo::new(move |_| lost());
    view! {
        <div role="status">
            {move || lost.get().map(|text| view! { <p class="lost">{text}</p> })}
            {move || phone.problem.get().map(|text| view! { <p class="wrong">{text}</p> })}
        </div>
    }
}

/// What a change is about, for the player to read.
fn not_sent(open: Open, unsent: &Live) -> Vec<String> {
    let operatives = open.operatives.get();
    let operatives = operatives.iter();
    let operatives = operatives.filter(|one| unsent.operatives.contains_key(&one.id));
    let mut names: Vec<_> = operatives.map(full_name).collect();
    let others = [
        (unsent.turn.is_some(), "the turn"),
        (!unsent.scores.is_empty(), "the score"),
        (unsent.mission.is_some(), "the mission"),
    ];
    let others = others.into_iter().filter(|(is_unsent, _)| *is_unsent);
    names.extend(others.map(|(_, name)| name.to_owned()));
    names
}

/// The operatives of a team who came to the game.
#[component]
fn People(phone: Phone, side: Side) -> impl IntoView {
    let open = phone.open;
    let Side { team, sheet } = side;
    let group = StoredValue::new(format!("person-{}", team.id));
    let id = team.id;
    // Only drawn again if someone joins or leaves, so that an open one stays open.
    let people = Memo::new(move |_| {
        let battles = open.battles.get();
        let mut people = open.operatives.get();
        people.retain(|one| one.team_id == id && Deeds::of(&one.id, &battles).fell.is_none());
        people
    });
    let split = move |away: bool| {
        Memo::new(move |_| {
            let mut people = people.get();
            phone
                .shown
                .with(|state| people.retain(|one| state.is_away(&one.id) == away));
            people
        })
    };
    let (here, away) = (split(false), split(true));
    let sheet = StoredValue::new(sheet);
    let home = move || {
        let away = away.get();
        if away.is_empty() {
            return None;
        }
        let rows = away.iter().map(|one| {
            let id = one.id.clone();
            let bring = move |_| {
                let away = Some(false);
                phone.about(
                    &id,
                    Condition {
                        away,
                        ..Condition::default()
                    },
                );
            };
            let name = full_name(one);
            let label = format!("{name} came along");
            view! {
                <li>
                    <span class="grow">{name}</span>
                    <button type="button" class="quiet" aria-label=label on:click=bring>"Came along"</button>
                </li>
            }
        });
        Some(view! {
            <details class="home">
                <summary>{format!("{} stayed at home", away.len())}</summary>
                <ul class="rows">{rows.collect_view()}</ul>
            </details>
        })
    };
    view! {
        <h2>{team.name}</h2>
        {move || people.with(Vec::is_empty).then(|| view! { <p class="hint">"This team has no operatives yet."</p> })}
        <For each=move || here.get() key=|one| one.id.clone() children=move |one: Operative| {
            view! { <Person phone one sheet group=group.get_value() /> }
        } />
        {home}
    }
}

/// An operative with the wounds and stats in sight. Pressing it opens the weapons and rules, and
/// what can happen to it.
#[component]
fn Person(
    phone: Phone,
    one: Operative,
    sheet: StoredValue<SheetContent>,
    /// Of these, only one is open at a time.
    group: String,
) -> impl IntoView {
    let profile = sheet.with_value(|sheet| sheet.profile_for(&one).cloned());
    let most = profile.as_ref().and_then(|profile| profile.wounds);
    let stats = profile.as_ref().and_then(|profile| {
        numbers(&[
            ("Actions", profile.actions, ""),
            ("Movement", profile.movement, "″"),
            ("Save", profile.save, "+"),
        ])
    });
    let more = profile
        .as_ref()
        .map(|profile| sheet.with_value(|sheet| kit(sheet, profile)));
    let role = match one.role.is_empty() {
        true => profile.map(|profile| profile.name),
        false => Some(one.role.clone()),
    };
    let role = role.filter(|role| *role != one.name);
    let name = full_name(&one);
    let id = StoredValue::new(one.id);
    let of = move |what: fn(&Live, &str) -> bool| {
        Memo::new(move |_| {
            phone
                .shown
                .with(|state| id.with_value(|id| what(state, id)))
        })
    };
    let (is_out, is_activated) = (of(Live::is_out), of(Live::is_activated));
    let damage = Memo::new(move |_| {
        phone
            .shown
            .with(|state| id.with_value(|id| state.damage(id)))
    });
    let left = move || most.map(|most| most.saturating_sub(damage.get()));
    // Without starting wounds, this counts the damage instead.
    let number = move || left().unwrap_or(damage.get());
    let step = move |up: bool| {
        // More wounds left is less damage.
        let more_damage = up != most.is_some();
        let now = damage.get_untracked();
        let damage = match more_damage {
            true => (now + 1).min(most.unwrap_or(Live::HIGHEST)),
            false => now.saturating_sub(1),
        };
        if damage != now {
            let damage = Some(damage);
            id.with_value(|id| {
                phone.about(
                    id,
                    Condition {
                        damage,
                        ..Condition::default()
                    },
                );
            });
        }
    };
    let turn = Memo::new(move |_| phone.shown.with(Live::turn));
    let details = NodeRef::<html::Details>::new();
    // What ends the player's look at this one also closes it.
    let set = move |condition: Condition, close: bool| {
        id.with_value(|id| phone.about(id, condition));
        if let (true, Some(details)) = (close, details.get_untracked()) {
            details.set_open(false);
        }
    };
    let activate = move |_| {
        let activate = !is_activated.get_untracked();
        let activated = Some(if activate { turn.get_untracked() } else { 0 });
        set(
            Condition {
                activated,
                ..Condition::default()
            },
            activate,
        );
    };
    let take_out = move |_| {
        let out = !is_out.get_untracked();
        set(
            Condition {
                out: Some(out),
                ..Condition::default()
            },
            out,
        );
    };
    let stay = move |_| {
        let away = Some(true);
        set(
            Condition {
                away,
                ..Condition::default()
            },
            true,
        );
    };
    let word = move || match (is_out.get(), is_activated.get()) {
        (true, _) => Some("Out"),
        (false, true) => Some("Activated"),
        _ => None,
    };
    let counted = if most.is_some() {
        "wounds left"
    } else {
        "damage taken"
    };
    let label = format!("{name}, {counted}");
    // Nobody but the players takes someone out, but it is the likely next step now.
    let is_down = move || left() == Some(0) && !is_out.get();
    view! {
        <details class="person" name=group node_ref=details class:gone=is_out class:done=is_activated>
            <summary>
                <span class="title"><b>{name}</b>" "<small>{role}</small></span>
                {move || word().map(|word| view! { <span class="word">{word}</span> })}
                <span class="glance">
                    <span>
                        <small>{if most.is_some() { "Wounds" } else { "Damage" }}</small>" "
                        <b>{number}</b>{most.map(|most| view! { <i>{format!(" of {most}")}</i> })}
                    </span>
                    {stats}
                </span>
            </summary>
            <Stepper label number=Signal::derive(move || number().to_string()) step under=counted />
            <div class="doit">
                <button type="button" class=move || if is_down() { "quiet" } else { "main" } on:click=activate>
                    {move || if is_activated.get() { "Not activated after all" } else { "Mark as activated" }}
                </button>
                <button type="button" class=move || if is_down() { "main" } else { "quiet" } on:click=take_out>
                    {move || if is_out.get() { "Back in the game" } else { "Take out" }}
                </button>
            </div>
            {more.unwrap_or_else(|| view! { <p class="hint">"No stats and rules are filled in for this one."</p> }.into_any())}
            // After the first turn, everyone who is here came along.
            {move || (turn.get() == 1).then(|| view! {
                <button type="button" class="quiet stay" on:click=stay>"Stayed at home"</button>
            })}
        </details>
    }
}

/// A number with a button on each side, as large as a thumb needs.
#[component]
fn Stepper(
    /// What it counts, for those who do not see where it is.
    label: String,
    number: Signal<String>,
    /// Goes up with `true`, and down with `false`.
    step: impl Fn(bool) + Copy + 'static,
    under: &'static str,
) -> impl IntoView {
    let (less, more) = (format!("One less: {label}"), format!("One more: {label}"));
    view! {
        <div class="stepper" role="group" aria-label=label>
            <button type="button" class="quiet" aria-label=less on:click=move |_| step(false)>"−"</button>
            <output><b>{number}</b><small>{under}</small></output>
            <button type="button" class="quiet" aria-label=more on:click=move |_| step(true)>"+"</button>
        </div>
    }
}

/// The turn, the score, the mission, and the way to the report.
#[component]
fn TheGame(phone: Phone, teams: StoredValue<[Team; 2]>) -> impl IntoView {
    let turn = Memo::new(move |_| phone.shown.with(Live::turn));
    let step_turn = move |up: bool| {
        let now = turn.get_untracked();
        let next = if up { now + 1 } else { now - 1 };
        if (1..=Live::HIGHEST).contains(&next) {
            phone.change(&Live {
                turn: Some(next),
                ..Live::default()
            });
        }
    };
    let scores = teams.get_value().map(|team| {
        let id = StoredValue::new(team.id);
        let score = Memo::new(move |_| {
            phone
                .shown
                .with(|state| id.with_value(|id| state.score(id)))
        });
        let step = move |up: bool| {
            let now = score.get_untracked();
            let next = if up { (now + 1).min(Live::HIGHEST) } else { now.saturating_sub(1) };
            if next != now {
                phone.change(&Live {
                    scores: [(id.get_value(), next)].into(),
                    ..Live::default()
                });
            }
        };
        let label = format!("Score of {}", team.name);
        view! {
            <div class="count">
                <p>{team.name}</p>
                <Stepper label number=Signal::derive(move || score.get().to_string()) step under="points" />
            </div>
        }
    });
    let ending = RwSignal::new(false);
    let navigate = use_navigate();
    // The report starts from what the server has, so everything has to be there first.
    Effect::new(move |_| {
        if !ending.get() {
            return;
        }
        if phone.sync.with(|sync| sync.unsent().is_empty()) {
            let address = format!("/record?live={}", phone.game.get_value());
            navigate(&phone.open.address(&address), Default::default());
        } else if phone.lost.get() {
            ending.set(false);
        }
    });
    let end = move |_| {
        phone.lost.set(false);
        ending.set(true);
        phone.ask();
    };
    view! {
        <h2>"Turn and score"</h2>
        <div class="count">
            <p>"Turn"</p>
            <Stepper label="Turn".to_owned() number=Signal::derive(move || turn.get().to_string()) step=step_turn under="" />
        </div>
        {scores.into_iter().collect_view()}
        <h2>"Mission"</h2>
        <TheMission phone />
        <h2>"End of the game"</h2>
        <p class="hint">"The report starts with the teams, who fought and who was taken out. You add who won and the story."</p>
        <div class="doit"><button type="button" class="main" on:click=end disabled=ending>"End the game and report it"</button></div>
    }
}

#[component]
fn TheMission(phone: Phone) -> impl IntoView {
    let mission = Memo::new(move |_| {
        phone
            .shown
            .with(|state| state.mission.clone().unwrap_or_default())
    });
    let editing = RwSignal::new(false);
    let show = move || {
        let Mission { name, text, source } = mission.get();
        if [&name, &text, &source].iter().all(|text| text.is_empty()) {
            return view! {
                <p class="hint">"What do you play for? Write it down in your own words, or where to read it."</p>
                <div class="doit"><button type="button" class="quiet" on:click=move |_| editing.set(true)>"Add the mission"</button></div>
            }
            .into_any();
        }
        let source = match source.starts_with("https://") {
            true => view! { <a href=source.clone() target="_blank" rel="noreferrer">{source.clone()}</a> }.into_any(),
            false => view! { <span>{source.clone()}</span> }.into_any(),
        };
        view! {
            <div class="mission">
                <h3>{name}</h3>
                <p class="written">{text}</p>
                <p class="hint">{source}</p>
            </div>
            <div class="doit"><button type="button" class="quiet" on:click=move |_| editing.set(true)>"Change the mission"</button></div>
        }
        .into_any()
    };
    let form = move || {
        // What the other phone writes meanwhile does not disturb the typing.
        let before = mission.get_untracked();
        let (name, text, source) = (
            RwSignal::new(before.name),
            RwSignal::new(before.text),
            RwSignal::new(before.source),
        );
        let save = move |event: SubmitEvent| {
            event.prevent_default();
            let trimmed = |text: RwSignal<String>| text.get_untracked().trim().to_owned();
            phone.change(&Live {
                mission: Some(Mission {
                    name: trimmed(name),
                    text: trimmed(text),
                    source: trimmed(source),
                }),
                ..Live::default()
            });
            editing.set(false);
        };
        view! {
            <form on:submit=save>
                <div class="field">
                    <label for="mission-name">"Name"</label>
                    <input id="mission-name" maxlength=Mission::LONGEST_NAME.to_string() autocomplete="off" bind:value=name />
                </div>
                <div class="field">
                    <label for="mission-text">"What to do, in your own words"</label>
                    <textarea id="mission-text" rows="5" maxlength=Mission::LONGEST_TEXT.to_string() bind:value=text></textarea>
                </div>
                <div class="field">
                    <label for="mission-source">"Page in the book, or a link"</label>
                    <input id="mission-source" maxlength=Mission::LONGEST_SOURCE.to_string() autocomplete="off" bind:value=source />
                </div>
                <div class="doit">
                    <button type="submit" class="main">"Save the mission"</button>
                    <button type="button" class="quiet" on:click=move |_| editing.set(false)>"Cancel"</button>
                </div>
            </form>
        }
        .into_any()
    };
    move || if editing.get() { form() } else { show() }
}

/// How the game ended, for the report, such as `The Lamplighters 4, Ninth Cog 3`.
pub fn score(open: Open, game: &NextGame, state: &Live) -> String {
    let ids = [&game.team_a_id, &game.team_b_id];
    let points = ids.map(|id| state.score(id.as_deref().unwrap_or_default()));
    let sides = fighters(open, game).map(|side| side.name);
    format!("{} {}, {} {}", sides[0], points[0], sides[1], points[1])
}
