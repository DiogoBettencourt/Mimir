# web

Mimir's interface, written in Rust with [Leptos](https://leptos.dev/) and rendered in the browser. It covers every screen except the 3D view, which comes from [`map3d`](../map3d/README.md).

> **Status: started.** Players can sign in, start, join and edit campaigns, and invite others. A campaign shows its map next to a page to read: an overview, its planets, its factions and its players. The map is flat, and the 3D map is not included yet. Games, teams and stories have no screens, because the API cannot save them yet.

## Screens

Sign-in, galaxy map, system view, planet page, codex, chronicle, team, operative, battle report and campaign settings. A mission library and secret pool are [to be decided](../docs/spec.md#to-be-decided).

## How it is built up

| Part | Job |
| --- | --- |
| `main.rs` | The navigation, and which address opens which screen. Without an account, every address opens the sign-in screen |
| `account.rs` | Signing in and out. Screens behind the sign-in screen can use the player's account with `expect_context::<User>()` |
| `campaigns.rs` | The list of campaigns, and starting or joining one |
| `campaign.rs` | A campaign with its map and navigation, its overview, and its settings. Everything inside can use the campaign with `expect_context::<Open>()` |
| `planets.rs` | The pages about planets, and about the factions that hold them |
| `chart.rs` | The flat map |
| `players.rs` | The players of a campaign and its invite codes |
| `components.rs` | Shared parts: `Screen`, `Emblem`, `Sending` for forms, and `Load`, which shows that something is loading, what went wrong or the result |
| `api.rs` | Requests to the API, and its errors |
| [`style.css`](style.css) | The look. Colours are set once, at the top |
| `fonts/` | [Newsreader](https://github.com/productiontype/Newsreader), [Figtree](https://github.com/erikdkennedy/figtree) and [Cinzel](https://github.com/NDISCOVER/Cinzel), under the SIL Open Font License. They come from Mimir itself, so that no one else learns who plays |
| `pictures/` | A picture of the 3D map, behind the sign-in screen |
| [`index.html`](index.html) | What shows before the app runs, or when it cannot start |

Use `Load` for everything that comes from the API, so that no screen forgets the loading and error states.

## Rules for this crate

- **Phone first.** Every screen must be readable and usable on a phone.
- **3D is optional.** Load `map3d` only on the map screen. Menus and lore must work without it, and weak devices get a plain 2D map.
- **No secrets in the browser.** Show what the API returns. Never fetch hidden content and hide it here, because players can read anything the browser receives.
- **No rules here.** Use the ones in [`shared`](../shared/README.md).

The look is an atlas in near-black and off-white:

- **The map stays in sight.** On a computer it is next to the page, and on a phone above it. Pressing a planet opens its page.
- **Colour belongs to the factions.** Each has an emblem in its colour, so that colour alone never tells them apart. The emblem follows from the place of the faction in the list.
- **One main action per page**, as a white button.
- **Few boxes.** Lines and space divide a page.
- **Nothing that leads nowhere.** A section appears in the navigation once it does something, and nothing on the screen is made up.
- **Plain words.** Say "Campaigns", not "Terminal".

Browsers block audio until the user interacts with the page, so start sound only after a tap or click.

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
<link data-trunk rel="copy-file" href="../map3d/load.js" data-target-path="map3d" />
```

On 28 December 2026, the app without the 3D map took 1,153 kB, of which 1,089 kB is WebAssembly (362 kB compressed with gzip). The fonts add 94 kB and the picture 52 kB.

## Test

The browser test opens the [built app](#build) in Chrome, with a stand-in for the API. It checks, on a phone and a wide screen, the navigation, the pages of planets and factions, signing in and out, invite codes, campaigns, the loading, empty and error states, contrast and labels with [axe](https://github.com/dequelabs/axe-core), the keyboard focus, and that everything fits a small phone:

```sh
cd web/browser-test
npm ci --ignore-scripts
npm test
```

To use Edge instead, set the environment variable `BROWSER` to `msedge`. Pictures of the screens are saved in `pictures/`. On GitHub they are attached to each run of the checks.
