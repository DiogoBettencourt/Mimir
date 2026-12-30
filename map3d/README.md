# map3d

The planets of one star system in 3D, written in Rust and compiled to WebAssembly. It draws with its own small WebGL2 renderer and uses no game engine. [`web`](../web/README.md) loads it when a player looks at the planets of a system, and shows one planet with it behind its first page.

> **Status: prototype.** The app shows every star system of the [galaxy](../galaxy/README.md) with it, and [`index.html`](index.html) is a page to test it on. Holders are only shown by the names, which the page makes. Storms and battle scars are not drawn.

## What it shows

- One star system under a sky full of stars, with a faint band of the galaxy: the star, up to a few dozen planets, and their orbits. The page can give the star the colour that it has in the galaxy.
- Orbits as in a real system: slightly stretched and tilted, all in the same direction, and faster closer to the star. In the system of the test page, the innermost planet takes about a minute and a half, the outermost about 40 minutes. Each planet starts where the page puts it.
- Planets painted from a seed and a type: hive, death, ice, desert or forge. Each type has two or three looks. The same seed and type always give the same look and the same ground.
- Seas, worn mountains, cities with lights at night, lava, weather, air and rings, all lit by the star, as in a photo from space.
- Two fleets around each planet that is fought over, which bombard it and each other. The page says which planets those are, and gives the two colours and the two kinds of ships: `cathedral`, `renegade`, `scrap`, `living`, `sail`, `tomb` or `pods`. All of them are designs of our own.

Drag to turn, pinch or scroll to zoom, and press a planet to fly to it. The view then travels with that planet. With the reduced motion setting, the map is calm: it jumps instead of flying, and nothing moves by itself.

It draws only the map data it is given. The API leaves out whatever a player may not see, so hidden content never reaches this crate.

## How it is built up

| Part | Job |
| --- | --- |
| `look.rs` | The colours, ground, clouds and rings of every kind of planet, and which one a seed gets |
| `scene.rs`, `map.rs`, `camera.rs`, `gesture.rs` | What is in the system, what is selected, and how touches move the view |
| `grit.rs` | The noise that adds fine detail to a planet up close |
| `orbit.rs` | The path of a planet around the star, and where it is on it |
| `fleet.rs`, `hull.rs`, `hull/` | Where ships are, what they shoot at, and the shape of each kind of ship |
| `names.rs` | Room for the names of the planets, so that they do not cover each other |
| `pace.rs` | When to draw, how sharply, and how speed is measured |
| `shaders/` | How everything is painted |
| `web/` | Everything that needs a browser: WebGL2, input, and messages to the page |
| [`load.js`](load.js) | Loads the map once for a page |

Everything except `web/` and `shaders/` runs and is tested without a browser.

The graphics chip paints each planet once, onto the sides of a cube, and every frame only looks up those pictures. All planets get small textures before the map appears, except on a page about one planet: that one appears at once, and the others follow. The shaders of the fleets do not hold up the first picture either. A planet gets fine ones when the player flies to it, painted in short steps between frames so that the flight stays smooth. Up close, noise that is made once at the start (`grit.rs`) adds the detail that is too fine for those pictures.

Ships are built in Rust, one kind at a time, once a war needs them and the planet is visible. Each ship up close casts shadows on itself. They are a picture of the ship as the star sees it, and are only drawn again when the ship has turned a little. A small block of points tells which places on a hull see little of the sky, and are darker. Ships that are small on the screen have simpler shapes and no shadows of their own.

Phones draw a lighter version of the planets, with fewer steps through the air, one less look at the clouds, and a smaller picture of the sky. The shadows on their ships are coarser.

The map skips frames on fast screens to save battery, so a 120 Hz screen shows 60 frames per second. It draws fewer pixels when the graphics chip cannot keep up, and more when it can. It does not draw while it is scrolled off the screen, and the page can let it rest with `pause` and `resume`.

## Targets

| Target | Limit | State |
| --- | --- | --- |
| Speed | At least 30 frames per second on the test phone, a Nothing Phone 2a in its Android browser | Met on an Android phone, in an app's web view, on 28 December 2026: 59 on average and 30 during the slowest 1% of frames. This was a campaign's map with fleets, at 723×637 pixels. On the full screen, at 723×1157 pixels, 54 and 22, measured before the names stopped being painted again for every frame. In the browser itself, last measured on 24 December 2026, before the redraw: 60. The realistic planets of 30 December 2026 were not measured on a phone yet. Without a graphics chip, a planet up close takes about 1.3 times as long per frame as before in the version for phones, and 1.5 times in the one for computers. The ships of the same day add up to a fifth to that on the phone version, and about a third on the other, with two fleets in view |
| Size | Everything the map downloads under 300 kB in total, and every hosted file under Cloudflare's 25 MiB | Met: 280 kB |

Sizes on 30 December 2026, after the [build steps](#build) below:

| File | Size | Compressed with gzip |
| --- | --- | --- |
| `pkg/map3d_bg.wasm` | 285,599 bytes | 116 kB |
| `pkg/map3d.js` | 38,084 bytes | 8 kB |
| `index.html` | 8,204 bytes | 3 kB |
| `sample.json` | 1,265 bytes | 1 kB |
| `load.js` | 500 bytes | 1 kB |

Weak devices get lists of places in `web`.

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
