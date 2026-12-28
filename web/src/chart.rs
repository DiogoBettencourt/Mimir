//! The campaign's map, drawn flat.

use crate::campaign::Open;
use crate::components::Emblem;
use leptos::prelude::*;
use leptos_router::components::A;
use shared::Planet;

/// How far the outermost planet is from the star, in percent of the chart.
const REACH: f32 = 43.0;

/// The star system of the planet that is open, or else the first one. Every planet leads to its page.
#[component]
pub fn Chart() -> impl IntoView {
    let open = expect_context::<Open>();
    let system = Memo::new(move |_| {
        open.map.with_value(|map| match open.planet.get() {
            Some(planet) => Some(map.planets[planet].system_id.clone()),
            None => map.systems.first().map(|system| system.id.clone()),
        })
    });
    move || {
        let map = open.map.get_value();
        let id = system.get()?;
        let planets: Vec<_> = map
            .planets
            .iter()
            .enumerate()
            .filter(|(_, planet)| planet.system_id == id)
            .collect();
        let distance = |planet: &Planet| planet.x.hypot(planet.z);
        let far = planets.iter().map(|(_, planet)| distance(planet));
        let scale = REACH / far.fold(1.0, f32::max);
        let orbits = planets.iter().map(|(_, planet)| {
            view! { <circle cx="50" cy="50" r=distance(planet) * scale /> }
        });
        let orbits = orbits.collect_view();
        let names = planets.into_iter().map(|(index, planet)| {
            let place = format!(
                "left: {}%; top: {}%",
                50.0 + planet.x * scale,
                50.0 + planet.z * scale
            );
            let holder = open.holder(planet);
            let emblem = holder.map(|(index, faction)| (index, faction.colour));
            let name = planet.name.clone();
            view! {
                <A href=open.address(&format!("/planets/{}", planet.id)) attr:class="spot" attr:style=place
                    class:chosen=move || open.planet.get() == Some(index)
                >
                    <Emblem of=emblem />
                    <span>{name}</span>
                </A>
            }
        });
        let names = names.collect_view();
        Some(view! {
            <div class="chart">
                <svg viewBox="0 0 100 100" aria-hidden="true">{orbits}<circle class="star" cx="50" cy="50" r="3" /></svg>
                {names}
            </div>
        })
    }
}
