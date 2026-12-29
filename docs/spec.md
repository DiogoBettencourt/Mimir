# Technical spec

What Mimir should do and how it is built. The [README](../README.md) covers setup, deployment, backup and decisions. Update this file in the same change as anything that makes it untrue.

## Scope

An invite-only web app, open source under the [MIT licence](../LICENSE), for a group of friends who play Kill Team campaigns. It is hosted on free tiers.

**The Kill Team games are the main focus.** Mimir keeps what happened in them and gives them meaning: why a battle is fought, who fought it and what it changed. The battle reports come first, and the histories of teams and operatives, the 3D star map, the chronicle and the codex grow around them.

**The games are played on the tabletop, not in Mimir.** After a game, one player records who won and another confirms it. The result becomes part of the story and can change who holds a planet. When a new idea is a move, a choice or a cost that decides how the game goes, it does not belong here.

**At the table, players use their cards and KTDash.** Mimir puts what makes it unique first: the story, the map and the histories around the games. Players can also keep the [stats and rules](#stats-and-rules) of their teams in Mimir and read them during a game. More help at the table is on hold.

Some planned features sit between lore and gameplay. They are listed under [To be decided](#to-be-decided) and should not be built before that.

Out of scope:

- Playing the campaign in the app: rounds and turns, secret orders, downtime actions, resources to spend, fortifying, battle perks and catch-up bonuses.
- Chat, private messages, in-app diplomacy, scheduling, RSVPs and notifications.
- Painting progress, galleries, monthly votes and painting rewards.
- A roster builder that checks teams against the official rules. Choosing which operatives come to a game is [on hold](https://github.com/DiogoBettencourt/Mimir/issues/116).

## Stack

| Part | Choice |
| --- | --- |
| Interface | Rust with Leptos, client-side rendering |
| 3D map | Rust with a small WebGL2 renderer of its own, compiled to WebAssembly and loaded only in a campaign |
| API | Cloudflare Workers with workers-rs |
| Database | Cloudflare D1 (SQLite) |
| Images | Cloudflare R2 |
| Sign-in | Discord OAuth |

The repository is a Cargo workspace with four crates: `shared` (types and rules), `web`, `map3d` and `api`.

Free-tier limits to design around:

- Workers allow 10 ms of CPU per request and 100,000 requests a day.
- D1 allows 1,000 queries per request. Keep to 50 and batch them, since CPU time is also tight.
- R2 needs a subscription added to the Cloudflare account, even for free use.

## Access

- There is no game master. Every player can edit everything they can see, except the [stats and rules](#stats-and-rules) that others filled in, and nothing needs approval except the result of a battle, which another player confirms.
- Every change is logged with who made it, and any player can undo it.
- Sign-in uses Discord only, so the app stores no passwords.
- New accounts need an invite code, which any player can create. Each code admits one account and expires after 30 days. A setup code admits the first account.
- The API checks access on every request. Hidden content is filtered there and never sent to players who can't see it.

## Features

The most important come first.

### Battles

- Battles are Kill Team games, played on the tabletop. Afterwards, a player reports the planet, the teams, who won and what happened, on a phone at the table if they like.
- Once another player confirms the report, it appears in the chronicle and on the pages of the planet, the teams and the operatives. If the winner took the planet, the map changes too.
- Any player except the one who reported it can confirm a result, also someone who did not play. Nobody has to answer: until then the report waits, and changes nothing.
- If a report is wrong, any player corrects or removes it. A correction is the word of the player who made it, so someone else has to confirm it. A confirmation can be taken back, which gives the planet back to who held it, unless a later game changed that again.
- Battles can be reported at any time and in any number. The app does not say whose turn it is.
- Players can plan the next game: a planet and two kill teams, without a date. It leads the campaign's overview, and on the map two fleets fight over the planet until the plan changes, is called off, or a game on that planet is reported.

### Teams

- A team belongs to a player and fights for a faction. Two teams can fight for the same one, also against each other.
- A team that takes a planet holds it for its faction.
- Each team can link to its KTDash roster. The link stays for now.
- Each operative has a history: battles, kills, scars, nicknames and rivalries. A battle report can say who fought and what became of them. The fallen appear on a memorial.

### Stats and rules

- A sheet has the stats and rules of a kind of kill team: its operatives with their wounds, actions, movement, save and weapons, and its abilities, unique actions, weapon rules, ploys and equipment. Each can name the page in the player's book.
- Players fill it in themselves, in their own words. Mimir ships no rules text, datasheets or art from Games Workshop, and applies none of the rules.
- Only names are needed, so a sheet can be filled in as games are played.
- A sheet belongs to a player instead of a campaign. Teams in all of their campaigns can use it.
- Everyone who shares a campaign with that player can read it, use it for a team there, and copy it. Only the player who filled it in changes it, because it can be in use in campaigns that the others do not know about. This is the one exception to the rule that players can edit everything they see.
- For a game, a player opens a page to play from. It shows only their own team, to read and not to edit: the stats of each operative who is alive, the weapons, abilities and unique actions of the one they press, and the ploys and equipment. It is made for a phone at the table.
- A sheet also opens to be read. The ways to change it show after its player chooses to edit it.
- To save typing, a rule is written once for all operatives or weapons that have it, an operative or a weapon can start as a copy of another one, and a team can start a sheet from the roles of its operatives.
- An operative of a team is linked to an entry of the sheet. Its name, story and history stay its own.
- A sheet keeps its last 30 versions, and its player can go back to each of them. A change does not affect games that were played, because those keep no stats.

### Map

- The place where the games happen: choosing a planet opens its battles and its story.
- Planets coloured by the faction that holds them. Their pages also name the kill team that took them. A new campaign has one star system with many planets, enough for 4 players. Several systems, joined by warp routes, come with the [galaxy](#galaxy).
- Each planet has lore and the history of its battles and rulers.
- A replay slider shows past borders.

### Story

The lore gives the games a reason and remembers their results.

- Codex entries for planets, factions, kill teams, operatives, characters, relics and events, with images and cross-links. An entry can also be a story of its own. The app calls entries stories.
- Players search the titles and texts of the entries they may read.
- Everyone who can read an entry can edit it, and only its author decides who reads it.
- A link to an entry that a player may not read does not show for them, not even as a gap.
- An entry is public, or private to its author and one other player. An author can make a private entry public, or tie it to a planet so that it is revealed when the planet changes hands.
- A chronicle tells the campaign from its start, and combines battle reports and written entries. Players choose where an entry stands between the games, or that it is only in the codex. It shows each player only what they may read, without a sign that anything is left out.
- Story arcs, events that touch many planets, and factions that no player leads. Players write them, also in answer to battles.
- Recurring villains, called Nemesis leaders: characters whose page grows with every battle they survive.
- Relics with a history of who held them, which players write down.
- Entries can look like documents from the setting. Bulletins sum up what happened lately, and a finale closes the campaign's story.
- Votes let the group decide where the story goes.

### Planet and system builder

- Players design planets without code: name, type, look and size, with a 3D preview.
- They put planets together into a star system, and choose who holds each one at the start.
- For now, a campaign has one system.
- In the [galaxy](#galaxy), every system has planets already. Players change them instead of starting from nothing, and only the holder of a planet or system can.

### Galaxy

The long-term goal, after everything above works for one system.

- The galaxy has its full size, about 400 billion star systems, and every one can be fought over. They are made from a seed, and only what players do is stored.
- Players hold planets and systems, with whichever of their kill teams took them, and write stories about both.
- Every system and planet has a name of its own, and can be found by it. A search also finds systems by who holds them, where they are, what their planets are like and what happened there.
- Planets are won in games on the tabletop, not with moves in the app.
- A campaign can have a setting: a file with zones, a rift and famous systems. Mimir comes with one of its own.
- An idea to try: players travel by warp, so that they cannot fight anywhere at any time. A campaign can turn it off.

A [proof of concept](../galaxy/README.md) has all of this. Its [rules](../galaxy/README.md#rules) are a proposal, and the map of a campaign still belongs to factions.

### Campaign builder

- Players create a campaign without code: its name, map, planets, factions and opening story.

### Mission builder

- Players create missions for their tabletop games without code, and build the battlefield from the terrain the group owns.
- Each piece is drawn on the killzone board as a simple shape with its real size, not as a 3D model.
- A list has the terrain the group owns, the same in all campaigns. Any player can add, change and remove pieces, each with a name, a count, where it is from, a height and a shape: a rectangle, a circle, an L-shape or an outline with straight sides.
- A piece is marked as not measured until someone types its real size, and is then drawn with a dashed line. The pieces from the boxes start with made-up sizes. A piece without any size cannot be placed.
- The board is 30 by 22 inches unless a mission says otherwise. Players place, move and turn pieces by touch, mouse or keyboard, and add start zones and objectives. The builder shows how many of each piece are left, and warns when a mission needs more than the group owns.
- A mission can also say its kind, killzone, turn limit, scoring, twists, event cards and consequences, in the players' own words. Mimir applies none of it.
- Every player sees and can change every mission. A mission is shared by all campaigns, and any of them can choose it for its next game.
- It is for planning a game and setting up the table, not for use during play.
- Changes to terrain and missions are logged and can be undone, apart from the log of a campaign. A piece that a mission uses cannot be removed.
- Later, a battle keeps the mission it was played with as it was then.

### Look and feel

- An atlas in near-black and off-white, with the map next to every page, and on a phone in a section of its own. [`web`](../web/README.md#rules-for-this-crate) has its rules. Sound that can be muted is an idea for later.
- Readable and usable on a phone first.

## To be decided

Most of these were planned when Mimir also ran the gameplay. Each could stay, change into something about the story, or go. The mission builder exists, and only the rest of its row is open. The last row is newer.

| Feature | The plan so far |
| --- | --- |
| Operative XP | A number that grows with each confirmed battle, next to the operative's history |
| Renown, achievements and bounties | Renown comes from playing, writing lore and hosting, and unlocks titles, banners and map icons. Players place and claim bounties. Any player can edit the values |
| Fog of war | Planets stay hidden from players who have not scouted them. Scouting was an order, so this needs another way to discover planets |
| Winning | Victory conditions, standings and a winner. Campaign templates set them: Conquest, Narrative, Nemesis, Invasion, Relic crusade and Escalation |
| Missions for the tabletop | A [secret pool](../README.md#secret-pool) of missions, twists, secret objectives and Nemesis plans that the app draws from, and a generator, next to the [mission builder](#mission-builder) |
| Effects on tabletop games | Planets and events that change the rules of a game played there. This includes events that players write between games. [The proposal](https://github.com/DiogoBettencourt/Mimir/issues/110) is that the writer suggests an effect and another player approves it |
| Live battle page | On hold. [An experiment](https://github.com/DiogoBettencourt/Mimir/issues/117) with a page that both players use at the table. It has the mission, both teams, wounds, the turn and the score, and only keeps what the players tell it |

## Data and rules

The records and rules are listed in [`shared`](../shared/README.md), which will implement them.

## Screens

Sign-in, galaxy map, system view, planet page, codex, chronicle, team, operative, stats and rules, battle report, terrain, missions with their board, and campaign settings. A secret pool is [to be decided](#to-be-decided).

## 3D map

- Orbit, zoom and click controls, with faction colours and warp routes.
- Planets are generated in the browser from a seed and a type: hive, death, ice, desert or forge.
- Noise-based terrain, atmosphere and clouds, plus effects for storms and battle scars.
- A plain 2D map is the fallback for weak devices.

## Quality targets

- At least 30 frames per second on the test phone named in [`map3d`](../map3d/README.md#targets).
- Each hosted file under Cloudflare's 25 MiB limit.
- Menus and lore usable without loading the 3D view.
- Regular database exports as backup.
- No Games Workshop rules text, datacards or art in the repository.

## Milestones

The milestones and their state are in the [README](../README.md#milestones). Work on one at a time, in order, and stop for review after each.
