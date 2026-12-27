# map3d

Mimir's 3D star map, written in Rust and compiled to WebAssembly. It draws with its own small WebGL2 renderer and uses no game engine. [`web`](../web/README.md) loads it only on the map screen.

> **Status: started.** It shows a campaign's galaxy with its warp routes and faction colours. A tap on a star flies to its system, whose planets have an atmosphere and moving clouds. Touch and mouse can orbit, zoom and select. Storms and battle scars are not built. [`index.html`](index.html) is a test page that shows a [sample](sample.json) with several systems without the rest of Mimir.

## What it shows

- Systems and planets joined by warp routes, in faction colours, with orbit, zoom and click controls.
- Planets generated in the browser from a seed and a type: hive, death, ice, desert or forge. The same seed and type must always give the same planet.
- Noise-based terrain, with atmosphere and cloud shaders, and effects for storms and battle scars.

A star has the colour of the faction that holds all its planets, and is white otherwise. A ring around it shows each faction that holds something there. A map with just one system, as new campaigns have, opens in that system and has no galaxy.

Every galaxy is scaled to the same size, whatever numbers its campaign uses.

It draws only the map data it is given. Fog of war is applied by the API, so unscouted content never reaches this crate.

## How it is built up

| Part | Job |
| --- | --- |
| `noise.rs`, `surface.rs`, `sphere.rs` | Turn a seed and a type into the shape and textures of a planet |
| `scene.rs`, `map.rs`, `camera.rs`, `gesture.rs` | What is in the galaxy and its systems, what is on the screen and selected, and how touches move the view |
| `pace.rs` | When to draw, how sharply, and how speed is measured |
| `shaders/` | How planets, air, clouds and glowing things look |
| `web/` | Everything that needs a browser: WebGL2, input, messages to the page, and sharing out work |
| [`load.js`](load.js) | Loads the map for a page, and starts the web workers |
| [`worker.js`](worker.js) | Runs the same WebAssembly file in web workers, to generate planets |

Everything except `web/` runs and is tested without a browser.

A page gets the map from `load()`, and then:

- calls `open(place, map, calm)` with an element to fill and the JSON of the campaign's map. A calm map jumps instead of flying, for players who asked their device for less movement
- calls `enterSystem` and `selectPlanet` for its own buttons, and `setNames` with an element whose children are the names, which the map then keeps below their stars or planets
- listens for `map3d` events on `window`, such as `entered`, `selected` and `failed`
- calls `pause()` when the player leaves. A later `open` can show another campaign

Only the planets of the system that was visited last are kept on the graphics chip. Each planet first appears with coarse textures and gets fine ones later. Up to three web workers generate them, so that the map keeps moving. Where workers are blocked, the page does the work itself between frames, which takes longer.

The map skips frames on fast screens to save battery, so a 120 Hz screen shows 60 frames per second. It draws fewer pixels when the graphics chip cannot keep up, and more when it can.

## Targets

| Target | Limit | State |
| --- | --- | --- |
| Speed | At least 30 frames per second on the test phone, a Nothing Phone 2a in its Android browser | Met: 60 on 24 December 2026, the most the map draws on its 120 Hz screen |
| Size | Everything the map downloads under 300 kB in total, and every hosted file under Cloudflare's 25 MiB | Met: 230 kB |

Sizes on 26 December 2026, after the [build steps](#build) below:

| File | Size | Compressed with gzip |
| --- | --- | --- |
| `pkg/map3d_bg.wasm` | 189,837 bytes | 76 kB |
| `pkg/map3d.js` | 39,009 bytes | 8 kB |
| `worker.js` | 1,431 bytes | 1 kB |
| `load.js` | 1,316 bytes | 1 kB |

The speed was measured on the phone with one system of three planets, before the galaxy was added. On the test phone, on mobile data and with nothing stored from an earlier visit, all three planets showed after 0.7 seconds. Their fine textures follow later. Weak devices get the plain 2D map in `web`.

### Why not an engine

The first version of the prototype used [Bevy](https://bevy.org/). It missed the speed target, so a small renderer replaced it:

| | Bevy | Own renderer |
| --- | --- | --- |
| Speed on the test phone | 21 frames per second | 60 frames per second |
| Processor time per frame, on a computer slowed down 6 times | About 41 ms | About 1.4 ms |
| Size of `map3d_bg.wasm` | 17.7 MB | 0.16 MB |
| Optimised build | More than 10 minutes | About half a minute |

## Build

Install the tools listed in the [main README](../README.md#requirements). From the repository root, in a Unix-style shell (Git Bash on Windows):

```sh
cargo build -p map3d --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir map3d/pkg --out-name map3d \
  target/wasm32-unknown-unknown/release/map3d.wasm
wasm-opt -Oz --output map3d/pkg/map3d_opt.wasm map3d/pkg/map3d_bg.wasm
mv map3d/pkg/map3d_opt.wasm map3d/pkg/map3d_bg.wasm
```

After a small change, this takes a few seconds. `map3d/pkg/` is build output and should not be committed.

## Test

From the repository root:

```sh
cargo test -p map3d
```

The code in `web/` only exists in the browser build, so it needs its own Clippy run:

```sh
cargo clippy -p map3d --target wasm32-unknown-unknown -- -D warnings
```

One test compares generated planets with recorded checksums, because a campaign's planets must never change by accident.

The browser test opens the [built map](#build) in Chrome on a phone-sized screen. It checks that every planet appears, that a tap selects one or flies to a star, that the map can show another campaign, and that the map recovers when the browser takes the graphics chip away. It needs Node.js:

```sh
cd map3d/browser-test
npm ci
npm test
```

To use Edge instead, run `npm test -- msedge`. Pictures of what it saw are saved in `pictures/`. On GitHub they are attached to each run of the checks.

## Open the test page

Browsers do not load WebAssembly from a file on disk, so serve the `map3d/` folder with any static file server and open its address. The page needs `index.html`, `load.js`, `worker.js`, `sample.json` and `pkg/`.

A phone needs an address it can reach. Either let the server listen on the local network and allow it through the computer's firewall, or upload those files to a preview address.

On the page, **Galaxy** leaves the system. **Air** and **Clouds** turn those layers off to compare speed. **Measure speed** works as soon as all planets can be seen. Generating finer textures waits until it is done. It turns the camera for 16 seconds, first at normal sharpness and then with far fewer pixels, and shows for both:

- the average time per frame, and the processor's share of it
- the frame rate during the slowest 1% of frames

If far fewer pixels make no difference, the processor or a frame rate limit holds the map back, and not the graphics chip. The result also shows how long the planets took to appear.
