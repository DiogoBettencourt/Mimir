//! Finds systems and planets by their name, their address or what they are like. What the campaign
//! and its setting know is there at once. The other 400 billion systems are looked at by the
//! `galaxy` crate, outwards from where the player looks.

use super::sky::{Stars, field, load_galaxy};
use super::{Systems, far, name_of, row, system_of};
use crate::campaign::Open;
use crate::components::count;
use ::galaxy::address::Address;
use ::galaxy::names;
use ::galaxy::place::Place;
use ::galaxy::search::Wish;
use ::galaxy::stars::position;
use ::galaxy::war::{RULES, War};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_query_map};
use shared::{LinkKind, PlanetKind, User};
use std::collections::BTreeSet;
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue, prelude::*};

#[wasm_bindgen]
extern "C" {
    /// The module galaxy/search.js.
    #[derive(Clone)]
    type Finder;

    /// In index.html.
    #[wasm_bindgen(js_name = loadGalaxySearch, catch)]
    async fn load_search() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn find(this: &Finder, wish: &str, setting: &str, hear: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn more(this: &Finder) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn end(this: &Finder) -> Result<(), JsValue>;
}

/// From further away than this, in light years, nobody looks at a place in particular.
const ABOVE: f64 = 20_000.0;
/// How long the search waits for the next letter.
const PAUSE: Duration = Duration::from_millis(150);
/// The most that the search among all systems finds, as in galaxy/search.js.
const FOUND: usize = 30;
/// The most rows of places that the campaign or its setting know, and of all places.
const MOST_KNOWN: usize = 40;
const MOST: usize = 50;
/// Numbers of planets that systems have until a player changes them.
const USUAL: [&str; 3] = ["3", "5", "7"];

/// What a player is looking for, as in the address of the page.
#[derive(Debug, Clone, PartialEq, Default)]
struct Asked {
    name: String,
    /// The ID of a player, or `nobody`.
    holder: String,
    zone: String,
    kind: String,
    /// A number, or `other`.
    planets: String,
    story: bool,
    fought: bool,
    warp: bool,
}

impl Asked {
    /// How many filters there are.
    fn filters(&self) -> usize {
        let texts = [&self.holder, &self.zone, &self.kind, &self.planets];
        let marks = [self.story, self.fought, self.warp];
        let texts = texts.iter().filter(|text| !text.is_empty()).count();
        texts + marks.iter().filter(|mark| **mark).count()
    }

    fn address(&self) -> String {
        let mark = |on: bool| if on { "1" } else { "" }.to_owned();
        let fields = [
            ("name", self.name.clone()),
            ("holder", self.holder.clone()),
            ("zone", self.zone.clone()),
            ("kind", self.kind.clone()),
            ("planets", self.planets.clone()),
            ("story", mark(self.story)),
            ("fought", mark(self.fought)),
            ("warp", mark(self.warp)),
        ];
        let fields = fields.into_iter().filter(|(_, value)| !value.is_empty());
        let fields = fields.map(|(key, value)| {
            let value = js_sys::encode_uri_component(&value);
            format!("{key}={value}")
        });
        fields.collect::<Vec<_>>().join("&")
    }

    fn kind(&self) -> Option<PlanetKind> {
        let mut kinds = PlanetKind::ALL.into_iter();
        kinds.find(|kind| kind.label() == self.kind)
    }

    /// Whether systems that nobody has touched can be what the player means.
    fn is_about_any(&self) -> bool {
        matches!(&self.holder[..], "" | "nobody")
            && !self.story
            && !self.fought
            && self.planets != "other"
    }
}

/// How the search among all systems is going.
#[derive(Debug, Clone, PartialEq, Default)]
struct News {
    found: Vec<Place>,
    /// Nothing if it has looked everywhere.
    reached: Option<f64>,
    seen: f64,
    time: f64,
    done: bool,
    rests: bool,
    failed: bool,
}

impl News {
    fn read(news: &JsValue) -> Self {
        let number = |name| field(news, name).as_f64();
        let is = |name| field(news, name).is_truthy();
        let found = field(news, "found").as_string().unwrap_or_default();
        Self {
            found: found
                .split(' ')
                .filter_map(|one| one.parse().ok())
                .collect(),
            reached: number("reached"),
            seen: number("seen").unwrap_or_default(),
            time: number("time").unwrap_or_default(),
            done: is("done"),
            rests: is("rests"),
            failed: is("failed"),
        }
    }
}

/// From where the closest ones are closest, and what to call that.
#[derive(Debug, Clone, PartialEq)]
struct Origin {
    place: [f64; 3],
    name: String,
}

/// The places that the campaign or its setting know.
fn known(open: Open, war: &War) -> BTreeSet<Address> {
    let landmarks = war.setting.landmarks.iter();
    let games = open.next_games.get();
    let places = games
        .iter()
        .filter_map(|game| game.place.parse::<Place>().ok());
    let plans = places.map(|place| place.system);
    let mut all: BTreeSet<_> = war.systems.keys().copied().chain(plans).collect();
    all.extend(landmarks.filter_map(|one| one.address));
    all.extend(with_stories(open));
    all
}

fn with_stories(open: Open) -> BTreeSet<Address> {
    open.lore.with(|lore| {
        let links = lore.iter().flat_map(|entry| &entry.links);
        let places = links.filter(|link| link.kind == LinkKind::Place);
        let places = places.filter_map(|link| link.id.parse::<Place>().ok());
        places.map(|place| place.system).collect()
    })
}

/// How well a name fits: 0 if it is the same, 1 if it only has the text in it.
fn fit(name: &str, text: &str) -> Option<u8> {
    let name = names::plain(name);
    match name == text {
        true => Some(0),
        false => name.contains(text).then_some(1),
    }
}

/// Those that fit, the best first, and of those the closest first.
fn among_known(open: Open, war: &War, asked: &Asked, wish: &Wish) -> Vec<Place> {
    let text = names::plain(&asked.name);
    let stories = with_stories(open);
    let mut found = Vec::new();
    for system in known(open, war) {
        let claims = war.systems.get(&system).map(|one| &one.claims);
        let holds = match &asked.holder[..] {
            "" => true,
            "nobody" => claims.is_none_or(|claims| claims.is_empty()),
            player => {
                claims.is_some_and(|claims| claims.values().any(|one| one.holder.player == player))
            }
        };
        let away = position(system).distance(wish.from);
        let fought = || war.games.iter().any(|one| one.place.system == system);
        let zone = || {
            war.setting
                .zone(system)
                .is_some_and(|zone| zone.name == asked.zone)
        };
        if !holds
            || wish.within.is_some_and(|within| away > within)
            || asked.story && !stories.contains(&system)
            || asked.fought && !fought()
            || !asked.zone.is_empty() && !zone()
        {
            continue;
        }
        let design = war.system(system);
        let number = design.planets.len().to_string();
        let fits = match &asked.planets[..] {
            "" => true,
            "other" => !USUAL.contains(&&number[..]),
            wanted => wanted == number,
        };
        let has = |kind| design.planets.iter().any(|one| one.kind == kind);
        if !fits || !asked.kind().is_none_or(has) {
            continue;
        }
        if text.is_empty() {
            found.push((0, away, system_of(system)));
        } else if let Some(fit) = fit(&design.name, &text) {
            found.push((fit, away, system_of(system)));
        } else if war.setting.find(&text) == Some(system) {
            // The name from before a player gave it another one.
            found.push((0, away, system_of(system)));
        } else {
            let planets = design.planets.iter().zip(1..);
            found.extend(planets.filter_map(|(planet, number)| {
                let planet = fit(&planet.name, &text)?;
                let place = Place {
                    system,
                    planet: Some(number),
                };
                Some((planet, away, place))
            }));
        }
    }
    found.sort_by(|one, other| one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)));
    found.truncate(MOST_KNOWN);
    found.into_iter().map(|(_, _, place)| place).collect()
}

