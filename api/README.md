# api

Mimir's server: a Cloudflare Worker written in Rust with [workers-rs](https://github.com/cloudflare/workers-rs). It handles sign-in, access checks and campaign data, and serves the built [`web`](../web/README.md) files.

> **Status: started.** The server runs, reports errors, has a [database](migrations) and signs players in with Discord, manages invite codes and gives players what they may see of their campaigns. Players can start Wars, join them with a code, join the campaigns in them, edit their settings, add kill teams and operatives, report and confirm the games they played, and write and search lore with pictures. Edits are logged and can be undone.

## Rules for this crate

- **Check access on every request.** The user must be signed in and play in the War. They can look at all of its campaigns, and change something only in those that they joined. There are no roles. Whoever joined can edit everything they can see, except the [sheets](#sheets) of others. The [feature specs](../docs/feature_specs.md) also limit who edits systems, planets and stories, which is not built yet ([#91](https://github.com/DiogoBettencourt/Mimir/issues/91), [#92](https://github.com/DiogoBettencourt/Mimir/issues/92) and [#165](https://github.com/DiogoBettencourt/Mimir/issues/165)).
- **Filter hidden content here.** Secret lore must never be sent to a player who can't see it.
- **Log every campaign change**, with who made it, so any player can undo it.
- **Draw random missions and special events here**, never in the browser, so that nobody can draw again until they like the result. This is not built yet ([#30](https://github.com/DiogoBettencourt/Mimir/issues/30) and [#110](https://github.com/DiogoBettencourt/Mimir/issues/110)).
- **Apply battle results only when confirmed** by a player other than the one who reported them.
- **Batch database queries**, and stay within 10 ms of CPU and 50 D1 queries per request.
- **Keep the rules in [`shared`](../shared/README.md).** This crate loads data, calls the rules and saves the result.

## Sign-in

1. The sign-in screen sends a form, with an invite code if the player has one, to `POST /api/auth/discord`. The Worker leads the browser to Discord with the `identify` scope, which gives the user's ID and name but no email address. A cookie remembers the attempt for 10 minutes.
2. Discord returns the user to `/api/auth/callback`. The Worker checks that `state` matches the value in the cookie, then exchanges the code. It also uses [PKCE](https://docs.discord.com/developers/topics/oauth2#pkce), so that a code is useless without the cookie. Discord's token is not kept.
3. A new account also needs a valid invite code, which works once and expires. The code of a War also brings the player into that War, with a new account or an old one. While there are no accounts, `SETUP_CODE` is accepted instead.
4. The browser gets a session cookie for 30 days and goes to the app. If something went wrong, it goes to `/sign-in?problem=<code>` instead, with a code from `SignInProblem` in [`shared`](../shared/README.md).

`GET /api/me` gives the account of the player who is signed in, or the error `signed_out`. `POST /api/auth/sign-out` ends the session.

### Invite codes

| Request | What it does |
| --- | --- |
| `GET /api/invites` | Lists the codes that still work: the first 4 letters, who created them and when they expire |
| `POST /api/invites` | Creates a code, which admits one account within 30 days. Only this answer contains the whole code |
| `DELETE /api/invites/<id>` | Cancels a code that nobody has used |
| `GET`, `POST` and `DELETE` under `/api/wars/<id>/invites` | The same for the codes of one War, only for its players |
| `POST /api/join` | Brings the player into the War of the code in `{"code":"…"}`, and gives its ID as `war_id`. The player is in none of its campaigns yet |

Any player can do this with the codes that lead into no War, also with those of others. The codes of a War do not appear among them. A code has 80 random bits. Small letters, spaces and a letter O for a zero do not matter when someone types it.

### What keeps this safe


- Scripts cannot read the cookies, and browsers only send them over HTTPS or to `localhost`.
- The database has only hashes of session tokens and invite codes, so a backup does not let anyone in.
- Every request that can change something must come from the app itself, according to the `Sec-Fetch-Site` header that browsers add. To try one with another program, send `Sec-Fetch-Site: same-origin`.
- Someone without an account can try 5 codes an hour, and each try takes a new round through Discord. To count this, the Worker keeps the Discord IDs of people who try. They are removed the next time someone tries a code, once they are an hour old.

## Wars and campaigns

| Request | What it gives |
| --- | --- |
| `GET /api/wars` | The Wars that the player is in, each with its players, its campaigns and who joined them |
| `GET /api/wars/<id>` | One of them |
| `POST /api/wars` | The first campaign of a new War. Takes `{"name":"…","campaign":{"name":"…","description":"…"}}`, and gives the War the four factions from [`shared`](../shared/README.md) |
| `PATCH /api/wars/<id>` | Nothing. Changes the name. Takes `{"name":"…"}` |
| `POST /api/campaigns/<id>/join` | Nothing. Has a player of the War take part in the campaign |
| `GET /api/campaigns/<id>` | The campaign, its players and those of its War, the factions, kill teams and operatives of its War, its next games, and its battles, the latest first |
| `PATCH /api/campaigns/<id>` | Nothing. Changes the `name`, the `description` or both |
| `PUT /api/campaigns/<id>/next-games` | Nothing. Plans the next game of two players or changes it. Takes `{"place":"…","team_a_id":"…","team_b_id":"…"}`, with the address of a planet in the [galaxy](../galaxy/README.md) and the kill teams of two players, one of them the player who asks. The rules of the galaxy say who may choose which place |
| `DELETE /api/campaigns/<id>/next-games/<game>` | Nothing. Calls a next game off |
| `PUT /api/campaigns/<id>/next-games/<game>/mission` | Nothing. Chooses the mission of a next game. Takes `{"mission_id":"…"}`, or `null` for none |
| `POST /api/campaigns/<id>/battles` | The battle. Reports a game that was played, and ends the next game of these two players. Takes `{"place":"…","team_a_id":"…","team_b_id":"…","outcome":"side_a","story":"…","fighters":[{"operative_id":"…","kills":2,"fate":"taken_out","scar":"…"}]}`, where the outcome is `side_a`, `side_b` or `draw`, and a fate is `standing`, `taken_out` or `fallen`. The fighters can be left out. The mission of the plan stays with the battle, unless `has_mission` is `false` |
| `PUT /api/campaigns/<id>/battles/<battle>` | Nothing. Corrects a report that nobody confirmed, with the same fields. Takes its mission off if `has_mission` is `false` |
| `DELETE /api/campaigns/<id>/battles/<battle>` | Nothing. Removes a report that nobody confirmed, and brings back the next game that it ended |
| `GET /api/campaigns/<id>/battles/<battle>/mission` | The mission that the battle was played with and the terrain on its board, both as they were then. The campaign only has its name |
| `PUT /api/campaigns/<id>/battles/<battle>/confirmation` | Nothing. Confirms the result, which then counts in the galaxy. Takes the battle as the player saw it, and refuses if it was corrected since |
| `DELETE /api/campaigns/<id>/battles/<battle>/confirmation` | Nothing. Takes the confirmation back, and what the game changed in the galaxy with it. Gives the error `conflict` if something later needs the game |
| `POST /api/campaigns/<id>/factions` | The new faction. Takes `{"name":"…","colour":"#c9a0ff","sign":"eye","icon":"…"}`. The icon is the ID of a [picture](#pictures) that shows instead of the sign, and can be left out. The signs are `flame`, `lantern`, `cog`, `thorns`, `moon`, `sword`, `eye` and `tower`. Refuses a colour that is too dark to see in the app |
| `PUT /api/campaigns/<id>/factions/<faction>` | Nothing. Changes a faction, with the same fields |
| `GET /api/campaigns/<id>/factions/<faction>/icons/<icon>` | The file of the icon that the faction has |
| `DELETE /api/campaigns/<id>/factions/<faction>` | Nothing. Removes a faction. Gives the error `conflict` if a kill team fights for it, a story that the player may see names it, or it is the last one |
| `POST /api/campaigns/<id>/teams` | The new kill team. Takes `{"name":"…","faction_id":"…","owner_id":"…","kind":"…","ktdash":"…","story":"…","ships":"…"}`. The last four can be left out. The ships are `cathedral`, `renegade`, `scrap`, `living`, `sail`, `tomb` or `pods` |
| `PUT /api/campaigns/<id>/teams/<team>` | Nothing. Changes a kill team, with the same fields |
| `DELETE /api/campaigns/<id>/teams/<team>` | Nothing. Removes a kill team that has no operatives and no games |
| `POST /api/campaigns/<id>/teams/<team>/operatives` | The new operative. Takes `{"name":"…","nickname":"…","role":"…","story":"…"}`, where only the name is needed |
| `PUT` and `DELETE /api/campaigns/<id>/operatives/<operative>` | Nothing. Changes an operative, with the same fields, or removes it while no battle names them. A `profile_id` links it to an entry in the [sheet](#sheets) of its team |
| `PUT /api/campaigns/<id>/teams/<team>/sheet` | The [sheet](#sheets) that the team now uses. Takes `{"sheet_id":"…"}`, or `{}` for a new one with an entry for each role in the team. Links the operatives to the entries that are called like their role or name |
| `DELETE /api/campaigns/<id>/teams/<team>/sheet` | Nothing. Has the team use no sheet. The sheet stays |
| `GET /api/campaigns/<id>/galaxy` | Everything that happened in the [galaxy](../galaxy/README.md) of the War, from the start and in all of its campaigns. The app works out from it who holds what |
| `POST /api/campaigns/<id>/galaxy` | Nothing. Does something there, such as travelling or changing a planet. Takes `{"known":12,"deed":{…}}`, with a [`Deed`](../galaxy/src/war.rs) other than a game or the start of a campaign, and the number of the last entry that the player has seen. Gives the error `conflict` if there are more since |
| `DELETE /api/campaigns/<id>/galaxy/<number>` | Nothing. Takes an entry back that is not a game or the start of a campaign, unless a later one needs it |
| `GET /api/campaigns/<id>/lore` | The lore entries that the player may see, the latest first, with only the beginning of their texts. Add `?search=<words>` for those that have all of the words in the title or the text |
| `POST /api/campaigns/<id>/lore` | The new entry. Takes `{"kind":"relic","title":"…","body":"…","visibility":"private","shared_with_id":"…","links":[{"kind":"team","id":"…"}],"pictures":[{"id":"…","about":"…"}]}`. The last three can be left out. A link leads to a `faction`, `team`, `operative`, another `entry`, or a `place` in the galaxy |
| `GET /api/campaigns/<id>/lore/<id>` | One lore entry |
| `PUT /api/campaigns/<id>/lore/<id>` | Nothing. Changes an entry, with the same fields and the `updated_at` that the player saw as `seen_at`. Gives the error `conflict` if it was changed since |
| `DELETE /api/campaigns/<id>/lore/<id>` | Nothing. Removes an entry |
| `POST /api/campaigns/<id>/pictures` | A new [picture](#pictures) with its `id`, `width` and `height`, for an entry or a faction to have. Takes the JPEG file itself |
| `GET /api/campaigns/<id>/lore/<id>/pictures/<picture>` | The file of a picture that the entry has |
| `GET /api/campaigns/<id>/changes` | The 50 latest changes that the player may see. Add `?before=<change>` for the ones before |
| `POST /api/campaigns/<id>/changes/<change>/undo` | Nothing. Undoes the change |

## Pictures

The files are in the R2 bucket `IMAGES`, which has no public address. All of it is in [`picture.rs`](src/picture.rs).

- **Who sees one:** whoever may read an entry that has it, checked each time. The address names the entry too. A browser may keep the file, but has to ask before it shows it again. The answer is then short, because a file never changes.
- **Who adds one to an entry:** whoever may edit the entry, but only pictures that they sent themselves or that the entry has already. Otherwise anyone could look at a picture by putting it into an entry of their own.
- **Icons of factions:** every campaign of the War shows them to its players. The same rule says which picture a player can choose, and it has to be a square of at most 256 pixels.
- **What is kept:** a JPEG file of at most 1,600 by 1,600 pixels and 1.5 MB, without anything that is not needed to show it. This is where [`jpeg.rs`](src/jpeg.rs) takes out the place and the time that a camera writes into its photos. The app makes pictures smaller before it sends them, because the Worker has no time for that. A player can add 100 in a day.
- **When they go:** every day, the Worker notes which pictures no entry and no faction has. After 30 days, an undo does not bring them back any more, and a day later it removes them. This includes those that a player chose and never saved. The time is in [`wrangler.toml`](wrangler.toml).

## Sheets

A sheet has the stats and rules of a kind of kill team, in the words of the player who filled it in. It belongs to that player instead of a campaign, so that it is filled in once and teams in every War can use it.

| Request | What it gives |
| --- | --- |
| `GET /api/sheets` | The sheets that the player may see, without their contents. Their own removed ones are among them |
| `POST /api/sheets` | The new sheet. Takes `{"name":"…"}`, and `"copy_of":"…"` to start from another one that the player may see |
| `GET /api/sheets/<id>` | The sheet, who filled it in, and the teams that use it in the player's Wars, each with the latest campaign there, of those that the player joined if there are any |
| `PUT /api/sheets/<id>` | The sheet as it is now. Takes `{"name":"…","content":{…},"revision":1}` with the whole [content](../shared/src/sheet.rs), and the revision that the player changed. Gives the error `conflict` if there is a newer one |
| `DELETE /api/sheets/<id>` | Nothing. Removes the sheet if no team uses it |
| `POST /api/sheets/<id>/restore` | Nothing. Brings a removed sheet back |
| `GET /api/sheets/<id>/versions` | How the sheet was before its last 30 changes, the latest first, without the contents |
| `POST /api/sheets/<id>/versions/<revision>/restore` | The sheet, as it was in that version. This is a change too |

- **Who sees it:** its owner, and every player who shares a War with them. The rule is in [`sheet.rs`](src/sheet.rs), and every query for sheets uses it.
- **Who changes it:** only its owner, because it can be in use in Wars that others do not know about. The rule is `Sheet::can_be_changed_by` in [`shared`](../shared/src/sheet.rs). Others can use it and copy it.
- **Where it is used:** only for teams in Wars that its owner is in, because everyone there will see it.
- **Undo:** the change log of a campaign has which sheet a team uses, but not what the sheet says. That has versions of its own.

## Terrain and missions

Both lists belong to no campaign, so every player sees and changes the same ones.

| Request | What it gives |
| --- | --- |
| `GET /api/terrain` | Every piece that the group owns |
| `GET /api/missions` | Every mission with its name, kind and number of pieces |
| `GET` under `/api/terrain/<id>` and `/api/missions/<id>` | One of them, with everything it says |
| `POST /api/terrain` and `/api/missions` | The new one. Takes `{"name":"…","content":{…}}`, with the content of a [piece](../shared/src/terrain.rs) or a [mission](../shared/src/mission.rs) |
| `PUT` under the address of one | How it is now. Takes the same and the `revision` that the player changed. Gives the error `conflict` if there is a newer one |
| `DELETE` under the address of one | Nothing. Refuses for a piece that a mission uses, and for a mission that a next game has |
| `GET /api/terrain/changes` and `/api/missions/changes` | The latest 20 changes of the list, with who made them |
| `POST` to `<change>/undo` under these | Nothing. Undoes the change, unless the same thing was changed again later. The undo is a change too |

All of it is in [`library.rs`](src/library.rs), and every change goes through its `apply`, which logs it in `library_changes`. The log of a campaign only has which mission its next game has.

## Access

Three steps in [`lib.rs`](src/lib.rs) lead to an answer, so that a new address cannot forget a check:

1. `respond` answers the few addresses that work without an account. All others need a session.
2. `for_user` answers what concerns every player. For anything about a War or a campaign, it looks up whether the player is in the War. `for_member` refuses changes by players who have not joined the campaign, with the error `forbidden`.
3. `for_member` answers what is in a campaign. It gets a `Member`, which only that lookup can make.

[`access.rs`](src/access.rs) has the rule for who may see which lore entry. Use it in every query for lore, also for searches and counts. Never load hidden content and filter it afterwards.

Links to entries that a player may not see are left out of every answer. When that player saves the entry, [`lore.rs`](src/lore.rs) keeps those links without a word about them. Only the author of an entry changes who can read it.

Whatever a player may not see gives the same `not_found` error as something that does not exist. This includes the Wars of others and their campaigns.

## Changes and undo

Every change to a campaign goes through [`change.rs`](src/change.rs). It writes the change and an entry in the log in one transaction, so that neither can exist without the other. An entry holds who made the change, when, and the whole row before and after.

Starting a War, joining it and joining a campaign are not in the log, because there is nothing to go back to. The name of a War is not in it either, because the log belongs to a campaign.

- **Undo** is a change too. It is logged, and undoing it brings the change back.
- **Changes made as one**, such as confirming a result and counting it in the galaxy, have the same `together_id`. Either all of them happen or none, and undoing one undoes all.
- **Later changes:** undoing an edit gives back only the fields that it changed, so later edits of other fields stay. If the same field was changed again, the player gets the error `conflict` and has to undo the later change first. The same goes for undoing an addition after an edit. A battle counts as a whole, so that no undo changes what a player has confirmed.
- **The galaxy** is worked out from the list of what happened, so taking something out of the middle counts the rest again. That is refused with the error `conflict` if something later would break the rules without it, or if a system would end up different although nobody touched it since.
- **What campaigns share:** the galaxy, the factions, the kill teams and the operatives belong to the War, so the log of a campaign also has what was done with them in the others, and any of its players can undo it. A game of another campaign is not in it, because its confirmation belongs to that campaign.
- **Things in use** are not removed by an undo. The player gets the error `conflict`.
- **Two players at once:** a change only happens if the row is still as it was when the player's request read it. Otherwise the second player gets the error `conflict`.
- **Secrets:** a change to a lore entry only appears for players who could see the entry before and after it, and still can. So the log does not show drafts of an entry that was published later, nor what an entry said before it became private. It never says that links changed, because they can lead to hidden entries. Only the author can undo a change of who reads an entry.

## Errors

Every error has a matching HTTP status and a body in the format of `ApiError` in [`shared`](../shared/README.md):

```json
{ "code": "not_found", "message": "There is nothing at this address." }
```

`code` is for the interface to act on, and `message` is for the player to read. A fault, such as a failed query, only gives the code `internal`, because its details can contain hidden content. The details go to the Worker's log. If the Worker crashes or cannot be reached, the response comes from Cloudflare and is not JSON.

`GET /api/health` answers `{"ok":true}` if the Worker runs and its database has tables.

## Configuration

The settings are in [`wrangler.toml`](wrangler.toml). `database_id` is a placeholder until the first deployment.

| Secret | Purpose |
| --- | --- |
| `DISCORD_CLIENT_ID` | Identifies the Discord application |
| `DISCORD_CLIENT_SECRET` | Exchanges the sign-in code with Discord |
| `SETUP_CODE` | Admits the first account, and stops working once one exists |

Locally these go in `api/.dev.vars`, which must stay out of git. For the deployed Worker, use `npx wrangler secret put <name>`.

## Run

`web/dist/` must exist before the Worker starts, so [build `web`](../web/README.md#build) once first. Then, from `api/`:

```sh
npm ci --ignore-scripts
npx wrangler d1 migrations apply mimir --local
npx wrangler dev
```

The API listens on <http://localhost:8787/api/>. The first start takes some minutes, because it compiles `worker-build`, Cloudflare's build tool.

### Debug sign-in

To try things out without Discord, start the server with this instead of `npx wrangler dev`:

```sh
npm run debug
```

Then open <http://localhost:8080/api/auth/debug>. The terminal of the server prints a code that works once, for 10 minutes. Type it with any player name. Each name is an account of its own, so you can switch between players.

This cannot go online:

- [`build.rs`](build.rs) leaves the code for it out of every normal build, and stops any build with it that is not for `wrangler dev`.
- It only answers on `localhost`.
- The tests check that the normal server does not contain it, and that deploying a server with it fails.

## Test

From `api/`, after `npm ci --ignore-scripts`:

```sh
npm test
```

This builds the Worker and runs it in Cloudflare's local runtime, with the settings from `wrangler.toml`, a new database and stand-ins for the web files and for [Discord](test/discord.mjs). It needs no Discord application.

## Database changes

Create a migration from `api/`, then write its SQL in the new file under `api/migrations/`:

```sh
npx wrangler d1 migrations create mimir <description>
```

Apply it with `--local` first and `--remote` at release. Never edit a migration that has already been applied to the live database; add another one.

Each table has a record with the same fields in [`shared`](../shared/README.md). Change both together. `cargo test -p shared` applies the migrations to an empty SQLite database and compares them.

Deployment, backup and restore steps are in the [main README](../README.md#deployment).
