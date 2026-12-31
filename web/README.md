# web

Mimir's interface, written in Rust with [Leptos](https://leptos.dev/) and rendered in the browser. It covers everything except the 3D views, which come from [`galaxy`](../galaxy/README.md) and [`map3d`](../map3d/README.md).

> **Status: started.** Players can sign in, start and join Wars, invite others into them, and join and edit their campaigns. The first page lists the Wars and leads with their next game, on its planet in 3D. A campaign opens on its galaxy in 3D, with what comes next and who holds how much. Its other pages are next to it: its kill teams with their operatives, and their factions. Whoever plays in the War but has not joined the campaign can look at all of it. Outside a campaign, players fill in the stats and rules of their kill teams, which then show on the pages of the teams and operatives that use them. They list the terrain that the group owns and build missions with it on a board seen from above. Two players can plan their next game on a planet, which leads the start of the campaign and starts a fight there. Afterwards someone records who won, another player confirms it, and the planet can change hands. They write stories, link them to planets and star systems, factions, kill teams, operatives and each other, choose who can read them, and search them. The chronicle tells the games and those stories that have a place in it as one history, and the page of a relic shows who held it. The replay plays the war back in the galaxy, game by game.

## Screens

Sign-in, Wars with the next game, a War with its campaigns and players, galaxy, system view, planet page, codex, chronicle, team, operative, stats and rules, battle report, terrain, missions with their board, galaxy settings, and campaign settings.

## How it is built up

