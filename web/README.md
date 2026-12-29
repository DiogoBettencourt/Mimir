# web

Mimir's interface, written in Rust with [Leptos](https://leptos.dev/) and rendered in the browser. It covers everything except the 3D map, which comes from [`map3d`](../map3d/README.md).

> **Status: started.** Players can sign in, start, join and edit campaigns, and invite others. A campaign shows its map in 3D, next to its pages or on a phone in a section of its own: an overview, its planets, its factions, its kill teams with their operatives, and its players. Outside a campaign, players fill in the stats and rules of their kill teams, which then show on the pages of the teams and operatives that use them. They list the terrain that the group owns and build missions with it on a board seen from above. Players can plan the next game between two kill teams, which leads the overview and starts a fight on the map. Afterwards they record who won, and another player confirms it. They write stories, link them to planets, factions, kill teams, operatives and each other, choose who can read them, and search them. The chronicle tells the games and those stories that have a place in it as one history, and the page of a relic shows who held it.

## Screens

Sign-in, galaxy, map, system view, planet page, codex, chronicle, team, operative, stats and rules, battle report, terrain, missions with their board, and campaign settings. A secret pool is [to be decided](../docs/spec.md#to-be-decided).

## How it is built up

| Part | Job |
| --- | --- |
| `main.rs` | The navigation, and which address opens which screen. Without an account, every address opens the sign-in screen |
| `account.rs` | Signing in and out. Screens behind the sign-in screen can use the player's account with `expect_context::<User>()` |
| `campaigns.rs` | The list of campaigns, and starting or joining one |
| `campaign.rs` | A campaign with its map and navigation, where the map is shown, its overview, and its settings. Everything inside can use the campaign with `expect_context::<Open>()` |
| `planets.rs` | The pages about planets, and about the factions that hold them |
| `game.rs` | The next game: planning it, changing it and calling it off |
| `games.rs` | The games that were played: recording, confirming and correcting them, their pages, and the latest ones on the overview and under the map |
| `chronicle.rs` | The chronicle: the games and the stories as one history, and choosing a place in it |
| `teams.rs` | The kill teams and their operatives: their pages, and adding and editing them |
| `stories.rs` | The codex: the list of stories and the search, their pages, writing them, and the stories on the pages of what they are about |
| `sheets.rs` | The sheets with the stats and rules of kill teams: the list, their pages, and earlier versions. Teams and operatives show parts of them too |
| `terrain.rs` | The terrain that the group owns: the list, and the form for a piece with its outline. Also the latest changes of a list, with undo |
| `missions.rs` | The missions: the list, their pages and their texts, and choosing one for the next game. `Way` keeps the way back to the campaign in the address, because these pages belong to no campaign |
| `board.rs` | The board: drawing it to scale, and building it by touch, mouse and keyboard. Changes that are not saved stay on the device until the browser tab closes |
| `play.rs` | The page to play from: only the own kill team of the player, to read and not to edit |
| `sheet_form.rs` | Filling in a sheet: the forms for an operative with its weapons, and for a rule |
| `space.rs` | The 3D map with the names on it. The page that is open decides which planet it shows |
| `galaxy.rs`, `galaxy/` | The galaxy: its pages, the views of the stars and of one system in `sky.rs`, the search in `search.rs`, and changing planets and systems in `build.rs`. The rules are in [`galaxy`](../galaxy/README.md) |
| `chart.rs` | The flat map, for devices that cannot show the 3D map |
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
- **3D is optional.** Load `map3d` only in a campaign. Every page must work without it, and weak devices get a plain 2D map.
- **No secrets in the browser.** Show what the API returns. Never fetch hidden content and hide it here, because players can read anything the browser receives.
- **No rules here.** Use the ones in [`shared`](../shared/README.md).

The look is an atlas in near-black and off-white:

- **The map is never far.** On a computer it is next to every page. On a phone a campaign opens on its overview, and the map has its own section and fills the screen there. The page of a planet shows that planet on it. It does not run while nobody sees it. Pressing a planet opens its page.
- **Few names on the map.** A planet shows the emblem of its holder. Its name appears when the mouse or the keyboard points at it, there or in a list, and while the map flies to it. Only the planet of the next game always has its name.
- **Only the galaxy has names among the stars.** It shows a few at a time, and none covers another.
- **Colour belongs to the factions.** Each has an emblem in its colour, so that colour alone never tells them apart. The emblem follows from the place of the faction in the list.
- **One main action per page**, as a white button.
- **Few boxes.** Lines and space divide a page.
- **Nothing that leads nowhere.** A section appears in the navigation once it does something, and nothing on the screen is made up.
- **Own words for rules.** Fields for rules ask players to write in their own words, and no example or placeholder comes from a real rulebook.
- **Plain words.** Say "Campaigns", not "Terminal".

Browsers block audio until the user interacts with the page, so start sound only after a tap or click.

## Run

Start the [API](../api/README.md#run) first, then, from `web/`:

```sh
trunk serve
```

The interface opens on <http://localhost:8080>. [`Trunk.toml`](Trunk.toml) passes API calls on to the local Worker.

## Build

[Build `map3d`](../map3d/README.md#build) and [`galaxy`](../galaxy/README.md#build) first, because the app contains them. `trunk serve` needs that too. Then, from `web/`:

```sh
trunk build --release
```

The result goes to `web/dist/`, which the API Worker serves. Each file must stay under Cloudflare's 25 MiB limit.

On 29 December 2026, the app took 5,117 kB, of which 5,018 kB is WebAssembly (1,649 kB compressed with gzip). The pages of the galaxy are about 1,140 kB of that, and those of terrain and missions about 760 kB. The fonts add 94 kB and the picture 52 kB. The 3D map adds [about 260 kB](../map3d/README.md#targets), which the browser only loads in a campaign, and the galaxy [360 kB](../galaxy/README.md#numbers), which it only loads when a player opens it.

## Test

The browser test opens the [built app](#build) in Chrome, with a stand-in for the API. It checks, on a phone and a wide screen, the navigation, the map in 3D and flat, the pages of planets, factions, kill teams and operatives, planning, recording and confirming a game, the history of operatives, reading, writing and searching stories, the chronicle, who held a relic, taking and changing planets in the galaxy, finding systems and choosing stars there, importing a setting, filling in the stats and rules of a kill team, listing terrain, building a board by touch, mouse and keyboard, choosing a mission, signing in and out, invite codes, campaigns, the loading, empty and error states, contrast and labels with [axe](https://github.com/dequelabs/axe-core), the keyboard focus, and that everything fits a small phone:

```sh
cd web/browser-test
npm ci --ignore-scripts
npm test
```

To use Edge instead, set the environment variable `BROWSER` to `msedge`. Pictures of the screens are saved in `pictures/`. On GitHub they are attached to each run of the checks.

The 3D map loads and runs in every test, but only the tests that call `drawMap` fill in its pixels, because that is slow without a graphics chip. In the pictures of the other tests, the map is dark. How the planets look is checked by the [map's own test](../map3d/README.md#test).
