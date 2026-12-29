//! Shaping what a player holds: a planet, or a whole system. The view next to the page shows every
//! change.

use super::{act, address_of, name_of, system_of};
use crate::campaign::Open;
use crate::components::Sending;
use crate::planets::Missing;
use ::galaxy::address::Address;
use ::galaxy::place::Place;
use ::galaxy::planets::{DISTANCE, Design, FEWEST, LONGEST_NAME, MOST, RADIUS, StarSystem};
use ::galaxy::war::Deed;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use shared::{PlanetKind, User};

/// The 3D map takes the look from how often this fits into the seed, and how the ground is turned
/// from the rest.
const GROUNDS: u32 = 2000;

#[component]
pub fn Build() -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let me = StoredValue::new(expect_context::<User>().id);
    move || {
        let Some(place) = galaxy.place.get() else {
            return view! { <Missing what="star system" galaxy=true /> }.into_any();
        };
        // Not again when something changes, because that would throw away what the player did.
        let allowed = me.with_value(|me| {
            galaxy.war.with_untracked(|war| match place.planet {
                Some(_) => war.can_design(me, place),
                None => war.can_build(me, place.system),
            })
        });
        let name = untrack(|| name_of(open, place));
        let title = format!("Change {name}");
        let heading = title.clone();
        Effect::new(move |_| open.set_title(&title));
        if let Err(why) = allowed {
            return view! { <article><h1>{heading}</h1><p class="lead">{why}</p></article> }
                .into_any();
        }
        galaxy.draft.set(Some(
            galaxy.war.with_untracked(|war| war.system(place.system)),
        ));
        galaxy
            .working_on
            .set(place.planet.map(|planet| usize::from(planet) - 1));
        galaxy.inside.set(true);
        on_cleanup(move || {
            galaxy.draft.set(None);
            galaxy.working_on.set(None);
        });
        view! {
            <article>
                <h1>{heading}</h1>
                {match place.planet {
                    Some(_) => view! { <PlanetForm place /> }.into_any(),
                    None => view! { <SystemForm system=place.system /> }.into_any(),
                }}
            </article>
        }
        .into_any()
    }
}

/// Reads and changes one planet of the draft.
#[derive(Clone, Copy)]
struct Draft {
    draft: RwSignal<Option<StarSystem>>,
    index: usize,
}

impl Draft {
    fn get<T: Default>(self, read: impl FnOnce(&Design) -> T) -> T {
        self.draft.with(|draft| {
            let planet = draft
                .as_ref()
                .and_then(|draft| draft.planets.get(self.index));
            planet.map(read).unwrap_or_default()
        })
    }

    fn change(self, change: impl FnOnce(&mut Design)) {
        self.draft.update(|draft| {
            let planets = draft.as_mut().map(|draft| &mut draft.planets);
            if let Some(planet) = planets.and_then(|planets| planets.get_mut(self.index)) {
                change(planet);
            }
        });
    }

    fn slider(
        self,
        id: &'static str,
        label: &'static str,
        (low, high): (f32, f32),
        step: f32,
        read: fn(&Design) -> f32,
        write: fn(&mut Design, f32),
    ) -> impl IntoView {
        view! {
            <div class="field">
                <label for=id>{label}</label>
                <input id=id type="range" min=low max=high step=step prop:value=move || self.get(read).to_string()
                    on:input:target=move |event| {
                        if let Ok(value) = event.target().value().parse() {
                            self.change(|planet| write(planet, value));
                        }
                    } />
            </div>
        }
    }
}

/// Why the draft cannot be saved: planets that would touch.
fn touching(draft: RwSignal<Option<StarSystem>>) -> Memo<Option<String>> {
    Memo::new(move |_| {
        draft.with(|draft| {
            let draft = draft.as_ref()?;
            let (one, other) = draft.touching()?;
            let [one, other] = [one, other].map(|index| &draft.planets[index].name);
            Some(format!(
                "{one} and {other} would touch as they pass each other. Make one smaller, or move it.",
            ))
        })
    })
}