/// The page of the search.
#[component]
pub fn Search() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = StoredValue::new(expect_context::<User>().id);
    Effect::new(move |_| open.set_title("Search the galaxy"));

    let query = use_query_map().get_untracked();
    let text = |key: &str| RwSignal::new(query.get(key).unwrap_or_default());
    let mark = |key: &str| RwSignal::new(query.get(key).is_some());
    let (name, holder, zone) = (text("name"), text("holder"), text("zone"));
    let (kind, planets) = (text("kind"), text("planets"));
    let (story, fought, warp) = (mark("story"), mark("fought"), mark("warp"));
    let asked = Memo::new(move |_| Asked {
        name: name.get(),
        holder: holder.get(),
        zone: zone.get(),
        kind: kind.get(),
        planets: planets.get(),
        story: story.get(),
        fought: fought.get(),
        warp: warp.get() && galaxy.war.with(|war| war.warp),
    });
    let opened = asked.with_untracked(Asked::filters) > 0;

    let stars = RwSignal::new_local(None::<Stars>);
    let finder = RwSignal::new_local(None::<Finder>);
    let news = RwSignal::new(News::default());
    let looked_from = RwSignal::new(None::<Origin>);
    let here = move || me.with_value(|me| galaxy.war.with(|war| war.traveller(me).at));
    spawn_local(async move {
        let loaded = futures::join!(load_galaxy(), load_search());
        if let Ok(loaded) = loaded.0 {
            let loaded: Stars = loaded.unchecked_into();
            let view = loaded.focus().ok().flatten().unwrap_or_default();
            if let [x, y, z, distance] = view[..]
                && distance < ABOVE
            {
                looked_from.try_set(Some(Origin {
                    place: [x, y, z],
                    name: "where you look".to_owned(),
                }));
            }
            stars.try_set(Some(loaded));
        }
        match loaded.1 {
            Ok(loaded) => _ = finder.try_set(Some(loaded.unchecked_into())),
            Err(_) => news
                .try_update(|news| news.failed = true)
                .unwrap_or_default(),
        }
    });
    let origin = Memo::new(move |_| {
        let looked_from = looked_from.get().filter(|_| !asked.get().warp);
        looked_from.unwrap_or_else(|| {
            let here = here();
            Origin {
                place: position(here).to_array(),
                name: name_of(open, system_of(here)),
            }
        })
    });
    let wish = Memo::new(move |_| {
        let asked = asked.get();
        let jumps = me.with_value(|me| galaxy.war.with(|war| war.traveller(me).jumps));
        Wish {
            name: asked.name.trim().to_owned(),
            zone: (!asked.zone.is_empty()).then(|| asked.zone.clone()),
            kind: asked.kind(),
            planets: asked.planets.parse().ok(),
            from: origin.get().place.into(),
            within: asked.warp.then(|| f64::from(jumps) * RULES.jump),
        }
    });
    let address = Memo::new(move |_| asked.with(|asked| asked.name.parse::<Place>().ok()));
    let is_empty = Memo::new(move |_| {
        asked.with(|asked| asked.name.trim().is_empty() && asked.filters() == 0)
    });
    let scans = Memo::new(move |_| {
        let asked = asked.get();
        asked.is_about_any() && !is_empty.get() && address.get().is_none()
    });

    let hear = Closure::<dyn Fn(JsValue)>::new(move |heard: JsValue| {
        news.try_set(News::read(&heard));
    });
    let hear = StoredValue::new_local(hear.into_js_value());
    let setting = Memo::new(move |_| galaxy.war.with(|war| war.setting.to_lines()));
    let start = move || {
        let Some(finder) = finder.try_get_untracked().flatten() else {
            return;
        };
        let started = match scans.get_untracked() {
            true => hear.with_value(|hear| {
                finder.find(
                    &wish.get_untracked().to_line(),
                    &setting.get_untracked(),
                    hear,
                )
            }),
            false => finder.end(),
        };
        if started.is_err() {
            news.update(|news| news.failed = true);
        }
    };
    let navigate = use_navigate();
    let waiting = StoredValue::new(None::<TimeoutHandle>);
    Effect::new(move |before: Option<()>| {
        wish.track();
        scans.track();
        setting.track();
        finder.track();
        let address = asked.with(Asked::address);
        if let Some(waiting) = waiting.get_value() {
            waiting.clear();
        }
        news.set(News::default());
        let navigate = navigate.clone();
        let go = move || {
            start();
            // The way back leads to the same search.
            if before.is_some() {
                let address = format!("{}?{address}", open.address("/galaxy/search"));
                let options = NavigateOptions {
                    replace: true,
                    scroll: false,
                    ..Default::default()
                };
                navigate(&address, options);
            }
        };
        waiting.set_value(set_timeout_with_handle(go, PAUSE).ok());
    });
    on_cleanup(move || {
        if let Some(waiting) = waiting.try_get_value().flatten() {
            waiting.clear();
        }
        if let Some(finder) = finder.try_get_untracked().flatten() {
            let _ = finder.end();
        }
    });

    let found = Memo::new(move |_| {
        if let Some(place) = address.get() {
            let there = stars.with(|stars| {
                let about = stars.as_ref()?.describe(&place.system.to_string()).ok()?;
                field(&about, "kind").as_string()
            });
            return there.map(|_| place).into_iter().collect();
        }
        let asked = asked.get();
        galaxy.war.with(|war| {
            let mut all = wish.with(|wish| among_known(open, war, &asked, wish));
            let known = known(open, war);
            let others = news.with(|news| news.found.clone());
            all.extend(
                others
                    .into_iter()
                    .filter(|one| !known.contains(&one.system)),
            );
            if is_empty.get() {
                // Those have a list of their own.
                all.retain(|place| {
                    place.system != war.home() && !war.systems.contains_key(&place.system)
                });
            }
            let from = wish.with(|wish| wish.from);
            if asked.name.trim().is_empty() {
                let away = |place: &Place| position(place.system).distance(from);
                all.sort_by(|one, other| away(one).total_cmp(&away(other)));
            } else {
                // Exact names first. The sort keeps the order of the others.
                let text = names::plain(&asked.name);
                all.sort_by_key(|place| fit(&name_of(open, *place), &text) != Some(0));
            }
            all.truncate(MOST);
            all
        })
    });
    let rows = move || {
        let war = galaxy.war.get();
        let from = wish.with(|wish| wish.from);
        let rows = found.get().into_iter().map(|place| {
            let away = far(position(place.system).distance(from));
            let zone = war.setting.zone(place.system).map(|zone| zone.name.clone());
            let what = match place.planet {
                Some(_) => name_of(open, system_of(place.system)),
                None => count(war.system(place.system).planets.len(), "planet"),
            };
            let holder = match place.planet {
                Some(_) => war.claim(place).map(|claim| claim.holder.player.clone()),
                None => war.holder(place.system).map(str::to_owned),
            };
            let about: Vec<_> = [Some(what), zone, Some(away)]
                .into_iter()
                .flatten()
                .collect();
            row(open, place, holder, about.join(" · "))
        });
        rows.collect_view()
    };
    let status = move || {
        let (news, number) = (news.get(), found.with(Vec::len));
        if address.get().is_some() {
            return match number {
                0 => "There is no star system at this address.".to_owned(),
                _ => "This is the system at that address.".to_owned(),
            };
        }
        let none = "Nothing in the galaxy fits. Try fewer filters or a shorter name.";
        if !scans.get() {
            return match number {
                _ if is_empty.get() => "The famous systems, the closest first.".to_owned(),
                0 => none.to_owned(),
                _ => format!("{} in the whole galaxy.", count(number, "place")),
            };
        }
        let origin = origin.get().name;
        match news.reached {
            _ if news.failed => "This device cannot search the whole galaxy.".to_owned(),
            _ if !news.rests => "Searching…".to_owned(),
            None if number == 0 => none.to_owned(),
            None if news.found.len() >= FOUND => format!("The closest to {origin} first."),
            None => format!("{} in the whole galaxy.", count(number, "place")),
            Some(_) if news.done => format!("The closest to {origin} first."),
            Some(reached) => format!(
                "Everything within {} of {origin} has been searched.",
                far(reached)
            ),
        }
    };
    let speed = move || {
        let news = news.get();
        let show = scans.get() && news.rests && news.seen >= 1000.0;
        show.then(|| {
            let number = match news.seen {
                many @ 1e6.. => format!("{:.0} million systems", many / 1e6),
                few => {
                    let few = js_sys::Number::from(few).to_locale_string("en");
                    format!("{} systems", String::from(few))
                }
            };
            let time = match news.time {
                ..1.0 => "less than a millisecond".to_owned(),
                short @ ..1000.0 => format!("{short:.0} milliseconds"),
                long => format!("{:.1} seconds", long / 1000.0),
            };
            view! { <p class="hint">{format!("Looked at {number} in {time}.")}</p> }
        })
    };
    let further = move |_| {
        news.update(|news| news.rests = false);
        if let Some(finder) = finder.get_untracked() {
            let _ = finder.more();
        }
    };
    let can_go_on = move || news.with(|news| news.rests && !news.done && !news.failed);

    let players = open.details.with(|details| {
        let players = details.players.iter().map(|one| {
            let name = if me.with_value(|me| *me == one.id) {
                "You".to_owned()
            } else {
                open.player(&one.id)
            };
            view! { <option value=one.id.clone()>{name}</option> }
        });
        players.collect_view()
    });
    let zones = galaxy.war.with(|war| {
        let zones = war.setting.zones.iter();
        let zones = zones
            .map(|zone| view! { <option value=zone.name.clone()>{zone.name.clone()}</option> });
        zones.collect_view()
    });
    let kinds =
        PlanetKind::ALL.map(|kind| view! { <option value=kind.label()>{kind.label()}</option> });
    let number = move || match asked.with(Asked::filters) {
        0 => "Filters".to_owned(),
        number => format!("Filters ({number})"),
    };
    let clear = move |_| {
        for text in [holder, zone, kind, planets] {
            text.set(String::new());
        }
        for mark in [story, fought, warp] {
            mark.set(false);
        }
    };
    view! {
        <article>
            <h1>"Search"</h1>
            <form class="seek-form" role="search" on:submit=move |event| event.prevent_default()>
                <div>
                    <label class="unseen" for="name">"Name or address"</label>
                    <input id="name" type="search" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="search"
                        placeholder="Name or address" bind:value=name />
                </div>
                <details open=opened>
                    <summary>{number}</summary>
                    <div class="filters">
                        <div>
                            <label for="holder">"Held by"</label>
                            <select id="holder" bind:value=holder>
                                <option value="">"Anyone or nobody"</option>
                                {players}
                                <option value="nobody">"Nobody"</option>
                            </select>
                        </div>
                        <div>
                            <label for="zone">"Zone"</label>
                            <select id="zone" bind:value=zone><option value="">"Any"</option>{zones}</select>
                        </div>
                        <div>
                            <label for="kind">"With a planet that is a"</label>
                            <select id="kind" bind:value=kind><option value="">"Any type"</option>{kinds.collect_view()}</select>
                        </div>
                        <div>
                            <label for="planets">"Number of planets"</label>
                            <select id="planets" bind:value=planets>
                                <option value="">"Any"</option>
                                {USUAL.map(|number| view! { <option value=number>{number}</option> }).collect_view()}
                                <option value="other">"Another number"</option>
                            </select>
                        </div>
                        <label class="choice"><input type="checkbox" bind:checked=story /><span>"Has a story"</span></label>
                        <label class="choice"><input type="checkbox" bind:checked=fought /><span>"Someone has fought there"</span></label>
                        <Show when=move || galaxy.war.with(|war| war.warp)>
                            <label class="choice"><input type="checkbox" bind:checked=warp /><span>"Within my warp range"</span></label>
                        </Show>
                    </div>
                    <Show when=move || asked.with(|asked| asked.filters() > 0)>
                        <div class="doit"><button type="button" class="quiet" on:click=clear>"Clear the filters"</button></div>
                    </Show>
                </details>
            </form>
            <Show when=move || is_empty.get()>
                <h2>"Systems of this campaign"</h2>
                <Systems />
            </Show>
            <p role="status">{status}</p>
            <ul>{rows}</ul>
            {speed}
            <Show when=can_go_on>
                <div class="doit"><button type="button" class="quiet" on:click=further>"Search further"</button></div>
            </Show>
        </article>
    }
}
