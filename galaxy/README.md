# galaxy

Mimir's galaxy, written in Rust and compiled to WebAssembly: about 400 billion star systems, and a way to fly from all of them down to one. None of them is stored. Each comes from its address and one seed, and is the same on every device.

> **Status: started.** The galaxy is the map of every campaign in the app, and [`index.html`](index.html) is a page to try it on.

## How it works

**An address says where a system is.** The galaxy lies in a cube 131,072 light years wide, which is cut into eight again and again, down to cubes of 16 light years. The cube and a number inside it make up the address, which fits in 60 bits, or twelve letters such as `DHH5-ZZQ1-M04T`. Any system can be found from its address alone, in about 30 nanoseconds, without making any other.

**Every size of cube has stars of its own.** The large cubes hold the few stars that can be seen across the galaxy, and the smallest hold the red dwarfs, which are seven out of eight. So a cube far away stays closed: whatever is inside is too faint to see. Each level of zoom needs about the same number of cubes, and the work for a frame does not depend on the size of the galaxy.

**The number of stars in view is fixed, and the distance follows.** After each frame, stars become visible from a little further away or a little closer, until there are as many as the device should draw. A star fades in from nothing at that distance, so none ever pops up.

**A star is eight bytes**, on the processor and on the graphics chip: its place in its cube, how bright it is, and its kind. They live in a pool that never grows, and the cubes that were out of view the longest make room for new ones. Making room means going through the whole pool, so once nothing is left to drop, it does not try again before the next frame. The chip fetches the stars from one texture, so everything is drawn with a single call.

**A fast flight does not wait for stars.** A frame only puts a fixed amount of work into new ones, the brightest first, and the others follow in the next frames. A rough count of those that are missing already tells how far the view should reach, so hardly any are made for nothing.

**Places are exact everywhere.** The eye is kept in 64-bit numbers, and the chip only gets differences to it. Near a star on the far side, the view is as steady as in the middle.

**The haze is the same galaxy.** The light between the stars is painted from the map that also decides how many stars there are, so both always agree. It is only painted again when it would look different.

**The galaxy is the same to the last bit.** Devices differ in the last digits of functions such as `exp` and `sin`, and one digit can decide whether a star exists. [`exact.rs`](src/exact.rs) uses only operations that the IEEE standard makes exact. A test compares a number made from thousands of stars between a normal program and a browser.

**Planets come from the address too.** Each system has 3, 5 or 7 of them, with a type, a look, a size and an orbit. The number is odd, so two players cannot hold half each. Only famous systems of a setting can have an even number. An address with a number behind it, such as `DHH5-ZZQ1-M04T.3`, is one planet.

**Every system has a name of its own, and the name leads back to it.** There is no list of names. [`ranks.rs`](src/ranks.rs) gives each system a number, by giving every part of space as many numbers as it could need, and finds the address of each number. [`names.rs`](src/names.rs) scrambles the number, so that neighbours have nothing in common, and writes it with the syllables of [`sounds.rs`](src/sounds.rs). Every step can be undone. The brightest systems have one short word, bright ones a longer word, and all others two words. Planets have the name of their system and a number, such as `Hedor Wynth III`. Each zone has one of six sounds, and no name can be said in two of them. A few syllables together would be rude in English or Portuguese, so one vowel gets a mark there. If a famous system of a setting has the name of another system, that one gets a mark too. A player cannot give anything a name that something else in the galaxy has.

**A search has nothing to look up, so it makes the systems again.** A whole name or the number of a planet leads straight there. For everything else, [`search.rs`](src/search.rs) goes outwards from a place in shells and passes by zones where nothing can fit, so what it finds is the closest there is, and it can say how far it has looked. It checks names as numbers, without writing them. [`search.js`](search.js) runs it in a worker, away from the page.

**A finger may miss.** A tap on a name means that system. Otherwise, bright systems and those that players know count for more, and if several could be meant, the page asks which one. With a mouse, the system under it shows its name before a click.

**A War only keeps what happened.** That is one list for all of its campaigns: where each began, games, changes to planets and systems, jumps, and the choice of a setting. [`war.rs`](src/war.rs) goes through the list and works out who holds what, which systems are in play and where the players of each campaign are, with the same rules in the app and on the server. A game is in the list once another player has confirmed it. Taking something back removes its entry and counts the rest again. A campaign with 200 games is a few kilobytes, however large the galaxy is.

