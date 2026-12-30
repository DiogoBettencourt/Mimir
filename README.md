# Mimir

Mimir is an invite-only web app for a group of friends who play Kill Team campaigns. The games are the main focus: Mimir records them and gives them a story, with a galaxy in 3D, a chronicle, a shared codex and the histories of the operatives who fought. It is designed to run on free hosting tiers.

The games themselves are played on the tabletop. Afterwards, players record who won, which becomes part of the story and can change who holds a planet.

> **Status: early prototype.** Only the 3D views in [`galaxy`](galaxy/README.md) and [`map3d`](map3d/README.md), the first [database tables](api/migrations), their types in [`shared`](shared/README.md), a [server](api/README.md) that handles sign-in and invite codes and can start campaigns, let players join them, edit their settings, add kill teams and operatives, fill in their stats and rules, list the terrain they own, build missions with it, plan the next game, record and confirm results, write and search stories, give them a place in the chronicle, and undo changes, and an [interface](web/README.md) with screens for those and a campaign's galaxy in 3D, factions, kill teams, games, stories and chronicle exist so far. The other setup, deployment and backup steps below describe the planned layout. They start working as each crate lands, and should be corrected here if the code ends up different.

## What it does

- **Battles:** after a game on the tabletop, one player reports what happened and another confirms it. The battle joins the chronicle, and the planet can change hands.
- **Teams:** each operative has a history of battles, scars, kills, nicknames and rivalries, and the fallen have a memorial. Players fill in the stats and rules of their teams once, in their own words, and have them at hand in every campaign. Mimir ships none.
- **Map:** a [galaxy](galaxy/README.md) of full size, where players hold planets and star systems. Each planet opens its story, and a replay shows how planets changed hands.
- **Story:** a codex of planets, factions, characters, relics and events, plus a chronicle of battle reports and written entries. Entries can be public, or private to the author and one other player.
- **Planet and system builder:** whoever holds a planet or a star system decides what it is like.
- **Campaign builder:** campaigns can be created without code.
- **Mission builder:** players build missions for the tabletop without code, with the terrain the group owns drawn as simple shapes at real scale. It is for planning a game and setting up the table.