| Part | Job |
| --- | --- |
| `main.rs` | The navigation, and which address opens which screen. Without an account, every address opens the sign-in screen |
| `account.rs` | Signing in and out. Screens behind the sign-in screen can use the player's account with `expect_context::<User>()` |
| `front.rs` | The first page: the Wars of the player, led by the next game, and the planet behind them and behind the sign-in screen |
| `wars.rs` | Starting a War and joining one, and the page of a War: its campaigns, its players and its invite codes |
| `campaign.rs` | A campaign with its navigation, the menu under its name, where the galaxy is shown, and its settings. Everything inside can use the campaign with `expect_context::<Open>()` |
| `factions.rs` | The factions: their list in the settings of the campaign, their pages, and adding, editing and removing them |
| `game.rs` | The next games: planning them, changing them and calling them off |
| `games.rs` | The games that were played: recording, confirming and correcting them, their pages, the question whether a report is right, and the latest ones under the galaxy |
| `chronicle.rs` | The chronicle: the games and the stories as one history, its views of only one of them, what happened at one place or to one team, and choosing a place in it |
| `teams.rs` | The kill teams and their operatives: their pages, with the operatives, the rules and the history of a team apart, and adding and editing them |
| `pictures.rs` | The pictures of a story: adding them to it, and showing them. A script in `index.html` makes them smaller |
| `stories.rs` | The codex, which is a view of the chronicle: the list of stories and the search, their pages, writing them, and the stories on the pages of what they are about |
| `sheets.rs` | The sheets with the stats and rules of kill teams: the list, their pages, and earlier versions. Teams and operatives show parts of them too |
| `terrain.rs` | The terrain that the group owns: the list, and the form for a piece with its outline. Also the latest changes of a list, with undo |
| `missions.rs` | The missions: the list, their pages and their texts, choosing one for the next game, and the one that a game was played with. `Way` keeps the way back to the campaign in the address, because these pages belong to no campaign |
| `board.rs` | The board: drawing it to scale, and building it by touch, mouse and keyboard. Changes that are not saved stay on the device until the browser tab closes |
| `sheet_form.rs` | Filling in a sheet: the forms for an operative with its weapons, and for a rule |
| `page.rs` | What `index.html` shows before the app is there |
| `map3d.rs` | What the app uses of `map3d` |
| `galaxy.rs`, `galaxy/` | The galaxy: the start of a campaign, its other pages and its settings, who holds what, what a game changes there, choosing the planet of a game, the views of the stars and of one system in `sky.rs`, the search in `search.rs`, the replay of the war in `replay.rs`, and changing planets and systems in `build.rs`. The rules are in [`galaxy`](../galaxy/README.md) |
| `components.rs` | Shared parts: `Screen`, `Emblem`, `Sending` for forms, `Menu` for what only some players need now and then, and `Load`, which shows that something is loading, what went wrong or the result |
| `api.rs` | Requests to the API, and its errors |
| [`style.css`](style.css) | The look. Colours are set once, at the top |
| [`prototype/`](prototype/README.md) | The app with sample data instead of a server, for a website that only has files |
| `fonts/` | [Newsreader](https://github.com/productiontype/Newsreader), [Figtree](https://github.com/erikdkennedy/figtree) and [Cinzel](https://github.com/NDISCOVER/Cinzel), under the SIL Open Font License. They come from Mimir itself, so that no one else learns who plays |
| `pictures/` | The planet of the sign-in screen, and one of each kind, which show [until the real one is drawn](#the-first-page) |
| [`index.html`](index.html) | What shows before the app runs, or when it cannot start |

Use `Load` for everything that comes from the API, so that no screen forgets the loading and error states.

## Rules for this crate

- **Phone first.** Every screen must be readable and usable on a phone.
- **3D is optional.** Load `galaxy` only in a campaign, and `map3d` only when a page shows planets, as the first one does. Every page must work without them. Lists and the search then lead to every place.
- **No secrets in the browser.** Show what the API returns. Never fetch hidden content and hide it here, because players can read anything the browser receives.
- **Links know the folder.** Use `A` from `components.rs`, not the one of the router, because the [prototype](prototype/README.md) is in a folder of its website.
- **No rules here.** Use the ones in [`shared`](../shared/README.md) and [`galaxy`](../galaxy/README.md).

The look is an atlas in near-black and off-white:

- **The galaxy is never far.** On a computer it is next to every page. A campaign opens on it, also on a phone, where it is over its own pages, those of its places and those of games. It shows the system or the planet of the page. It does not run while nobody sees it. Pressing a star or a planet opens its page.
- **Few names among the stars.** The galaxy shows a few at a time, and none covers another.
- **Colour belongs to the players and the factions.** A dot in the colour of a player marks what they hold and won, always next to a name. A faction has an emblem in its colour, so that colour alone never tells them apart. The colour of a player follows from the place in the list, and players choose the colour and the emblem of a faction, or upload an icon, which has a frame in that colour.
- **One main action per page**, as a white button. What players rarely need is behind three dots next to it, or in the menu under the name of the campaign.
- **Say things once.** A list has one page. What needs an answer from the player shows only while it does.
- **Few boxes.** Lines and space divide a page.
- **Nothing that leads nowhere.** A section appears in the navigation once it does something, and nothing on the screen is made up.
- **Own words for rules.** Fields for rules ask players to write in their own words, and no example or placeholder comes from a real rulebook.
- **Plain words.** Say "Wars", not "Terminal".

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

On 29 December 2026, the app took 5,105 kB, of which 5,037 kB is WebAssembly (1,653 kB compressed with gzip). The pages of the galaxy are about 1,140 kB of that, and those of terrain and missions about 760 kB. The fonts add 94 kB. Each picture of a planet adds 95 to 220 kB, and the browser only loads the one that it shows. The galaxy adds [419 kB](../galaxy/README.md#numbers), which the browser only loads in a campaign, on a phone only when a page shows it, as the first one does, and the planets [about 330 kB](../map3d/README.md#targets), which it loads for the first page, or once a player looks at them.

## The first page

It shows at once, before the app has loaded:

- [`index.html`](index.html) is the sign-in screen, with the same HTML as in `account.rs`. The browser test checks that nothing moves when the app takes over.
- For a player who has been here before, a script in it shows their own first page as it was on the last visit, from the local storage of the browser. Signing out forgets it.
- What someone presses or types before the app is there, the app does or keeps.

The planet takes a while to draw. Until it is complete, a picture shows: of this very planet from the last visit, about 300 kB in the local storage, or else a usual one of the same kind from `pictures/`. It stays where a planet cannot be drawn. The map only starts once the picture shows, because that can keep the browser busy.

When planets, ships or this page look different, make the pictures again, after building the [prototype](prototype/README.md#build):

```sh
cd web/browser-test
node pictures.mjs
```

## Test

The browser test opens the [built app](#build) in Chrome, with a stand-in for the API. It checks, on a phone and a wide screen, the first page with and without 3D, the navigation, the menus, the galaxy with and without 3D, the pages of factions, kill teams and operatives, adding, changing and removing a faction, its icon, planning, recording and confirming a game, the history of operatives, reading, writing and searching stories, adding pictures to them, the chronicle, who held a relic, changing planets and systems, finding systems and choosing stars there, importing a setting, the replay of the war with and without 3D, filling in the stats and rules of a kill team, listing terrain, building a board by touch, mouse and keyboard, choosing a mission, the mission that a game keeps, signing in and out, invite codes, Wars, joining and looking at campaigns, the loading, empty and error states, contrast and labels with [axe](https://github.com/dequelabs/axe-core), the keyboard focus, and that everything fits a small phone:

```sh
cd web/browser-test
npm ci --ignore-scripts
npm test
```

`npm run prototype` does the same for the [prototype](prototype/README.md), once that is built.

To use Edge instead, set the environment variable `BROWSER` to `msedge`. Pictures of the screens are saved in `pictures/`. On GitHub they are attached to each run of the checks.

The 3D views load and run in every test, but only the tests that call `drawMap` fill in its pixels, because that is slow without a graphics chip. In the pictures of the other tests, they are dark. How the planets look is checked by the [test of `map3d`](../map3d/README.md#test).