#[component]
fn End(form: Sending, wrong: Memo<Option<String>>, again: Callback<()>) -> impl IntoView {
    view! {
        {move || wrong.get().map(|why| view! { <p class="wrong" role="alert">{why}</p> })}
        {form.problem()}
        <div class="doit">
            <button type="submit" class="main" disabled=move || form.busy.get() || wrong.with(Option::is_some)>"Save"</button>
            <button type="button" class="quiet" on:click=move |_| again.run(())>"As it was at the start"</button>
        </div>
    }
}

/// Changes a planet that the player holds.
#[component]
fn PlanetForm(place: Place) -> impl IntoView {
    let open = expect_context::<Open>();
    let draft = open.galaxy.draft;
    let index = usize::from(place.planet.unwrap_or(1)) - 1;
    let planet = Draft { draft, index };
    let kind = move || {
        let kind = planet.get(|planet| Some(planet.kind));
        let place = PlanetKind::ALL.iter().position(|one| Some(*one) == kind);
        place.unwrap_or_default().to_string()
    };
    let kinds = PlanetKind::ALL.iter().enumerate();
    let kinds = kinds
        .map(|(place, kind)| view! { <option value=place.to_string()>{kind.label()}</option> })
        .collect_view();
    // Its name, look and size as the seed made them. Where it is belongs to the system.
    let again = Callback::new(move |()| {
        if let Some(first) = open
            .galaxy
            .war
            .with_untracked(|war| war.setting.system(place.system))
            .planets
            .into_iter()
            .nth(index)
        {
            planet.change(|planet| {
                *planet = Design {
                    distance: planet.distance,
                    angle: planet.angle,
                    ..first
                };
            });
        }
    });
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let Some(design) = untrack(|| planet.get(|planet| Some(planet.clone()))) else {
            return;
        };
        let deed = Deed::Design {
            place,
            name: design.name,
            kind: design.kind,
            seed: design.seed,
            radius: design.radius,
        };
        let navigate = navigate.clone();
        act(open, form, deed, move || {
            navigate(&address_of(open, place), Default::default())
        });
    };
    view! {
        <p class="lead">"You hold this planet, so you decide what it is like. The 3D view shows every change."</p>
        <form on:submit=save>
            <div class="field">
                <label for="name">"Name"</label>
                <input id="name" required autocomplete="off" maxlength=LONGEST_NAME.to_string()
                    prop:value=move || planet.get(|planet| planet.name.clone())
                    on:input:target=move |event| planet.change(|planet| planet.name = event.target().value()) />
            </div>
            <div class="field">
                <label for="kind">"Type"</label>
                <select id="kind" prop:value=kind on:change:target=move |event| {
                    let place: usize = event.target().value().parse().unwrap_or_default();
                    planet.change(|planet| planet.kind = PlanetKind::ALL[place % PlanetKind::ALL.len()]);
                }>{kinds}</select>
            </div>
            <button type="button" class="quiet" on:click=move |_| planet.change(|planet| planet.seed = planet.seed.wrapping_add(GROUNDS))>"Another look"</button>
            {planet.slider("turn", "Which side shows", (0.0, (GROUNDS - 10) as f32), 10.0,
                |planet| (planet.seed % GROUNDS) as f32,
                |planet, value| planet.seed = planet.seed / GROUNDS * GROUNDS + value as u32 % GROUNDS)}
            {planet.slider("size", "Size", RADIUS, 0.05, |planet| planet.radius, |planet, value| planet.radius = value)}
            <End form wrong=touching(draft) again />
        </form>
    }
}

