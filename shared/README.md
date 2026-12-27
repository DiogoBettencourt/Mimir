# shared

Types and game rules used by [`web`](../web/README.md), [`map3d`](../map3d/README.md) and [`api`](../api/README.md).

> **Status: started.** The API's error format, its health check, the reasons why signing in can fail, what the API gives about campaigns, maps, lore and changes, and the records for users, sessions, invites, guesses at invites, memberships, campaigns, factions, systems, planets, routes and lore entries exist so far, without the fields that later milestones need. The rest describes what the crate will hold.

## What belongs here

- The records passed between the API and the browser.
- Every game rule: round progress, battle outcomes, territory, XP, Renown, resources and catch-up bonuses.
- Tests for those rules.

Database access, network calls, interface code and rendering belong in the other crates. This crate must compile both natively, for tests, and to `wasm32-unknown-unknown`.

## Records

| Record | Main fields |
| --- | --- |
| User, Membership | Discord ID, name, campaign |
| Change | Player, time, what changed, the record before and after |
| Session, Invite | Hash of the secret, user, expiry |
| Campaign | Template, enabled modules, current round |
| Faction, Team | Name, colour, owner, KTDash link |
| Operative | XP, scars, kills, status |
| System, Planet, Route | Position, seed, planet type, controller, visibility |
| Round, Order | State, player, action, target |
| Mission | Type, objectives, scoring, consequences |
| PoolEntry | Kind (mission, twist, secret objective or Nemesis plan), author, content, drawn, revealed |
| Battle | Mission, planet, players, result, confirmation |
| LoreEntry, Event | Text, author, links, visibility |
| Reward | Renown, resources, relics, achievements |

## Starter map

[`starter.rs`](src/starter.rs) has the map that a Conquest campaign starts from: one star system with 12 planets and 4 factions, all of them original. Each faction holds two planets, and the four closest to the star are free to take. The tests check that the factions start equal. A map can have more systems and warp routes between them, but this one does not.

## Rules

- A round moves through four states, and any player can advance it: orders, reveal, battles, resolved.
- Orders are attack, defence or downtime. Downtime actions are recover, train, scavenge and spy.
- Orders stay hidden from other players until reveal.
- Pool entries are drawn at random from those not yet used. The random value is passed in, so tests can repeat a draw.
- A mission chosen by a player replaces the drawn one, at any time before the battle is played. An unrevealed drawn mission returns to the pool.
- A battle changes territory or rewards only after a player other than the one who reported it confirms it.
- Every campaign change produces a log entry, with who made it, so any player can undo it and the map can be replayed.
- Reward values are campaign data that any player can edit, not constants in the code.

## Test

From the repository root:

```sh
cargo test -p shared
```

This needs Node.js, whose built-in SQLite checks that the records match the tables in [`api/migrations`](../api/migrations).
