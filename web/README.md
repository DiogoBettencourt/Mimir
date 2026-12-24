# web

Mimir's interface, written in Rust with [Leptos](https://leptos.dev/) and rendered in the browser. It covers every screen except the 3D view, which comes from [`map3d`](../map3d/README.md).

> **Status: not built yet.** The commands work once the crate, its `index.html` and its `Trunk.toml` exist.

## Screens

Sign-in, galaxy map, system view, planet page, codex, chronicle, team, operative, round and orders, battle report, mission library, secret pool and campaign settings.

## Rules for this crate

- **Phone first.** Every screen must be readable and usable on a phone.
- **3D is optional.** Load `map3d` only on the map screen. Menus and lore must work without it, and weak devices get a plain 2D map.
- **No secrets in the browser.** Show what the API returns. Never fetch hidden content and hide it here, because players can read anything the browser receives.
- **No game rules here.** Use the ones in [`shared`](../shared/README.md).

The look is a cogitator terminal, with a boot-up screen, planet scans and sound that can be muted. Browsers block audio until the user interacts with the page, so start sound only after a tap or click.

## Run

Start the [API](../api/README.md#run) first, then, from `web/`:

```sh
trunk serve
```

The interface opens on <http://localhost:8080>. `Trunk.toml` needs to pass API calls on to the local Worker:

```toml
[[proxy]]
backend = "http://localhost:8787/api"
```

## Build

[Build `map3d`](../map3d/README.md#build) first. `index.html` copies its output into the finished site:

```html
<link data-trunk rel="copy-dir" href="../map3d/pkg" data-target-path="map3d/pkg" />
<link data-trunk rel="copy-file" href="../map3d/worker.js" data-target-path="map3d" />
```

Then, from `web/`:

```sh
trunk build --release
```

The result goes to `web/dist/`, which the API Worker serves. Each file must stay under Cloudflare's 25 MiB limit.
