# Technical spec

What Mimir should do and how it is built. The [README](../README.md) covers setup, deployment, backup and decisions. Update this file in the same change as anything that makes it untrue.

## Scope

An invite-only web app, open source under the [MIT licence](../LICENSE), for running Kill Team campaigns among friends, hosted on free tiers. It covers a 3D star map, lore, battles, campaign rounds, operative progression, rewards, and campaign and mission building.

Out of scope:

- Chat, private messages, in-app diplomacy, scheduling, RSVPs and notifications.
- Painting progress, galleries, monthly votes and painting rewards.
- A custom roster builder, unless KTDash proves not to be enough.

## Stack

| Part | Choice |
| --- | --- |
| Interface | Rust with Leptos, client-side rendering |
| 3D map | Rust with a small WebGL2 renderer of its own, compiled to WebAssembly and loaded only on the map screen |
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

- There is no game master. Every player can edit everything they can see, and nothing needs approval except a battle result, which another player confirms.
- Every change is logged with who made it, and any player can undo it.
- Sign-in uses Discord only, so the app stores no passwords.
- New accounts need an invite code, which any player can create. Each code admits one account and expires after 30 days. A setup code admits the first account.
- The API checks access on every request. Hidden content is filtered there and never sent to players who can't see it.

## Features

### Map

- Systems and planets joined by warp routes, coloured by controlling faction.
- Each planet has lore, battle history, a control bonus and effects on games played there.
- Fog of war until scouted, and a replay slider for past borders.

### Story

- Codex entries for planets, factions, characters, relics and events, with images and cross-links.
- An entry is public, or private to its author and one other player. Conquest or scouting can reveal secrets.
- A chronicle combines battle reports and written entries.
- Branching arcs, NPC factions, global events, secret objectives and in-world document styles.

### Rounds and battles

- Players submit secret attack, defence and downtime orders. Downtime actions are recover, train, scavenge and spy.
- Any player moves the round on. After reveal, games are played on the tabletop, and results are reported and confirmed.

### Secret pool

- Any player adds missions, twists, secret objectives and Nemesis plans. Until one is drawn and revealed, only its author can see it.
- The app draws at random and tells nobody what it drew. A secret objective is shown only to the player it is for.
- The pool ships with ready-made original entries.
- Any player can choose a battle's mission instead, at any time before it is played. A drawn mission that was still secret goes back into the pool unseen. Twists and secret objectives can still be drawn, or turned off for that battle.

### Teams

- Each team links to its KTDash roster. Mimir does not copy datacards.
- Operatives gain XP, scars, kill tallies, nicknames and rivalries. The fallen appear on a memorial.

### Campaign builder

- A campaign has a template, switchable modules, a map, factions, a number of rounds and victory conditions.
- Templates are Conquest, Narrative, Nemesis, Invasion, Relic crusade and Escalation. Build Conquest first.
- Nemesis leaders survive, gain traits from wins and return for revenge.

### Mission builder

- Types are assassination, sabotage, rescue, extraction, defence, boarding action and boss fight.
- A mission sets killzone, deployment zones, objective markers, turn limit, scoring, twists, event cards and consequences.
- Missions are saved to a library, attached to planets or generated.

### Rewards

- Renown comes from playing, writing lore and hosting, and unlocks titles, banners and map icons.
- Planet resources pay for scouting, fortifying and capped battle perks.
- Achievements, bounties, stealable relics, round bulletins, votes and a season finale.
- Trailing players get catch-up bonuses. Any player can edit the reward values.

### Look and feel

- Plain and calm, in near-black, off-white and orange, with one main action per screen, a boot-up screen, planet scans and sound that can be muted.
- Readable and usable on a phone first.

## Data and rules

The records and game rules are listed in [`shared`](../shared/README.md), which will implement them.

## Screens

Sign-in, galaxy map, system view, planet page, codex, chronicle, team, operative, round and orders, battle report, mission library, secret pool and campaign settings.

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
