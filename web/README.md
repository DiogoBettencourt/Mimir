# web

Mimir's interface, written in Rust with [Leptos](https://leptos.dev/) and rendered in the browser. It covers every screen except the 3D view, which comes from [`map3d`](../map3d/README.md).

> **Status: started.** The navigation, the look, the shared parts and the sign-in screen exist. The terminal screen shows whether the server answers, and who is signed in. Players can create and cancel invite codes, and start, join and edit campaigns. A campaign's screen lists its players, factions, systems and planets. The map and the codex are still empty, and the 3D map is not included yet.

## Screens

Sign-in, galaxy map, system view, planet page, codex, chronicle, team, operative, battle report and campaign settings. A mission library and secret pool are [to be decided](../docs/spec.md#to-be-decided).

## How it is built up

| Part | Job |
| --- | --- |
| `main.rs` | The navigation, and which address opens which screen. Without an account, every address opens the sign-in screen |
| `screens.rs` | The screens. Those behind the sign-in screen can use the player's account with `expect_context::<User>()` |
| `invites.rs` | The screen where players create and cancel invite codes, for a campaign or only for an account |
| `campaigns.rs` | The screens for starting, joining, seeing and editing a campaign |
| `components.rs` | Shared parts: `Screen`, `Empty` when there is nothing to show, and `Load`, which shows that something is loading, what went wrong or the result |
| `api.rs` | Requests to the API, and its errors |
| [`style.css`](style.css) | The look. Colours are set once, at the top |
| [`index.html`](index.html) | What shows before the app runs, or when it cannot start |

Use `Load` for everything that comes from the API, so that no screen forgets the loading and error states.

## Rules for this crate

- **Phone first.** Every screen must be readable and usable on a phone.
- **3D is optional.** Load `map3d` only on the map screen. Menus and lore must work without it, and weak devices get a plain 2D map.
- **No secrets in the browser.** Show what the API returns. Never fetch hidden content and hide it here, because players can read anything the browser receives.
- **No rules here.** Use the ones in [`shared`](../shared/README.md).

The look so far is a terminal in near-black, orange and off-white. It will be replaced, and the new design is still being chosen. Browsers block audio until the user interacts with the page, so start sound only after a tap or click.

## Run

Start the [API](../api/README.md#run) first, then, from `web/`:

```sh
trunk serve
```

The interface opens on <http://localhost:8080>. [`Trunk.toml`](Trunk.toml) passes API calls on to the local Worker.

## Build

From `web/`:

```sh
trunk build --release
```

The result goes to `web/dist/`, which the API Worker serves. Each file must stay under Cloudflare's 25 MiB limit.

Once the map screen shows the 3D map, [build `map3d`](../map3d/README.md#build) first and let `index.html` copy its output:

```html
<link data-trunk rel="copy-dir" href="../map3d/pkg" data-target-path="map3d/pkg" />
<link data-trunk rel="copy-file" href="../map3d/worker.js" data-target-path="map3d" />
```

On 24 December 2026, the app without the 3D map took 957 kB, of which 900 kB is WebAssembly (302 kB compressed with gzip).

## Test

The browser test opens the [built app](#build) in Chrome on a phone-sized screen, with a stand-in for the API. It checks the navigation, signing in and out, invite codes, campaigns, the loading, empty and error states, contrast and labels with [axe](https://github.com/dequelabs/axe-core), the keyboard focus, and that everything fits a small phone:

```sh
cd web/browser-test
npm ci --ignore-scripts
npm test
```

To use Edge instead, set the environment variable `BROWSER` to `msedge`. Pictures of the screens are saved in `pictures/`. On GitHub they are attached to each run of the checks.
