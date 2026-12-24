# map3d

Mimir's 3D star map, written in Rust with [Bevy](https://bevy.org/) and compiled to WebAssembly. [`web`](../web/README.md) loads it only on the map screen.

> **Status: not built yet.** This is milestone 0: three generated planets in one system that can be clicked on a phone.

## What it shows

- Systems and planets joined by warp routes, in faction colours, with orbit, zoom and click controls.
- Planets generated in the browser from a seed and a type: hive, death, ice, desert or forge. The same seed and type must always give the same planet.
- Noise-based terrain, with atmosphere and cloud shaders, and effects for storms and battle scars.

It draws only the map data it is given. Fog of war is applied by the API, so unscouted content never reaches this crate.

## Targets

| Target | Limit |
| --- | --- |
| Speed | At least 30 frames per second on a mid-range phone |
| Size | Every hosted file under 25 MiB |

Measure both at the end of milestone 0. If either is missed, the 3D view switches to Three.js with TypeScript. Weak devices get the plain 2D map in `web`.

To keep the file small, turn off Bevy's default features and enable only what the map uses. Build for WebGL2: Bevy's WebGPU support is still experimental, and a WebGPU build does not run in browsers without it.

## Build

Install the tools listed in the [main README](../README.md#requirements). From the repository root:

```sh
cargo build -p map3d --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir map3d/pkg --out-name map3d \
  target/wasm32-unknown-unknown/release/map3d.wasm
wasm-opt -Oz --output map3d/pkg/map3d_opt.wasm map3d/pkg/map3d_bg.wasm
mv map3d/pkg/map3d_opt.wasm map3d/pkg/map3d_bg.wasm
```

Check the size:

```sh
ls -lh map3d/pkg/map3d_bg.wasm
```

`map3d/pkg/` is build output and should not be committed.
