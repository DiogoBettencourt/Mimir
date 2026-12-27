//! The campaign's star map: in 3D, or drawn flat on devices that cannot show that.

use crate::api;
use crate::campaign::Open;
use crate::components::Load;
use crate::space::{self, Space};
use leptos::prelude::*;
use shared::{CampaignMap, Faction, Planet, System};

/// Percent of the chart that stays free at the sides, and above and below, for the names of the
/// systems.
const MARGINS: (f32, f32) = (13.0, 8.0);

#[component]
pub fn StarMap() -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Map"));
    space::prepare();
    view! {
        <Load what="the map" from=move || api::map(open.id()) show=show />
    }
}

fn show(map: CampaignMap) -> impl IntoView {
    let map = StoredValue::new(map);
    let flat = RwSignal::new(false);
    move || match flat.get() {
        false => view! { <Space map flat /> }.into_any(),
        true => chart(map.get_value()).into_any(),
    }
}

fn chart(map: CampaignMap) -> impl IntoView {
    // One system needs no chart.
    if let [system] = map.systems.as_slice() {
        return view! {
            <div class="galaxy-side">
                <Description />
                {planets(&map, system, None)}
                {factions(&map)}
            </div>
        }
        .into_any();
    }
    let place = places(&map.systems);
    let lines = map.routes.iter().filter_map(|route| {
        let find = |id: &str| map.systems.iter().position(|system| system.id == id);
        let (x1, y1) = place[find(&route.system_a_id)?];
        let (x2, y2) = place[find(&route.system_b_id)?];
        Some(view! { <line x1=x1 y1=y1 x2=x2 y2=y2 /> })
    });
    let lines = lines.collect_view();
    let selected = RwSignal::new(0);
    let systems = map.systems.iter().enumerate().map(|(index, system)| {
        let (x, y) = place[index];
        let style = format!("left: {x}%; top: {y}%");
        let colours = colours(&map, system);
        view! {
            <button type="button" class="system" style=style
                aria-pressed=move || (selected.get() == index).to_string()
                on:click=move |_| selected.set(index)
            >
                <span class="star" style:background=colours></span>
                <span class="label">{system.name.clone()}</span>
            </button>
        }
    });
    let systems = systems.collect_view();
    let factions = factions(&map);
    view! {
        <div class="galaxy">
            <div class="chart" role="group" aria-label="Star map">
                <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">{lines}</svg>
                {systems}
            </div>
            <div class="galaxy-side part">
                <div class="wide" aria-live="polite">
                    {move || map.systems.get(selected.get()).map(|system| planets(&map, system, None))}
                </div>
                <Description />
                {factions}
            </div>
        </div>
    }
    .into_any()
}

/// What the players wrote about the campaign.
#[component]
pub fn Description() -> impl IntoView {
    let open = expect_context::<Open>();
    move || {
        let text = open.0.with(|open| open.campaign.description.clone());
        (!text.is_empty()).then(|| view! { <p class="written">{text}</p> })
    }
}

pub fn factions(map: &CampaignMap) -> impl IntoView + use<> {
    let factions = map.factions.iter().map(|faction| {
        let held = |planet: &&Planet| planet.controller_id.as_ref() == Some(&faction.id);
        let count = match map.planets.iter().filter(held).count() {
            1 => "1 planet".to_owned(),
            count => format!("{count} planets"),
        };
        view! {
            <li>
                <span class="colour" style:background-color=faction.colour.clone()></span>
                <span class="grow">{faction.name.clone()}</span>
                <span class="end">{count}</span>
            </li>
        }
    });
    let factions = factions.collect_view();
    // A share of the bar for each faction, and one for what nobody holds. The list says the same.
    let share = |id: Option<&String>| {
        let held = map
            .planets
            .iter()
            .filter(|planet| planet.controller_id.as_ref() == id);
        held.count()
    };
    let shares = map
        .factions
        .iter()
        .map(|faction| (share(Some(&faction.id)), Some(faction.colour.clone())));
    let shares = shares
        .chain([(share(None), None)])
        .filter(|(count, _)| *count > 0);
    let shares = shares.map(|(count, colour)| {
        view! { <span style:flex-grow=count.to_string() style:background-color=colour></span> }
    });
    let shares = shares.collect_view();
    view! {
        <section class="wide">
            <h2>"Factions"</h2>
            <div class="control" aria-hidden="true">{shares}</div>
            <ul class="rows">{factions}</ul>
        </section>
    }
}

