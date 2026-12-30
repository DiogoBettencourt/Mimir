//! The view next to the pages: the galaxy, and the planets of a system once the view is close
//! enough. The galaxy is drawn by the `galaxy` crate, and planets by `map3d`.

use super::{Star, act, address_of, colour, name_of, replay, system_of};
use crate::campaign::{Open, PHONE};
use crate::components::{BACK, Icon, SEARCH};
pub use crate::map3d::field;
use crate::map3d::{Map3d, load_map, wants_calm};
use ::galaxy::address::Address;
use ::galaxy::orrery;
use ::galaxy::place::Place;
use ::galaxy::replay::{Moment, Turn, battlefields};
use ::galaxy::setting::Setting;
use ::galaxy::war::{Deed, Fought};
use js_sys::Reflect;
use leptos::ev::Custom;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use serde_json::json;
use shared::{Battle, Ships, User};
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};

#[wasm_bindgen]
extern "C" {
    /// What `load` in galaxy/load.js returns.
    #[derive(Clone)]
    pub type Stars;

    /// In index.html.
    #[wasm_bindgen(js_name = loadGalaxy, catch)]
    pub async fn load_galaxy() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn open(this: &Stars, place: &web_sys::Element, calm: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn pause(this: &Stars) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn resume(this: &Stars) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setInsets)]
    fn set_insets(
        this: &Stars,
        top: f32,
        right: f32,
        bottom: f32,
        left: f32,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setMarks)]
    fn set_marks(this: &Stars, marks: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn visit(this: &Stars, address: &str) -> Result<bool, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn stage(this: &Stars, systems: &str, colours: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn act(
        this: &Stars,
        held: &str,
        battle: &str,
        winner: usize,
        loser: usize,
        before: i32,
        wait: f64,
        force: f32,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn float(this: &Stars, on: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn home(this: &Stars) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = setSetting)]
    fn set_setting(this: &Stars, setting: &str, zoned: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn closest(this: &Stars, east: f64, south: f64) -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn measure(this: &Stars) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn describe(this: &Stars, address: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn focus(this: &Stars) -> Result<Option<Vec<f64>>, JsValue>;
}

/// How long the planet designer waits before it draws a change, because each one needs new ground.
const PAUSE: Duration = Duration::from_millis(120);

/// How wide the list of stars to choose from is, in CSS pixels, as in style.css.
const OFFER: f64 = 220.0;

/// The ships of a kill team.
fn ships(open: Open, team: &str) -> Ships {
    open.team(team).map(|team| team.ships).unwrap_or_default()
}

#[component]
pub fn Sky(shown: Memo<bool>) -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let (stars_place, planets_place) = (NodeRef::<html::Div>::new(), NodeRef::<html::Div>::new());
    let names = NodeRef::<html::Div>::new();
    let stars = RwSignal::new_local(None::<Stars>);
    let planets = RwSignal::new_local(None::<Map3d>);
    let (stars_ready, planets_ready) = (RwSignal::new(false), RwSignal::new(false));
    let flat = galaxy.flat;
    let system = Memo::new(move |_| galaxy.place.get().map(|place| place.system));
    let planet = Memo::new(move |_| galaxy.place.get().and_then(|place| place.planet));
    let inside = Memo::new(move |_| galaxy.inside.get() && system.get().is_some());

    // Whoever went somewhere can come back.
    Effect::new(move |_| {
        if system.get().is_some() {
            galaxy.away.set(true);
        }
    });
    let moved = move |_| galaxy.away.set(true);
    let dragged = move |event: web_sys::PointerEvent| {
        if event.buttons() != 0 {
            galaxy.away.set(true);
        }
    };

    // Another system starts among the stars, and the page of a planet at the planet.
    Effect::new(move |before: Option<Option<Address>>| {
        let system = system.get();
        let planet = planet.get();
        if planet.is_some() {
            galaxy.inside.set(true);
        } else if before.is_some_and(|before| before != system) {
            galaxy.inside.set(false);
        }
        system
    });

    // The stars that a finger could mean, and where it was.
    let offered = RwSignal::new((Vec::<Address>::new(), [0.0; 2]));
    let navigate = use_navigate();
    let to = navigate.clone();
    let of_stars = window_event_listener(
        Custom::new("galaxy"),
        move |event: web_sys::CustomEvent| {
            let detail = event.detail();
            let address = field(&detail, "address")
                .as_string()
                .and_then(|text| text.parse::<Address>().ok());
            match field(&detail, "type").as_string().as_deref() {
                Some("ready") => stars_ready.set(true),
                // The page led there itself if it is open already.
                Some("selected")
                    if address != system.get_untracked() && !galaxy.inside.get_untracked() =>
                {
                    match address {
                        Some(address) => {
                            to(&address_of(open, system_of(address)), Default::default())
                        }
                        None => to(&open.address(""), Default::default()),
                    }
                }
                Some("offered") => {
                    let read = |one: JsValue| one.as_string()?.parse::<Address>().ok();
                    let addresses = field(&detail, "addresses").unchecked_into::<js_sys::Array>();
                    let place = ["x", "y"].map(|axis| field(&detail, axis).as_f64());
                    let place = place.map(Option::unwrap_or_default);
                    offered.set((addresses.iter().filter_map(read).collect(), place));
                }
                Some("entered") => galaxy.inside.set(true),
                Some("tapped") if !galaxy.ended.get_untracked() => {
                    galaxy.playing.update(|playing| *playing = !*playing);
                }
                Some("failed") => flat.set(true),
                Some("measured") => {
                    let passes = field(&detail, "passes");
                    let speed = |index: u32, name: &str| {
                        field(&Reflect::get_u32(&passes, index).unwrap_or_default(), name)
                            .as_f64()
                            .unwrap_or(1.0)
                    };
                    galaxy.measured.set(format!(
                    "{:.0} frames per second at {}×{}, {:.0} during the slowest 1%, {:.1} ms of the processor per frame. {:.0} frames per second with far fewer pixels.",
                    1000.0 / speed(0, "frame"), speed(0, "width"), speed(0, "height"),
                    1000.0 / speed(0, "slowest"), speed(0, "work"), 1000.0 / speed(1, "frame"),
                ));
                }
                _ => {}
            }
        },
    );
    let of_planets =
        window_event_listener(Custom::new("map3d"), move |event: web_sys::CustomEvent| {
            let detail = event.detail();
            let kind = field(&detail, "type").as_string().unwrap_or_default();
            let index = field(&detail, "index").as_f64().map(|index| index as usize);
            let Some(system) = system.get_untracked() else {
                return;
            };
            match kind.as_str() {
                "ready" => planets_ready.set(true),
                "failed" => flat.set(true),
                "selected" | "deselected" if galaxy.draft.with_untracked(Option::is_some) => {
                    galaxy.working_on.set(index);
                }
                "selected" => {
                    let planet = index.map(|index| index as u8 + 1);
                    navigate(
                        &address_of(open, Place { system, planet }),
                        Default::default(),
                    );
                }
                "deselected" => navigate(&address_of(open, system_of(system)), Default::default()),
                _ => {}
            }
        });
    on_cleanup(move || {
        of_stars.remove();
        of_planets.remove();
        if let Some(Some(stars)) = stars.try_get_untracked() {
            let _ = stars.pause();
        }
        if let Some(Some(planets)) = planets.try_get_untracked() {
            let _ = planets.pause();
        }
    });

    Effect::new(move |_| {
        spawn_local(async move {
            let _ = match load_galaxy().await {
                Ok(loaded) => stars.try_set(Some(loaded.unchecked_into())).map(|_| ()),
                Err(_) => flat.try_set(true).map(|_| ()),
            };
        });
    });
    // Planets only once someone looks at them.
    Effect::new(move |_| {
        if inside.get() && planets.with_untracked(Option::is_none) {
            spawn_local(async move {
                let _ = match load_map().await {
                    Ok(loaded) => planets.try_set(Some(loaded.unchecked_into())).map(|_| ()),
                    Err(_) => flat.try_set(true).map(|_| ()),
                };
            });
        }
    });

    let opened = RwSignal::new(false);
    Effect::new(move |_| {
        let (Some(stars), Some(place)) = (stars.get(), stars_place.get()) else {
            return;
        };
        let [top, right, bottom, left] = covered(open);
        match stars
            .open(&place, wants_calm())
            .and_then(|()| stars.set_insets(top, right, bottom, left))
        {
            Ok(()) => opened.set(true),
            Err(_) => flat.set(true),
        }
    });
    // Before the names of anything.
    let setting = Memo::new(move |_| {
        let setting = galaxy.war.with(|war| war.setting.clone());
        setting.to_lines()
    });
    Effect::new(move |_| {
        let (setting, zoned) = (setting.get(), galaxy.zoned.get());
        if let (true, Some(stars)) = (opened.get(), stars.get_untracked()) {
            let _ = stars.set_setting(&setting, zoned);
        }
    });
    Effect::new(move |_| {
        let (Some(text), true) = (galaxy.import.get(), opened.get()) else {
            return;
        };
        galaxy.import.set(None);
        let Some(stars) = stars.get_untracked() else {
            return;
        };
        let wrong = |why| format!("This is not the file of a setting: {why}.");
        let setting = serde_json::from_str::<Setting>(&text).map_err(wrong);
        let setting = setting.and_then(|setting| {
            setting.settled(|at| {
                let found = stars.closest(at.x.into(), at.y.into()).ok()??;
                found.parse().ok()
            })
        });
        match setting {
            Ok(setting) => {
                let deed = Deed::Setting {
                    setting: Some(Box::new(setting)),
                };
                act(open, galaxy.importing, deed, move || galaxy.home.notify());
            }
            Err(why) => galaxy.importing.fail(why),
        }
    });
    let visit = move |system: Address| {
        let Some(stars) = stars.get_untracked() else {
            return;
        };
        let address = system.to_string();
        let _ = stars.visit(&address);
        let about = stars.describe(&address).unwrap_or_default();
        let kind = field(&about, "kind").as_string();
        galaxy.star.set(Some(Star {
            address: system,
            kind,
        }));
    };
    Effect::new(move |_| {
        if let (true, Some(system)) = (opened.get(), system.get()) {
            visit(system);
        }
    });
    // Flies out again, so that the star does not open at once.
    Effect::new(move |before: Option<bool>| {
        let inside = inside.get();
        if let (Some(true), false, Some(system)) = (before, inside, system.get_untracked()) {
            visit(system);
        }
        inside
    });
    Effect::new(move |_| {
        let (inside, shown, opened) = (inside.get(), shown.get(), opened.get());
        if let (Some(stars), true) = (stars.get_untracked(), opened) {
            let _ = if inside || !shown {
                stars.pause()
            } else {
                stars.resume()
            };
        }
    });
    Effect::new(move |before: Option<()>| {
        galaxy.home.track();
        if let (true, Some(stars)) = (before.is_some(), stars.get_untracked()) {
            galaxy.inside.set(false);
            let _ = stars.home();
            galaxy.away.set(false);
        }
    });
    Effect::new(move |before: Option<()>| {
        galaxy.measure.track();
        if let (true, Some(stars)) = (before.is_some(), stars.get_untracked()) {
            galaxy.inside.set(false);
            galaxy
                .measured
                .set("Measuring. Keep the view in sight for about 15 seconds.".to_owned());
            let _ = stars.measure();
        }
    });

    // Where players fight next, with their colours.
    let plans = Memo::new(move |_| {
        let games = open.next_games.get().into_iter();
        let plans = games.filter_map(|game| {
            let place = game.place.parse::<Place>().ok()?;
            Some((
                place,
                [game.player_a_id, game.player_b_id].map(|player| colour(open, &player)),
                [game.team_a_id, game.team_b_id].map(|team| ships(open, &team)),
            ))
        });
        plans.collect::<Vec<_>>()
    });

    // What players hold, where they fight next, and where the player is.
    let me = expect_context::<User>().id;
    let marks = Memo::new(move |_| {
        if galaxy.replaying.get() {
            return replayed(open).to_string();
        }
        let war = galaxy.war.get();
        let planned: Vec<_> =
            plans.with(|plans| plans.iter().map(|(place, ..)| place.system).collect());
        let mut places: Vec<Address> = war.systems.keys().copied().collect();
        places.extend(&planned);
        let at = war.warp.then(|| war.traveller(&me).at);
        places.extend(at);
        places.sort_unstable();
        places.dedup();
        let marks = places.into_iter().map(|system| {
            let holder = war.holder(system).map(|player| colour(open, player));
            let mut name = name_of(open, system_of(system));
            if planned.contains(&system) {
                name += " · next game";
            } else if at == Some(system) {
                name += " · you are here";
            }
            json!({ "address": system.to_string(), "name": name, "colour": holder.unwrap_or("#f3eee6") })
        });
        serde_json::Value::from_iter(marks).to_string()
    });
    Effect::new(move |_| {
        let marks = marks.get();
        if let (true, Some(stars)) = (opened.get(), stars.get_untracked()) {
            let _ = stars.set_marks(&js_sys::JSON::parse(&marks).unwrap_or_default());
        }
    });

    let cover = move || {
        let [top, right, bottom, left] = covered(open);
        if let Some(stars) = stars.get_untracked() {
            let _ = stars.set_insets(top, right, bottom, left);
        }
        if let Some(planets) = planets.get_untracked() {
            let _ = planets.set_insets(top, right, bottom, left);
        }
    };
    let resized = window_event_listener(leptos::ev::resize, move |_| cover());
    on_cleanup(move || resized.remove());
    // The first result brings the timeline, and the replay covers more. It flies right after this.
    let has_timeline = Memo::new(move |_| timeline(open));
    Effect::new(move |before: Option<()>| {
        has_timeline.track();
        galaxy.replaying.track();
        galaxy.ended.track();
        if before.is_some() {
            cover();
        }
    });

    // The replay takes over the view of the stars: first where the war is and who fights, then who
    // holds what after each game.
    let cast = Memo::new(move |_| {
        galaxy.replaying.get().then(|| {
            let systems = galaxy.war.with(|war| {
                let systems = battlefields(&war.games).into_iter();
                let systems = systems.map(|system| orrery::write(system, &war.system(system)));
                systems.collect::<Vec<_>>()
            });
            let players = open.details.with(|details| details.players.clone());
            let colours: Vec<_> = players.iter().map(|one| colour(open, &one.id)).collect();
            let players: Vec<_> = players.into_iter().map(|one| one.id).collect();
            (systems.join(" "), colours.join(" "), players)
        })
    });
    let on_stage = StoredValue::new(false);
    Effect::new(move |_| {
        let cast = cast.get();
        let (true, Some(stars)) = (opened.get(), stars.get_untracked()) else {
            return;
        };
        if cast.is_some() || on_stage.get_value() {
            let (systems, colours, _) = cast.clone().unwrap_or_default();
            let _ = stars.stage(&systems, &colours);
        }
        on_stage.set_value(cast.is_some());
    });
    Effect::new(move |_| {
        let (true, Some(stars), Some((_, _, players))) =
            (opened.get(), stars.get_untracked(), cast.get())
        else {
            return;
        };
        let of = |player: &str| {
            let place = players.iter().position(|one| one == player);
            place.unwrap_or_default()
        };
        galaxy.war.with(|war| {
            let step = galaxy.step.get();
            let moment = Moment::after(&war.games[..step]);
            let held = moment
                .planets()
                .map(|(place, side)| format!("{place}={}", of(&side.player)));
            let held: Vec<_> = held.collect();
            let game = step.checked_sub(1).filter(|_| !galaxy.ended.get());
            let Some(game) = game else {
                let _ = stars.act(&held.join(" "), "", 0, 0, -1, 0.0, 0.0);
                return;
            };
            let fought = &war.games[game];
            let beat = galaxy.beats.with(|beats| beats[game].clone());
            let force = match beat.turn {
                Some(Turn::Falls | Turn::Out(_)) => 1.0,
                Some(_) => 0.85,
                _ if fought.taken => 0.5,
                _ => 0.3,
            };
            let winner = usize::from(fought.winner.unwrap_or_default());
            let [winner, loser] = [winner, 1 - winner].map(|side| of(&fought.sides[side].player));
            let before = fought.before.as_ref();
            let before = before.map_or(-1, |holder| of(&holder.player) as i32);
            let (held, planet) = (held.join(" "), fought.place.to_string());
            let _ = stars.act(&held, &planet, winner, loser, before, beat.meets, force);
        });
    });
    Effect::new(move |_| {
        let on = galaxy.playing.get();
        if let (true, Some(stars)) = (opened.get(), stars.get_untracked()) {
            let _ = stars.float(on);
        }
    });
    Effect::new(move |_| {
        galaxy.ready.set(stars_ready.get());
    });

    // The planets, as they are or as a player is building them. The names do not change the picture.
    let design = Memo::new(move |_| {
        let system = system.get()?;
        let draft = galaxy.draft.get();
        Some(draft.unwrap_or_else(|| galaxy.war.with(|war| war.system(system))))
    });
    let picture = Memo::new(move |_| {
        if !inside.get() {
            return None;
        }
        let mut design = design.get()?;
        design
            .planets
            .iter_mut()
            .for_each(|planet| planet.name.clear());
        Some((system.get()?, serde_json::to_string(&design.map()).ok()?))
    });
    let focus = Memo::new(move |_| match galaxy.draft.with(Option::is_some) {
        true => galaxy.working_on.get(),
        false => planet.get().map(|planet| usize::from(planet) - 1),
    });
    let measure_names = move || {
        if let (Some(Some(planets)), Some(Some(names))) =
            (planets.try_get_untracked(), names.try_get_untracked())
        {
            let _ = planets.set_names(&names);
        }
    };
    // Both sides fight over the planet of their next game, until there is another plan. In the
    // replay, it is the game that shows.
    let fights = move || match galaxy.replaying.get() {
        false => plans.get(),
        true => galaxy.war.with(|war| {
            let game = galaxy.step.get().checked_sub(1);
            let game = game.and_then(|game| war.games.get(game));
            let sides = |game: &Fought| {
                let report = replay::report(open, game);
                // The report can name the players in the other order.
                let team = |player: &str| {
                    let report = report.as_ref()?;
                    let first = report.player_a_id == player;
                    Some(if first {
                        &report.team_a_id
                    } else {
                        &report.team_b_id
                    })
                };
                let players = game.sides.each_ref().map(|one| &one.player);
                let fleets = players.map(|one| team(one).map(|team| ships(open, team)));
                (
                    game.place,
                    players.map(|one| colour(open, one)),
                    fleets.map(Option::unwrap_or_default),
                )
            };
            game.map(sides).into_iter().collect()
        }),
    };
    let wars = move || {
        let system = system.get();
        let wars = fights().into_iter().filter_map(|(place, colours, ships)| {
            let planet = place.planet.filter(|_| Some(place.system) == system)?;
            Some(json!({ "planet": planet - 1, "colours": colours, "ships": ships }))
        });
        let wars = serde_json::Value::from_iter(wars).to_string();
        js_sys::JSON::parse(&wars).unwrap_or_default()
    };
    // The star has the colour that it has in the galaxy.
    let light_of = move |system: Address| {
        let stars = stars.try_get_untracked().flatten()?;
        let about = stars.describe(&system.to_string()).ok()?;
        let heat = field(&about, "heat").as_f64()?;
        Some(::galaxy::kind::colour(heat as f32))
    };
    let shine = move |planets: &Map3d, system: Address| match light_of(system) {
        Some([red, green, blue]) => planets.set_star(red, green, blue),
        None => Ok(()),
    };
    // The planets can be there before the galaxy, which knows the colour.
    Effect::new(move |_| {
        if let (true, Some(planets), Some(system)) = (
            opened.get(),
            planets.get_untracked(),
            system.get_untracked(),
        ) {
            let _ = shine(&planets, system);
        }
    });
    let drawn = StoredValue::new(None::<(Address, bool)>);
    let show = move || {
        let (Some(planets), Some(place), Some((system, map))) = (
            planets.try_get_untracked().flatten(),
            planets_place.try_get_untracked().flatten(),
            picture.try_get_untracked().flatten(),
        ) else {
            return;
        };
        let building = galaxy.draft.with_untracked(Option::is_some);
        drawn.set_value(Some((system, building)));
        let [top, right, bottom, left] = covered(open);
        // While a player builds, planets stay where they are, and nothing has to fly.
        let shown = planets
            .open(&place, &map, building || wants_calm())
            .and_then(|()| planets.set_insets(top, right, bottom, left))
            .and_then(|()| shine(&planets, system))
            .and_then(|()| planets.set_wars(&untrack(wars)))
            .and_then(|()| planets.select_planet(focus.get_untracked()));
        match shown {
            Ok(()) => request_animation_frame(measure_names),
            Err(_) => flat.set(true),
        }
    };
    let waiting = StoredValue::new(None::<TimeoutHandle>);
    Effect::new(move |_| {
        let picture = picture.get();
        let there = planets.with(Option::is_some) && planets_place.get().is_some();
        if let Some(waiting) = waiting.get_value() {
            waiting.clear();
        }
        let Some((system, _)) = picture.filter(|_| there) else {
            drawn.set_value(None);
            planets_ready.set(false);
            if let Some(planets) = planets.get_untracked() {
                let _ = planets.pause();
            }
            return;
        };
        let building = galaxy.draft.with_untracked(Option::is_some);
        if drawn.get_value() == Some((system, building)) {
            waiting.set_value(set_timeout_with_handle(show, PAUSE).ok());
        } else {
            planets_ready.set(false);
            show();
        }
    });
    Effect::new(move |_| {
        let focus = focus.get();
        if let Some(planets) = planets.get_untracked() {
            let _ = planets.select_planet(focus);
        }
    });
    Effect::new(move |_| {
        let wars = wars();
        if let (true, Some(planets)) = (inside.get_untracked(), planets.get_untracked()) {
            let _ = planets.set_wars(&wars);
        }
    });
    Effect::new(move |_| {
        let shown = shown.get();
        if let (true, Some(planets)) = (inside.get_untracked(), planets.get_untracked()) {
            let _ = if shown {
                planets.resume()
            } else {
                planets.pause()
            };
            measure_names();
        }
    });
    let labels = move || {
        let system = system.get();
        let planets = design
            .get()
            .map(|design| design.planets)
            .unwrap_or_default();
        let labels = planets.into_iter().zip(1..).map(|(planet, number)| {
            let holder = galaxy.war.with(|war| {
                let place = Place {
                    system: system?,
                    planet: Some(number),
                };
                war.claim(place).map(|claim| claim.holder.player.clone())
            });
            let next = plans.with(|plans| {
                let here =
                    |place: &Place| Some(place.system) == system && place.planet == Some(number);
                plans.iter().any(|(place, ..)| here(place))
            });
            view! {
                <span class="label">
                    <super::Flag of=holder />
                    <span>{planet.name}</span>
                    {next.then(|| view! { <b>"Next game"</b> })}
                </span>
            }
        });
        let labels = labels.collect_view();
        request_animation_frame(measure_names);
        labels
    };
    let offer = move || {
        let (addresses, [x, y]) = offered.get();
        let place = stars_place.get_untracked()?;
        if addresses.is_empty() || inside.get() {
            return None;
        }
        // On the side of the finger that has more room.
        let (width, height) = (
            f64::from(place.client_width()),
            f64::from(place.client_height()),
        );
        let left = format!(
            "{}px",
            (x - OFFER / 2.0).clamp(8.0, (width - OFFER - 8.0).max(8.0))
        );
        let below = y < height / 2.0;
        let top = below.then(|| format!("{}px", y + 30.0));
        let bottom = (!below).then(|| format!("{}px", height - y + 30.0));
        let rows = addresses.into_iter().map(|address| {
            let about = stars.with_untracked(|stars| {
                let about = stars.as_ref()?.describe(&address.to_string()).ok()?;
                field(&about, "kind").as_string()
            });
            let holder = galaxy.war.with(|war| war.holder(address).map(str::to_owned));
            view! {
                <li>
                    <crate::components::A href=address_of(open, system_of(address))>
                        <super::Flag of=holder />
                        <span><b>{name_of(open, system_of(address))}</b><small>{about}</small></span>
                    </crate::components::A>
                </li>
            }
        });
        let rows = rows.collect_view();
        Some(view! {
            <div class="offer" role="group" aria-label="Which star?" style:left=left style:top=top style:bottom=bottom>
                <ul>{rows}</ul>
            </div>
        })
    };
    let leave = move |_| galaxy.inside.set(false);
    // On the page of a planet, the way back leads to the page of the system first.
    let whole =
        move || inside.get() && planet.get().is_none() && galaxy.draft.with(Option::is_none);
    let up = move || {
        planet
            .get()
            .and(system.get())
            .filter(|_| galaxy.draft.with(Option::is_none))
    };
    view! {
        <div class="sky galaxy" class:ready=move || stars_ready.get() && !inside.get() node_ref=stars_place on:wheel=moved on:pointermove=dragged></div>
        <div class="sky" class:ready=move || inside.get() && planets_ready.get() class:away=move || !inside.get() node_ref=planets_place></div>
        <div class="names" class:away=move || !inside.get() aria-hidden="true" node_ref=names>{labels}</div>
        {offer}
        <Show when=move || !inside.get() && !galaxy.seeking.get() && !galaxy.replaying.get()>
            <crate::components::A href=open.address("/galaxy/search") attr:class="all seek"><Icon path=SEARCH />"Search"</crate::components::A>
        </Show>
        <Show when=move || galaxy.at_home.get() && galaxy.away.get() && !flat.get()>
            <button type="button" class="all" on:click=move |_| galaxy.home.notify()><Icon path=BACK />"The whole galaxy"</button>
        </Show>
        <Show when=whole><button type="button" class="all" on:click=leave><Icon path=BACK />"Back to the stars"</button></Show>
        {move || up().map(|system| view! {
            <crate::components::A href=address_of(open, system_of(system)) attr:class="all"><Icon path=BACK />"The whole system"</crate::components::A>
        })}
        <Show when=move || flat.get() || !(if inside.get() { planets_ready.get() } else { stars_ready.get() })>
            <p class="wait" role="status">{move || match flat.get() {
                true => "This device cannot show the galaxy in 3D. The pages next to this lead everywhere too.",
                false if inside.get() => "Loading the planets…",
                false => "Loading the galaxy…",
            }}</p>
        </Show>
    }
}

/// The systems of the replay, with who held their planets. The game that shows does not count yet,
/// because the view is among the planets when it is decided.
fn replayed(open: Open) -> serde_json::Value {
    let galaxy = open.galaxy;
    galaxy.war.with(|war| {
        let step = galaxy.step.get();
        let past = step.saturating_sub(usize::from(!galaxy.ended.get()));
        let moment = Moment::after(&war.games[..past]);
        let systems = battlefields(&war.games).into_iter();
        let marks = systems.map(|system| {
            let design = war.system(system);
            let numbers = 1..=design.planets.len() as u8;
            let planets = numbers.map(|number| {
                let planet = Some(number);
                let holder = moment.planet(Place { system, planet });
                holder.map(|holder| colour(open, &holder.player))
            });
            json!({
                "address": system.to_string(), "name": design.name,
                "colour": moment.whole(system, design.planets.len()).map(|player| colour(open, player)),
                "planets": planets.collect::<Vec<_>>(),
            })
        });
        serde_json::Value::from_iter(marks)
    })
}

/// How much of each edge something else covers: the header, and on a wide screen the fade into the
/// page next to it and the timeline below.
fn covered(open: Open) -> [f32; 4] {
    let width = window().inner_width().ok().and_then(|width| width.as_f64());
    let galaxy = open.galaxy;
    let replaying = galaxy.replaying.get_untracked();
    let ended = galaxy.ended.get_untracked();
    match width.unwrap_or_default() {
        // The last picture has more words.
        _ if replaying && ended && open.narrow.get_untracked() => [150.0, 0.0, 350.0, 0.0],
        _ if replaying && open.narrow.get_untracked() => [120.0, 0.0, 220.0, 0.0],
        _ if replaying && ended => [190.0, 0.0, 260.0, 0.0],
        _ if replaying => [130.0, 0.0, 170.0, 0.0],
        _ if open.narrow.get_untracked() => [56.0, 0.0, 16.0, 0.0],
        0.0..=PHONE => [56.0, 0.0, 16.0, 0.0],
        0.0..=1100.0 => [72.0, 16.0, 20.0, 0.0],
        _ if untrack(|| timeline(open)) => [72.0, 70.0, 130.0, 0.0],
        _ => [72.0, 70.0, 20.0, 0.0],
    }
}

/// Whether the timeline shows: there are games, and the replay does not tell of them already.
fn timeline(open: Open) -> bool {
    !open.galaxy.replaying.get()
        && open
            .battles
            .with(|battles| battles.iter().any(Battle::is_confirmed))
}