**The war can be played back.** Counting a campaign also notes what each game changed. [`replay.rs`](src/replay.rs) adds those changes up to a game, which gives who held what then without keeping a second history. A result that is corrected or removed is not in the list any more, so it is not in the replay either. It also finds the turning points, such as a system that falls or a new leader. For each game, the view flies into the system to the planet that was fought over, and to the next one there without leaving. [`orrery.rs`](src/orrery.rs) places the planets close together and large around their star, so that all of them can be seen. They have the look of the 3D map of their system, with the same colours, seas, clouds and rings, but simpler ground, as they are painted anew in each picture. The star has its own colour. A planet is tinted in the colour of the player who holds it, and when it is taken, the new colour runs over it from where the battle was. The others keep theirs. A system only falls when one player holds every planet of it. Fleets, weapon fire and explosions show each battle. A turning point also shakes the view, flashes once and sends a ring across the galaxy, and at the end every system lights up in turn. Nothing of that happens for people who ask their device for less motion.

**A setting lies on top.** It is a file with zones, a rift and systems that have a fixed place and name. See [below](#settings).

Players keep addresses, so the galaxy must not change once campaigns use it. A test fails when it does.

## How it is built up

| Part | Job |
| --- | --- |
| `address.rs`, `exact.rs` | Cubes, addresses, and arithmetic that is the same everywhere |
| `shape.rs`, `stars.rs`, `kind.rs` | How many stars are where, which ones, and what they are |
| `ranks.rs`, `names.rs`, `sounds.rs` | What they are called, and which system a name belongs to |
| `search.rs`, `search.js` | Finding systems by what they are like |
| `place.rs`, `planets.rs` | The address of a system or a planet, and the planets of each system |
| `war.rs` | Who holds what, who may do what, and the numbers behind it in `RULES` |
| `replay.rs` | Who held what after each game, and which games were turning points |
| `orrery.rs` | The planets of a system as the replay shows them, and where to look at them from |
| `setting.rs`, [`settings/`](settings) | Zones, rifts and famous systems |
| `sight.rs`, `pool.rs` | What can be seen, and where its stars are kept |
| `camera.rs`, `voyage.rs`, `gesture.rs` | Where the view is, and how fingers and flights move it |
| `web/`, `shaders/` | Everything that needs a browser. Only with the feature `page` |
| [`build.rs`](build.rs) | Leaves the comments out of the shaders, so that nobody has to download them |

[`web`](../web/README.md) and [`api`](../api/README.md) can use the crate without that feature, to work with addresses and the rules.

## Rules

These are the rules that the app has today, and all their numbers are in `RULES`. The [feature specs](../docs/feature_specs.md#map) change some of them, which is not built yet:

- Any player can change a system and its planets until it is in play, and then only the owner can, and only the name ([#91](https://github.com/DiogoBettencourt/Mimir/issues/91) and [#92](https://github.com/DiogoBettencourt/Mimir/issues/92)).
- Both players choose a planet, in a system they have reached ([#169](https://github.com/DiogoBettencourt/Mimir/issues/169)).
- Warp jumps are the only way to travel, cannot be turned off, and have a danger level ([#130](https://github.com/DiogoBettencourt/Mimir/issues/130)).

Today:

- Players hold planets, with whichever kill team took them. That team is the garrison.
- One win takes a planet that nobody holds. Taking one from another player needs two wins in a row there. A win of the holder starts the count again.
- The campaigns of a War share who holds what, and which systems are in play. A win counts the same in each of them.
- A system is in play once a campaign began there, a player jumped there or a game there counted. A jump cannot be taken back once something else happened where it went.
- Whoever holds more than half of the planets of a system holds the system.
- Only the holder of a planet changes its name, type, look and size. Only the holder of a system changes its name, its orbits and the number of its planets.
- Two players plan their next game together, and the one with fewer planets chooses where.
- With warp travel, a player can only choose a place in the system they are in. If nobody is behind, either of the two has to be there. The other one follows for the game. A jump goes up to 10,000 light years. In each campaign, everyone starts where it began, with two jumps, and each game brings both players one more. A War can turn warp travel off.

`cargo run -p galaxy --release --example campaign` plays 2,000 campaigns of half a year, with 65 games each around a home system with five planets:

| Players | Somebody first holds the system after | The leader ends with |
| --- | --- | --- |
| 2, equally strong | 6 to 10 games | 60% of the planets |
| 2, one wins 80% of the games | | 66% of the planets |
| 3 | 13 to 17 games | 46% of the planets |
| 4 | In almost half of the campaigns, nobody does | 42% of the planets |

It assumes that everybody fights over the same five planets. In a real campaign, players can go elsewhere.

## Settings

The [feature specs](../docs/feature_specs.md#map-1-galaxy-map) have the same galaxy in every War, so importing a setting will be removed, and famous systems will have an odd number of planets ([#131](https://github.com/DiogoBettencourt/Mimir/issues/131)). Until then:

A setting is a JSON file that a player imports in the galaxy settings. [`settings/standard.json`](settings/standard.json) is what a campaign has without one.

| Field | What it is |
| --- | --- |
| `name` | What the setting is called |
| `home` | The name of the landmark where everyone starts, in a campaign that has not begun yet |
| `zones` | Each has a `name`, a `colour` such as `#58b2ff`, and an `outline`, a list of points. It can have a `label`, the point for its name, `kinds`, the types of planets it has more of, and `sound`, how the names of its systems sound: `plain`, `solemn`, `harsh`, `soft`, `ancient` or `clipped`. Where zones overlap, the first one counts |
| `rifts` | Each has a `name`, a `colour`, a `width` and a `path`, a list of points |
| `landmarks` | Systems with a fixed `name` and up to 11 `planets` with a name and a type, from the star outwards. Each has a place, `at`. The import finds the star there and writes down its `address` instead |

A point is `[east, south]` in light years from the middle. The disc reaches about 60,000 in each direction.

Zones cost next to nothing to draw. They become one small picture when the setting is chosen, and the haze looks it up once for each pixel. A system where someone has fought keeps its planets and name, whatever setting comes later.

## Numbers

Measured on 29 December 2026 on a cloud machine with 4 virtual processors and **no graphics chip**. So there are no frame rates here: they have to be measured on real devices, with the button **Measure speed**.

| What | Result |
| --- | --- |
| Star systems, counted one by one | 400,285,529,423, in 14.1 billion cubes that have room for stars. Counting took 6 minutes on 4 threads |
| Making stars, on one thread | 370 to 420 million a second in the four smallest sizes of cube, which hold all but 0.03% of the systems. 1 to 46 million a second in the others, where each star is checked against the map |
| Finding what is in view, while falling from the whole galaxy to one star in 5 seconds | 0.55 ms a frame with 250,000 stars, 0.25 ms with the 90,000 that phones get. Half of the frames take less than 0.25 ms. A few take longer, when many cubes are new |
| The slowest frame while moving fast, all code in a browser at 1920 × 1080 | About 8 ms on flights between stars, 5 ms with a wheel, 17 ms while dragging. Before 30 December 2026, it was 133, 13 and 83 ms, because a full pool was searched again for every new cube. The target is 16 ms. The example `rush` measures the largest part of it |
| Choosing the stars that get a name, three times a second | 0.1 to 0.3 ms. It looks through the pool, and leaves out cubes that are too far away. When it still made the stars again, it could take over 50 ms in a browser |
| Systems made during that fall | 4.2 million, or 0.001% of the galaxy |
| Drawn at once | About 250,000 stars on a computer and 90,000 on a phone, in one call |
| Memory for the stars | 7 MB on a computer and 2.2 MB on a phone, and as much again on the graphics chip. It does not grow |
| Making a name, and finding a system by its name | About 4 µs and 3 µs, anywhere in the galaxy. The numbers behind it take 4 ms to work out, once |
| Finding 30 systems by the beginning of a name | 6 to 9 ms. With the whole first word of two, 0.3 to 0.8 seconds, because few systems share one |
| Finding 30 systems by their zone, planets or number of planets | 1 to 21 ms |
| Tapping 16 pixels next to one of the 60 brightest stars on a phone | Used to choose the right one 4 to 8 times. Now it opens, or is on the list that the page offers, 58 to 60 times |
| Going back to an earlier game in the replay | 0.4 µs in a campaign with 20 games, 3 µs with 200 and 12 µs with 2,000. Counting such a campaign again takes 0.1, 0.5 and 2.7 ms |
| Playing the replay, 24 games in 6 systems | 3.9 ms for all code in a frame, on a processor slowed down four times and with the stars of a phone. A flight to one star took 10 ms there. With those of a computer and at full speed, 2.2 and 3.5 ms. This leaves out what the graphics card does |
| Start | 50 ms for the map of the galaxy |
| Download | 419 kB, or 180 kB compressed with gzip |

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
cargo run -p galaxy --release --example rush       # the slowest frames while moving fast
cargo run -p galaxy --release --example search     # finding systems
cargo run -p galaxy --release --example names      # making names, and finding systems by them
cargo run -p galaxy --release --example campaign   # playing campaigns with the rules
cargo run -p galaxy --release --example replay     # going back to an earlier game
cargo run -p galaxy --release --example census     # counts every system, which takes minutes
```

The browser test opens the built galaxy in Chrome:

```sh
cd map3d/browser-test
npm ci
npm run galaxy
```
