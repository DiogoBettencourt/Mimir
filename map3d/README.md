# map3d

Mimir's 3D star map, written in Rust and compiled to WebAssembly. It draws with its own small WebGL2 renderer and uses no game engine. [`web`](../web/README.md) loads it only in a campaign.

> **Status: prototype.** Milestone 0 is in progress. Campaigns in the app show their star system with it, and [`index.html`](index.html) is a page to test it on. Holders are only shown by the names, which the page makes. Warp routes, storms and battle scars are not drawn.

## What it shows

- One star system in a painted sky: the star, up to a few dozen planets, their orbits, and a dial around them.
- Orbits as in a real system: slightly stretched and tilted, all in the same direction, and faster closer to the star. The innermost planet of a new campaign takes about a minute and a half, the outermost about 40 minutes. Each planet starts where the campaign puts it.
- Planets painted from a seed and a type: hive, death, ice, desert or forge. Each type has two or three looks. The same seed and type always give the same look and the same ground.
- Seas, mountains, cities with lights at night, lava, clouds, air and rings, all lit by the star.
- Two fleets around each planet that is fought over, which bombard it and each other. The page says which planets those are, and gives the two colours.

Drag to turn, pinch or scroll to zoom, and press a planet to fly to it. The view then travels with that planet. With the reduced motion setting, the map is calm: it jumps instead of flying, and nothing moves by itself.

It draws only the map data it is given. The API leaves out whatever a player may not see, so hidden content never reaches this crate.

## How it is built up

| Part | Job |
| --- | --- |
| `look.rs` | The colours, ground, clouds and rings of every kind of planet, and which one a seed gets |
| `scene.rs`, `map.rs`, `camera.rs`, `gesture.rs` | What is in the system, what is selected, and how touches move the view |
| `orbit.rs` | The path of a planet around the star, and where it is on it |
| `fleet.rs`, `hull.rs` | Where ships are, what they shoot at, and the shape of a ship |
| `names.rs` | Room for the names of the planets, so that they do not cover each other |
| `pace.rs` | When to draw, how sharply, and how speed is measured |
| `shaders/` | How everything is painted |
| `web/` | Everything that needs a browser: WebGL2, input, and messages to the page |
| [`load.js`](load.js) | Loads the map once for a page |

Everything except `web/` and `shaders/` runs and is tested without a browser.

The graphics chip paints each planet once, onto the sides of a cube, and every frame only looks up those pictures. All planets get small textures before the map appears. A planet gets fine ones when the player flies to it, painted in short steps between frames so that the flight stays smooth.

The map skips frames on fast screens to save battery, so a 120 Hz screen shows 60 frames per second. It draws fewer pixels when the graphics chip cannot keep up, and more when it can. It does not draw while it is scrolled off the screen, and the page can let it rest with `pause` and `resume`.

## Targets

| Target | Limit | State |
| --- | --- | --- |
| Speed | At least 30 frames per second on the test phone, a Nothing Phone 2a in its Android browser | Met on an Android phone, in an app's web view, on 28 December 2026: 59 on average and 30 during the slowest 1% of frames. This was a campaign's map with fleets, at 723×637 pixels. On the full screen, at 723×1157 pixels, 54 and 22, measured before the names stopped being painted again for every frame. In the browser itself, last measured on 24 December 2026, before the redraw: 60 |
| Size | Everything the map downloads under 300 kB in total, and every hosted file under Cloudflare's 25 MiB | Met: 281 kB |

Sizes on 28 December 2026, after the [build steps](#build) below:

| File | Size | Compressed with gzip |
| --- | --- | --- |
| `pkg/map3d_bg.wasm` | 231,577 bytes | 92 kB |
| `pkg/map3d.js` | 37,256 bytes | 8 kB |
| `index.html` | 8,584 bytes | 3 kB |
| `sample.json` | 2,664 bytes | 1 kB |
| `load.js` | 500 bytes | 1 kB |

Weak devices get the plain 2D map in `web`.

### Why not an engine

The first version of the prototype used [Bevy](https://bevy.org/). It missed the speed target, so a small renderer replaced it:

| | Bevy | Own renderer |
| --- | --- | --- |
| Speed on the test phone | 21 frames per second | 60 frames per second |
| Processor time per frame, on a computer slowed down 6 times | About 41 ms | About 1.4 ms |
| Size of `map3d_bg.wasm` | 17.7 MB | 0.16 MB at the time |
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

One test checks that the sample map of the test page, `sample.json`, is the map that new campaigns start with.

The browser test opens the [built map](#build) in Chrome on a phone-sized screen. It checks that every planet appears, that a tap selects one, and that the map recovers when the browser takes the graphics chip away. It needs Node.js:

```sh
cd map3d/browser-test
npm ci
npm test
```

To use Edge instead, run `npm test -- msedge`. Pictures of what it saw are saved in `pictures/`. On GitHub they are attached to each run of the checks.

## Open the test page

Browsers do not load WebAssembly from a file on disk, so serve the `map3d/` folder with any static file server and open its address. The page needs `index.html`, `load.js`, `sample.json` and `pkg/`.

A phone needs an address it can reach. Either let the server listen on the local network and allow it through the computer's firewall, or upload those files to a preview address.

On the page, **Fleets** starts a fight over one planet. **Measure speed** turns the camera for 16 seconds, first at normal sharpness and then with far fewer pixels, and shows for both:

- the average time per frame, and the processor's share of it
- the frame rate during the slowest 1% of frames

If far fewer pixels make no difference, the processor or a frame rate limit holds the map back, and not the graphics chip. The result also shows how long the planets took to appear.
