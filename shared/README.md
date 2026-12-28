# shared

Types and rules used by [`web`](../web/README.md), [`map3d`](../map3d/README.md) and [`api`](../api/README.md).

> **Status: started.** The API's error format, its health check, the reasons why signing in can fail, what the API gives about campaigns, maps, lore and changes, and the records for users, sessions, invites, guesses at invites, memberships, campaigns, factions, systems, planets, routes, lore entries, next games, battles, kill teams and operatives exist so far, without the fields that later milestones need. The rest describes what the crate will hold.

## What belongs here

- The records passed between the API and the browser.
- Every rule of the app: who may see what, when a battle counts, what it changes on the map and in the histories, and what an undo does. The rules of the game itself stay on the tabletop.
- Tests for those rules.

Database access, network calls, interface code and rendering belong in the other crates. This crate must compile both natively, for tests, and to `wasm32-unknown-unknown`.

## Records

| Record | Main fields |
| --- | --- |
| User, Membership | Discord ID, name, campaign |
| Change | Player, time, what changed, the record before and after |
| Session, Invite | Hash of the secret, user, expiry |
| Campaign | Name, template |
| Faction | Name, colour |
| Team | Name, faction, the player who leads it, what it is on the tabletop, KTDash link, story |
| Operative | Team, name, nickname, role, story. The rest of the history follows from the battles |
| System, Planet, Route | Position, seed, planet type, the faction that controls it and the kill team that took it, visibility |
| NextGame | Planet, the two kill teams that fight, and their factions |
| Battle | Planet, the two kill teams that fought, and their factions, which side won, story, the operatives who fought with their kills, scars and whether they fell, who reported and confirmed it, new holder of the planet |
| LoreEntry, Event | Text, author, links, visibility |

Missions, pool entries and rewards such as Renown are [to be decided](../docs/spec.md#to-be-decided).

## Starter map

[`starter.rs`](src/starter.rs) has the map that a Conquest campaign starts from: one system with 12 planets, and 4 factions, all of them original. Each faction holds two planets, and all four are about as far from the star. Nobody holds the four planets closest to it. The tests check this.

## Rules

- A battle changes the map, the chronicle and the histories of operatives only after a player other than the one who reported it confirms it. Any other player can, also one who did not play.
- Any player can correct or remove a report that nobody confirmed. Who corrects it counts as the one who reported it, so players who disagree go on until one accepts what the other wrote.
- What is confirmed stays as it is until a player takes the confirmation back. The planet then goes back to who held it before. If a later battle changed the holder again, that one has to be taken back first.
- Only the winner can take the planet, and nobody can with a draw. The kill team holds it for its faction, and can also take it from another team of that faction.
- A game is between two different kill teams, which can fight for the same faction. Games from before there were teams name only factions. They still count, and correcting one adds the teams.
- A kill team that has a game stays, and keeps its faction.
- What operatives did follows from the confirmed battles, so taking a confirmation back takes that back too. Who fell in one is not added to other battles. An operative whom a battle names cannot be removed.
- Reporting a battle on the planet of the next game ends that plan.
- A kill team fights for one faction, and a player of the campaign leads it. Only addresses in KTDash are accepted for its roster.
- Every campaign change produces a log entry, with who made it, so any player can undo it and the map can be replayed.

## Test

From the repository root:

```sh
cargo test -p shared
```

This needs Node.js, whose built-in SQLite checks that the records match the tables in [`api/migrations`](../api/migrations).