/// Where the systems go on the chart, in percent from its left and top.
fn places(systems: &[System]) -> Vec<(f32, f32)> {
    let range = |value: fn(&System) -> f32| {
        let values = systems.iter().map(value);
        let low = values.clone().fold(f32::INFINITY, f32::min);
        let high = values.fold(f32::NEG_INFINITY, f32::max);
        (low, high)
    };
    let scale = |value: f32, (low, high): (f32, f32), margin: f32| match high - low {
        size if size > 0.0 => margin + (value - low) / size * (100.0 - 2.0 * margin),
        _ => 50.0,
    };
    let (across, down) = (range(|system| system.x), range(|system| system.z));
    systems
        .iter()
        .map(|system| {
            (
                scale(system.x, across, MARGINS.0),
                scale(system.z, down, MARGINS.1),
            )
        })
        .collect()
}

fn holder<'a>(map: &'a CampaignMap, planet: &Planet) -> Option<&'a Faction> {
    let id = planet.controller_id.as_ref()?;
    map.factions.iter().find(|faction| &faction.id == id)
}

/// The planets of a system, in the order that `map3d` has them in too.
pub fn planets_of<'a>(
    map: &'a CampaignMap,
    system: &'a System,
) -> impl Iterator<Item = &'a Planet> {
    map.planets
        .iter()
        .filter(|planet| planet.system_id == system.id)
}

/// A disc with a slice for each planet, in the colour of who holds it.
fn colours(map: &CampaignMap, system: &System) -> String {
    let all: Vec<_> = planets_of(map, system)
        .map(|planet| holder(map, planet).map_or("var(--unclaimed)", |faction| &faction.colour))
        .collect();
    let size = 360.0 / all.len().max(1) as f32;
    let slices: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(index, colour)| {
            let start = index as f32 * size;
            format!("{colour} {start}deg {}deg", start + size)
        })
        .collect();
    match slices.is_empty() {
        true => "var(--unclaimed)".to_owned(),
        false => format!("conic-gradient({})", slices.join(", ")),
    }
}

/// The kind of a planet and who holds it.
pub fn about(map: &CampaignMap, planet: &Planet) -> String {
    let held = match holder(map, planet) {
        Some(faction) => format!("Held by {}", faction.name),
        None => "Unclaimed".to_owned(),
    };
    format!("{}. {held}", planet.kind.label())
}

/// Which planet of a system is selected, and how to select another.
type Focus = (RwSignal<Option<usize>>, Callback<Option<usize>>);

/// A system's planets. With `focus`, each is a button that selects its place in the list, or nothing
/// if it was selected before. The name of the system is on the 3D map then.
pub fn planets(map: &CampaignMap, system: &System, focus: Option<Focus>) -> impl IntoView + use<> {
    let rows = planets_of(map, system).enumerate().map(|(index, planet)| {
        // In the colour of who holds it. Without one, it is an empty ring.
        let colour = holder(map, planet).map(|faction| faction.colour.clone());
        let row = view! {
            <span class="colour" style:background-color=colour></span>
            <span class="grow">
                <span class="title">{planet.name.clone()}</span>
                <span class="hint">{about(map, planet)}</span>
            </span>
        };
        let row = match focus {
            None => row.into_any(),
            Some((selected, select)) => {
                let on = move || selected.get() == Some(index);
                view! {
                    <button type="button" class="row" aria-pressed=move || on().to_string()
                        on:click=move |_| select.run((!on()).then_some(index))
                    >
                        {row}
                    </button>
                }
                .into_any()
            }
        };
        view! { <li>{row}</li> }
    });
    let rows = rows.collect_view();
    view! {
        <section class="wide">
            {focus.is_none().then(|| view! { <h2>{system.name.clone()}</h2> })}
            <ul class="rows">{rows}</ul>
        </section>
    }
}