/// Changes a system that the player holds.
#[component]
fn SystemForm(system: Address) -> impl IntoView {
    let open = expect_context::<Open>();
    let galaxy = open.galaxy;
    let (draft, working_on) = (galaxy.draft, galaxy.working_on);
    let me = expect_context::<User>().id;
    let read = move || draft.get().unwrap_or_else(|| StarSystem::at(system));
    let number =
        Memo::new(move |_| draft.with(|draft| draft.as_ref().map_or(0, |one| one.planets.len())));
    // What the rules allow: the player still has to hold more than half, and held planets stay.
    let (own, last) = galaxy.war.with_untracked(|war| {
        let claims = war.systems.get(&system).map(|one| &one.claims);
        let own = claims.map_or(0, |claims| {
            let own = claims.values().filter(|claim| claim.holder.player == me);
            own.count()
        });
        let last = claims.and_then(|claims| claims.keys().next_back().copied());
        (own, usize::from(last.unwrap_or_default()))
    });
    let grown = move || {
        let mut grown = read();
        for _ in 0..2 {
            let mut orbits = grown.orbits();
            orbits.push(grown.free_orbit(system)?);
            grown = grown.reshaped(system, grown.name.clone(), &orbits);
        }
        Some(grown)
    };
    let can_grow = Memo::new(move |_| {
        let more = number.get() + 2;
        more <= MOST && own * 2 > more && grown().is_some()
    });
    let grow = move |_| {
        if let Some(grown) = untrack(grown) {
            working_on.set(None);
            draft.set(Some(grown));
        }
    };
    let can_shrink = Memo::new(move |_| {
        let fewer = number.get().saturating_sub(2);
        fewer >= FEWEST && fewer >= last
    });
    let shrink = move |_| {
        working_on.set(None);
        let mut smaller = untrack(read);
        smaller.planets.truncate(smaller.planets.len() - 2);
        draft.set(Some(smaller));
    };
    // The planets keep what their holders made of them, and only go back to where they were.
    let again = Callback::new(move |()| {
        let first = galaxy.war.with_untracked(|war| war.setting.system(system));
        let now = galaxy.war.with_untracked(|war| war.system(system));
        working_on.set(None);
        let mut orbits = first.orbits();
        orbits.extend(now.orbits().into_iter().skip(orbits.len()));
        orbits.truncate(now.planets.len());
        draft.set(Some(now.reshaped(system, first.name, &orbits)));
    });
    let planets = move || {
        let rows = (0..number.get()).map(|index| {
            let planet = Draft { draft, index };
            view! {
                <label class="choice">
                    <input type="radio" name="planet" prop:checked=move || working_on.get() == Some(index) on:change=move |_| working_on.set(Some(index)) />
                    <span>{move || planet.get(|planet| planet.name.clone())}<small>{move || planet.get(|planet| planet.kind.label())}</small></span>
                </label>
            }
        });
        rows.collect_view()
    };
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let design = untrack(read);
        let deed = Deed::Build {
            system,
            orbits: design.orbits(),
            name: design.name,
        };
        let navigate = navigate.clone();
        act(open, form, deed, move || {
            navigate(&address_of(open, system_of(system)), Default::default());
        });
    };
    view! {
        <p class="lead">"You hold this system, so you decide its name and where its planets are."</p>
        <form on:submit=save>
            <div class="field">
                <label for="name">"Name"</label>
                <input id="name" required autocomplete="off" maxlength=LONGEST_NAME.to_string()
                    prop:value=move || draft.with(|draft| draft.as_ref().map(|draft| draft.name.clone()))
                    on:input:target=move |event| draft.update(|draft| {
                        if let Some(draft) = draft {
                            draft.name = event.target().value();
                        }
                    }) />
            </div>
            <fieldset>
                <legend>"Move a planet"</legend>
                <label class="choice">
                    <input type="radio" name="planet" prop:checked=move || working_on.get().is_none() on:change=move |_| working_on.set(None) />
                    <span>"None, show the whole system"</span>
                </label>
                {planets}
            </fieldset>
            {move || working_on.get().filter(|index| *index < number.get()).map(|index| {
                let planet = Draft { draft, index };
                view! {
                    {planet.slider("distance", "Distance from the star", DISTANCE, 0.1, |planet| planet.distance, |planet, value| planet.distance = value)}
                    {planet.slider("angle", "Place on its orbit", (0.0, 360.0), 5.0, |planet| planet.angle, |planet, value| planet.angle = value)}
                }
            })}
            <div class="field">
                <div class="doit close">
                    <button type="button" class="quiet" on:click=grow disabled=move || !can_grow.get()>"Add two planets"</button>
                    <button type="button" class="quiet" on:click=shrink disabled=move || !can_shrink.get()>"Remove the last two"</button>
                </div>
                <p class="hint">"Planets come and go in pairs, so that two players rarely hold half each. You have to hold more than half of the planets afterwards too, and planets that someone holds stay."</p>
            </div>
            <End form wrong=touching(draft) again />
        </form>
    }
}
