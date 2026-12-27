//! A drawing of a star system: orbits around a star, and planets as dots.

use leptos::prelude::*;

/// The outermost orbit, on a field of 400 by 400, and how flat they look.
const LARGEST: f32 = 196.0;
const FLAT: f32 = 0.4;

/// `seed` decides how the system is turned and where its planets are.
#[component]
pub fn Orbits(seed: u32, count: u8) -> impl IntoView {
    // Some number from 0 to 1 that is always the same for the same place.
    let pick = |place: u32| {
        let number = (seed ^ place.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
        ((number ^ (number >> 13)) & 0xffff) as f32 / 65_535.0
    };
    let bright = (pick(1) * f32::from(count)) as u8;
    let orbits = (0..count).map(|index| {
        let share = f32::from(index + 1) / f32::from(count);
        let wide = 34.0 + (LARGEST - 34.0) * share;
        let high = wide * FLAT;
        let path = format!(
            "M{:.1} 0A{wide:.1} {high:.1} 0 1 1 {wide:.1} 0A{wide:.1} {high:.1} 0 1 1 {:.1} 0",
            -wide, -wide
        );
        let place = u32::from(index) + 2;
        let start = pick(place) * 100.0;
        // Planets further out take longer.
        let style = format!(
            "offset-path: path('{path}'); offset-distance: {start:.1}%; --from: {start:.1}%; --to: {:.1}%; animation-duration: {:.0}s",
            start + 100.0,
            60.0 + 160.0 * share,
        );
        let class = if index == bright { "world bright" } else { "world" };
        let size = 2.6 + 3.4 * pick(place + 100);
        view! {
            <path class="orbit" d=path.clone() />
            <circle class=class r=size style=style />
        }
    });
    let turn = format!("rotate({:.0})", -34.0 + 26.0 * pick(0));
    view! {
        <svg class="orbits" viewBox="-200 -200 400 400" aria-hidden="true">
            <defs>
                <radialGradient id="glow">
                    <stop offset="0" stop-color="#ffb37d" stop-opacity=".75" />
                    <stop offset=".35" stop-color="#ff6d1f" stop-opacity=".28" />
                    <stop offset="1" stop-color="#ff6d1f" stop-opacity="0" />
                </radialGradient>
            </defs>
            <g transform=turn>
                <circle r="92" fill="url(#glow)" />
                {orbits.collect_view()}
                <circle class="sun" r="11" />
            </g>
        </svg>
    }
}
