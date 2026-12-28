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
    move || {
        let map = open.map.get_value();
        let id = open.system.get()?;
        let planets: Vec<_> = map
            .planets
            .iter()
            .enumerate()
            .filter(|(_, planet)| planet.system_id == id)
            .collect();
        // The square root leaves more room between the inner planets, for their names.
        let distance = |planet: &Planet| planet.x.hypot(planet.z).sqrt();
        let far = planets.iter().map(|(_, planet)| distance(planet));
        let scale = REACH / far.fold(1.0, f32::max);
        let orbits = planets.iter().map(|(_, planet)| {
            view! { <circle cx="50" cy="50" r=distance(planet) * scale /> }
        });
        let orbits = orbits.collect_view();
        let names = planets.into_iter().map(|(index, planet)| {
            let (x, z) = (planet.x, planet.z);
            let scale = scale * distance(planet) / x.hypot(z).max(f32::EPSILON);
            let place = format!(
                "left: {}%; top: {}%",
                50.0 + x * scale,
                50.0 + z * scale
            );
            let holder = open.holder(planet);
            let emblem = holder.map(|(index, faction)| (index, faction.colour));
            let name = planet.name.clone();
            let id = planet.id.clone();
            let next = Memo::new(move |_| {
                let game = open.next_game.get();
                game.is_some_and(|game| game.planet_id == id)
            });
            view! {
                <A href=open.address(&format!("/planets/{}", planet.id)) attr:class="spot" attr:style=place
                    class:next=next
                    class:chosen=move || open.planet.get() == Some(index)
                >
                    <Emblem of=emblem />
                    <span>{name}{move || next.get().then(|| view! { <b>"Next game"</b> })}</span>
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