Some features from the first plan, such as Renown, fog of war and the secret pool, are [to be decided](docs/spec.md#to-be-decided).

Out of scope: chat, private messages, in-app diplomacy, scheduling, RSVPs, notifications, painting features, and a roster builder that checks teams against the official rules.

### Access

Mimir is built for groups of friends who trust each other, so there is no game master (GM) role. Every player can edit everything they can see: the map, lore, teams, battles and campaign settings. Only the stats and rules that a player filled in are theirs to change, and others copy them. Nothing needs approval, except that another player confirms each battle result.

Two things keep this safe and fun:

- **Undo:** every change is logged with who made it, and any player can undo it.
- **Secrets:** private lore is visible only to its author and the player it is shared with.

### Secret pool

> Whether Mimir gets a secret pool and a mission library is [to be decided](docs/spec.md#to-be-decided). This section and the next describe the plan so far.

With no GM, the app keeps the surprises:

1. Any player adds ideas to the pool. Until an idea is drawn and revealed, only its author can see it.
2. The app draws ideas at random and tells nobody what it drew. A secret objective is shown only to the player it is for.
3. Everyone sees the idea when it comes into play.

The pool ships with ready-made original entries, so a campaign can start before anyone has written any. Authors will recognise their own ideas when they appear, and anyone who reads the ready-made entries in this repository will spoil them for themselves.

### Choosing a mission

The draw is only the default. Any player can choose the mission for a battle at any time before it is played, including in a campaign already under way:

- Pick one from the mission library, write a new one, or use one of your own ideas from the pool.
- A chosen mission replaces the drawn one and is visible to everyone. If the drawn mission was still secret, it goes back into the pool unseen.
- Twists and secret objectives can still be drawn in secret on top of it, or turned off for that battle.

New accounts need an invite code, which any player can create. The very first account uses a [setup code](#first-time). Sign-in uses Discord only, so the app stores no passwords.

## How it fits together

| Crate | Purpose | Built with |
| --- | --- | --- |
| [`shared`](shared/README.md) | Types and rules used by the other crates | Rust |
| [`web`](web/README.md) | Interface: every screen except the 3D view | Leptos, client-side rendered |
| [`map3d`](map3d/README.md) | The planets of a star system in 3D, loaded only on the first page and when a player looks at them | Rust and WebGL2, compiled to WebAssembly |
| [`galaxy`](galaxy/README.md) | The galaxy, its rules and its view, loaded only in a campaign | Rust and WebGL2, compiled to WebAssembly |
| [`api`](api/README.md) | Sign-in, access checks, data and campaign changes | Cloudflare Workers with workers-rs |

The [technical spec](docs/spec.md) describes every planned feature. Data lives in Cloudflare D1 (SQLite) and images in Cloudflare R2. One Worker serves both the API, under `/api/`, and the built web files.

## Setup

### Requirements

- [Rust](https://www.rust-lang.org/tools/install) through rustup, which installs the version pinned in [`rust-toolchain.toml`](rust-toolchain.toml)
- [Node.js](https://nodejs.org/) 22.19 or newer, to run the tests of the database and the server, and Wrangler, Cloudflare's command-line tool
- [Binaryen](https://github.com/WebAssembly/binaryen), which provides `wasm-opt`
- On Windows, the C++ build tools that Rust [needs for linking](https://rust-lang.github.io/rustup/installation/windows-msvc.html). Any edition of Visual Studio with the "Desktop development with C++" workload has them. Rust's GNU version also works and needs no Visual Studio: run `rustup set default-host x86_64-pc-windows-gnu` before installing the toolchain. To build `api` and `web`, it also needs GCC and binutils on the `PATH`, for example from [MSYS2](https://www.msys2.org/).
- A Discord account, to create the sign-in application

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cargo install --locked wasm-bindgen-cli
```

The `wasm-bindgen-cli` version must match the `wasm-bindgen` version in `Cargo.lock`. If they differ, reinstall it with `--version <version from Cargo.lock>`.

### Discord sign-in

1. Create an application in the [Discord developer portal](https://discord.com/developers/applications).
2. On its OAuth2 page, add the redirect `http://localhost:8080/api/auth/callback` and save. It has to match exactly. Leave "Public Client" off. Mimir needs no bot and none of the page's URL generator.
3. Copy the client ID and the client secret from the same page into `api/.dev.vars`. This file must stay out of git, and the secret out of chats and issues. If it gets out, reset it on that page.

```ini
DISCORD_CLIENT_ID=your-client-id
DISCORD_CLIENT_SECRET=your-client-secret
SETUP_CODE=any-long-random-text
```

### Run it locally

[Build the 3D map](map3d/README.md#build) and [the galaxy](galaxy/README.md#build), which the interface contains. Then run `trunk build` once in `web/`, because the Worker expects `web/dist/` to exist. After that, use two terminals, both starting at the repository root:

```sh
# Terminal 1: API on port 8787, with a local database
cd api
npm ci --ignore-scripts
npx wrangler d1 migrations apply mimir --local
npx wrangler dev
```

```sh
# Terminal 2: interface on port 8080, passing /api/ on to port 8787
cd web
trunk serve
```

Open <http://localhost:8080>. Port 8787 answers too, but Discord only leads back to port 8080.

To sign in without Discord while debugging, see [debug sign-in](api/README.md#debug-sign-in).

### Test

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The [server](api/README.md#test) and the [interface](web/README.md#test) have tests of their own, which run them in Cloudflare's local runtime and in a browser.


The rules belong in `shared` so that they can be tested without a browser or a Cloudflare account. GitHub Actions runs these checks on every pull request, but skips the ones that the changed files cannot affect:

| Check | What it catches |
| --- | --- |
| Formatting, Clippy and tests | The commands above, and Clippy for the browser code |
| Map build, size and browser test | A map that does not build, takes more than 350 kB, or does not [load and draw in Chrome](map3d/README.md#test). The same for the galaxy, with 275 kB |
| Server | A server that does not build, or fails its [tests](api/README.md#test) |
| Web app build and browser test | An interface that does not build together with the map, or fails its [tests](web/README.md#test). The same for the [prototype](web/prototype/README.md) |
| Dependencies | Licences that do not fit, unknown sources and, when dependencies change, known vulnerabilities. The rules are in [`deny.toml`](deny.toml) |
| Workflows and links | Mistakes and security problems in the workflows, and broken links between these documents |
| All checks | Passes only if all of the above passed or were not needed. It is the only one that the `Main` ruleset needs to require, so add new jobs of the [Checks workflow](.github/workflows/checks.yml) to its `needs` list |

The rules for what each file needs are in [`needed-checks.sh`](.github/needed-checks.sh). A change to the documents only checks links, for example, and a change to `shared` builds the server, the map and the web app. Files without a rule, workflows, `Cargo.lock` and every `Cargo.toml` need all checks. The main branch always gets all of them.

Every Monday, the [Weekly checks](.github/workflows/weekly.yml) look for new vulnerabilities and test the map in Firefox and in WebKit, the engine of Safari. Dependabot suggests updates once a month.

## Prototype

The interface is also on GitHub Pages, with made-up sample data and without a server: <https://diogobettencourt.github.io/Mimir/>. It is for trying out the screens, on a phone and on a computer, and follows the main branch by itself. [Its README](web/prototype/README.md) says how it works.

## Deployment

### First time

1. Create a Cloudflare account and add the R2 subscription to it. R2 requires this even for free use.
2. Sign in and create the database and image bucket:

   ```sh
   cd api
   npm ci --ignore-scripts
   npx wrangler login
   npx wrangler d1 create mimir
   npx wrangler r2 bucket create mimir-images
   ```

3. Copy the database ID that Wrangler prints into `api/wrangler.toml`. The expected settings are in [`api`](api/README.md#configuration).
4. Follow the steps under "Every release".
5. Store the Discord credentials and a setup code for the deployed Worker. Use a long random value for the setup code, of at most 200 characters:

   ```sh
   npx wrangler secret put DISCORD_CLIENT_ID
   npx wrangler secret put DISCORD_CLIENT_SECRET
   npx wrangler secret put SETUP_CODE
   ```

6. Add `https://<your-address>/api/auth/callback` as a second redirect address in the Discord developer portal.
7. Sign in and enter the setup code as your invite code. It works only while there are no accounts. Then create invite codes for the other players.

### Every release

1. Take a [backup](#backup-and-restore).
2. Build the 3D map as described in [`map3d`](map3d/README.md#build), and the galaxy as described in [`galaxy`](galaxy/README.md#build).
3. From the repository root, build the interface, update the database and deploy:

   ```sh
   (cd web && trunk build --release)
   cd api
   npx wrangler d1 migrations apply mimir --remote
   npx wrangler deploy
   ```

### Free-tier limits

Checked against Cloudflare's documentation on 24 December 2026. Check the [Workers](https://developers.cloudflare.com/workers/platform/limits/) and [D1](https://developers.cloudflare.com/d1/platform/limits/) pages again before relying on them.

| Limit | Free plan |
| --- | --- |
| Worker CPU time | 10 ms per request |
| Worker requests | 100,000 a day |
| D1 queries | 1,000 per request; a batch counts as one |
| D1 database size | 500 MB |
| Hosted file size | 25 MiB per file |

Keep to 50 D1 queries per request, as the [spec](docs/spec.md) says, and batch them, since CPU time is also tight.

## Backup and restore

Back up regularly, and always before a release or a database migration.

**Database.** From `api/`:

```sh
npx wrangler d1 export mimir --remote --output=./mimir-backup.sql
```

The export blocks other database requests while it runs, so do it when nobody is playing. It contains private lore: store it somewhere private and never commit it. D1 cannot export a database that contains virtual tables, such as FTS5 search tables.

**Images.** Wrangler copies only one R2 object at a time. Use [rclone](https://rclone.org/s3/#cloudflare-r2) with an R2 API token to copy the whole bucket. It has pictures of private stories too, so keep the copy as private as the export:

```sh
rclone sync <your-r2-remote>:mimir-images ./mimir-images-backup
```

**Restore.** Load the export into a new, empty database, then put the new database ID in `api/wrangler.toml` and deploy:

```sh
npx wrangler d1 create mimir-restored
npx wrangler d1 execute mimir-restored --remote --file=./mimir-backup.sql
```

After this, use the new database name in the migration and export commands. For a recent mistake, [D1 Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/) can return the database to an earlier point in the last 7 days on the free plan. For a mistake inside a campaign, use the app's own undo.

## Milestones

Work on one milestone at a time, in order, and stop for review after each.

| Milestone | Done when | State |
| --- | --- | --- |
| 0. 3D prototype | Three generated planets in one system can be clicked on a phone | In progress |
| 1. Foundation | Invited users can sign in, explore the map and write lore | |
| 2. Battles | A game played on the tabletop can be recorded, and its result changes the galaxy and chronicle | |
| 3. Operatives | Every operative has a history that their games add to | |
| 4. Depth | Secrets, events, story arcs and recurring villains tie the games together | |
| 5. Builders | A new campaign can be made without code | |

Milestone 0 also has [speed and size targets](map3d/README.md#targets). The size target is met. The speed has to be measured again, because the map draws more now.

## Working on the project

Mimir is open source, and everyone is welcome to suggest ideas and add features, through an issue or a pull request.

- Keep the rules in `shared` and cover them with tests.
- Check current documentation for Leptos, workers-rs and Cloudflare limits before adding a dependency.
- Agree changes to the stack, paid services and out-of-scope features before starting them.
- Where the [spec](docs/spec.md) is silent, pick the simplest option and record it below.
- Update the READMEs in the same change as the code they describe.
- Use original placeholder content. Never add Games Workshop rules text, datacards or art.

### Decisions

| Decision | Reason |
| --- | --- |
| One Worker serves the API and the web files | One deployment and one address, so no cross-origin setup |
| `map3d` has its own small WebGL2 renderer instead of the Bevy engine | On the test phone it runs at 60 frames per second. A Bevy version ran at 21, below the target of 30. [The comparison](map3d/README.md#why-not-an-engine) has the numbers |
| Trunk builds `web` | It is the tool the Leptos book uses for client-side rendering |
| Mimir records the Kill Team games and tells their story, but does not run them | The games are the main focus, and they are played on the tabletop. Rounds, secret orders, downtime, resources and catch-up bonuses were dropped for this |
| Mimir is for before and after a game, not during it | While they play, players should look at the table and each other instead of their phones. The [live battle page](https://github.com/DiogoBettencourt/Mimir/issues/117) was dropped for this |
| Stats and rules belong to a player instead of a campaign, and only that player changes them | They are filled in once and used in several campaigns, so a change by someone else could surprise players in a campaign that they do not know about |
| No GM role; every player can edit everything they can see | Players trust each other, and changes can be undone |
| Signing in lasts 30 days, then Discord confirms it again | Short enough for a lost phone, and signing in again takes one tap |
| An invite code admits one account and works for 30 days | A code that leaks lets in one person at most, and a group that meets once a week has time to use it |
| Players have their Discord name, updated when they sign in | They need not choose one, and friends recognise it |
| A setup code admits the first account | Invite codes come from existing players, so the first one needs another way in |
| The app draws from a shared secret pool, if it [gets one](docs/spec.md#to-be-decided) | Everyone can contribute, and nobody has to know what comes next |
| Players can choose a mission instead of the drawn one, if there is a pool | A group can play the mission it wants without restarting its campaign |
| Only the author of a story decides who reads it, also by an undo | Otherwise the player it is shared with could show it to everyone |
| Undo refuses if the same field was changed again | Undoing silently over someone's later edit would lose it. Undoing the later change first is always possible |
| Terrain and missions belong to no campaign, and every player sees all of them | The same pieces are on the table in every campaign, and a good mission is worth playing again |
| A battle keeps a copy of its mission, with the shapes of the pieces | The history should show the board that was on the table, whatever happens to missions and terrain later |
| Terrain and missions have a change log of their own | The other log belongs to a campaign, and undoing a change there must not touch another one |
| Pieces from the boxes start with made-up sizes, marked as not measured | No source gives the real sizes, and without any nobody could try a board before measuring everything |
| Database IDs are random text | Numbers that count up would reveal how many hidden entries exist |
| The database refuses to delete something that is still in use | Deleting related rows along with it would leave changes that the log cannot undo |
| Wrangler manages Cloudflare | workers-rs uses it, and it can export D1 |

## Licence

[MIT](LICENSE).

Mimir is an unofficial fan project. It is not affiliated with or endorsed by Games Workshop. Kill Team and Warhammer are trademarks of Games Workshop.
