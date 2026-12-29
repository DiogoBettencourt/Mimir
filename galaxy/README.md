# galaxy

Mimir's galaxy, written in Rust and compiled to WebAssembly: about 400 billion star systems, and a way to fly from all of them down to one. None of them is stored. Each comes from its address and one seed, and is the same on every device.

> **Status: proof of concept.** [`index.html`](index.html) is a page to try it on.

## How it works

**An address says where a system is.** The galaxy lies in a cube 131,072 light years wide, which is cut into eight again and again, down to cubes of 16 light years. The cube and a number inside it make up the address, which fits in 60 bits, or twelve letters such as `DHH5-ZZQ1-M04T`. Any system can be found from its address alone, in about 30 nanoseconds, without making any other.

**Every size of cube has stars of its own.** The large cubes hold the few stars that can be seen across the galaxy, and the smallest hold the red dwarfs, which are seven out of eight. So a cube far away stays closed: whatever is inside is too faint to see. Each level of zoom needs about the same number of cubes, and the work for a frame does not depend on the size of the galaxy.

**The number of stars in view is fixed, and the distance follows.** After each frame, stars become visible from a little further away or a little closer, until there are as many as the device should draw. A star fades in from nothing at that distance, so none ever pops up.

**A star is eight bytes**, on the processor and on the graphics chip: its place in its cube, how bright it is, and its kind. They live in a pool that never grows, and the cubes that were out of view the longest make room for new ones. The chip fetches the stars from one texture, so everything is drawn with a single call.

**Places are exact everywhere.** The eye is kept in 64-bit numbers, and the chip only gets differences to it. Near a star on the far side, the view is as steady as in the middle.

**The haze is the same galaxy.** The light between the stars is painted from the map that also decides how many stars there are, so both always agree. It is only painted again when it would look different.

**The galaxy is the same to the last bit.** Devices differ in the last digits of functions such as `exp` and `sin`, and one digit can decide whether a star exists. [`exact.rs`](src/exact.rs) uses only operations that the IEEE standard makes exact. A test compares a number made from thousands of stars between a normal program and a browser.

Players keep addresses, so the galaxy must not change once campaigns use it. A test fails when it does.

## How it is built up

| Part | Job |
| --- | --- |
| `address.rs`, `exact.rs` | Cubes, addresses, and arithmetic that is the same everywhere |
| `shape.rs`, `stars.rs`, `kind.rs`, `names.rs` | How many stars are where, which ones, what they are and what they are called |
| `sight.rs`, `pool.rs` | What can be seen, and where its stars are kept |
| `camera.rs`, `voyage.rs`, `gesture.rs` | Where the view is, and how fingers and flights move it |
| `web/`, `shaders/` | Everything that needs a browser. Only with the feature `page` |

[`web`](../web/README.md) and [`api`](../api/README.md) can use the crate without that feature, to work with addresses.

## Numbers

Measured on 29 December 2026 on a cloud machine with 4 virtual processors and **no graphics chip**. So there are no frame rates here: they have to be measured on real devices, with the button **Measure speed**.

NUMBERS

## Build

Install the tools listed in the [main README](../README.md#requirements). From the repository root:

```sh
cargo build -p galaxy --features page --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir galaxy/pkg --out-name galaxy \
  target/wasm32-unknown-unknown/release/galaxy.wasm
wasm-opt -O3 --output galaxy/pkg/galaxy_opt.wasm galaxy/pkg/galaxy_bg.wasm
mv galaxy/pkg/galaxy_opt.wasm galaxy/pkg/galaxy_bg.wasm
```

Then serve the `galaxy/` folder with any static file server.

## Test and measure

```sh
cargo test -p galaxy
cargo run -p galaxy --release --example speed      # making stars
cargo run -p galaxy --release --example zoom       # finding what is in view, frame by frame
cargo run -p galaxy --release --example census     # counts every system, which takes minutes
```

The browser test opens the built galaxy in Chrome:

```sh
cd map3d/browser-test
npm ci
npm run galaxy
```
