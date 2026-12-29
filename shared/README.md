# shared

Types and rules used by [`web`](../web/README.md), [`map3d`](../map3d/README.md) and [`api`](../api/README.md).

> **Status: started.** The API's error format, its health check, the reasons why signing in can fail, what the API gives about campaigns, maps, lore and changes, and the records for users, sessions, invites, guesses at invites, memberships, campaigns, factions, systems, planets, routes, lore entries, next games, battles, kill teams, operatives and their sheets, terrain and missions exist so far, without the fields that later milestones need. The rest describes what the crate will hold.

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
| Team | Name, faction, the player who leads it, what it is on the tabletop, KTDash link, story, the sheet that it uses |
| Operative | Team, name, nickname, role, story, its entry in the sheet of the team. The rest of the history follows from the battles |
| Sheet, SheetVersion | The player who filled it in, name, revision, and its content: operatives with their stats and weapons, and the rules of the team, its operatives and its weapons |
| Terrain | Name, count, where it is from, shape and size in hundredths of an inch, whether the size was measured |
| Mission | Name, kind, its board with pieces, start zones and objectives, and what the players agree on |
| System, Planet, Route | Position, seed, planet type, the faction that controls it and the kill team that took it, visibility |
| NextGame | Planet, the two kill teams that fight, and their factions, and the mission if there is one |
| Battle | Planet, the two kill teams that fought, and their factions, which side won, story, the operatives who fought with their kills, scars and whether they fell, who reported and confirmed it, new holder of the planet |
| LoreEntry, Event | Text, author, links, visibility, place in the chronicle, and for a relic who held it since when |

Pool entries and rewards such as Renown are [to be decided](../docs/spec.md#to-be-decided).

## Starter map

[`starter.rs`](src/starter.rs) has the map that a Conquest campaign starts from: one system with 12 planets, and 4 factions, all of them original. Each faction holds two planets, and all four are about as far from the star. Nobody holds the four planets closest to it. The tests check this.

## Rules

- A battle changes the map, the chronicle and the histories of operatives only after a player other than the one who reported it confirms it. Any other player can, also one who did not play.
- Any player can correct or remove a report that nobody confirmed. Who corrects it counts as the one who reported it, so players who disagree go on until one accepts what the other wrote.
- What is confirmed stays as it is until a player takes the confirmation back. The planet then goes back to who held it before. If a later battle changed the holder again, that one has to be taken back first.
- Only the winner can take the planet, and nobody can with a draw. The kill team holds it for its faction, and can also take it from another team of that faction.
- A game is between two different kill teams, which can fight for the same faction. Games from before there were teams name only factions. They still count, and correcting one adds the teams.
- A kill team that has a game stays, and keeps its faction.
- The chronicle has the confirmed battles in the order in which they were reported, and the lore entries that have a place in it. A place is a time: the entry comes right after the battles that were reported until then. It stays when a battle is taken back or removed.
- The chronicle of a player is made only from what that player may see. No count, number or gap tells of a hidden entry.
- What operatives did follows from the confirmed battles, so taking a confirmation back takes that back too. Who fell in one is not added to other battles. An operative whom a battle names cannot be removed.
- Reporting a battle on the planet of the next game ends that plan.
- A kill team fights for one faction, and a player of the campaign leads it. Only addresses in KTDash are accepted for its roster.
- A sheet has the stats and rules of a kind of kill team. Everything in it except the names can stay empty. Mimir only keeps what players write there, and applies none of it.
- Everyone who may see a sheet can use and copy it, but only the player who filled it in changes it.
- A rule is written once in a sheet, and all operatives or weapons that have it point to it.
- An operative has the stats of the entry that it is linked to, or else of the one that is called like its role or its name. Its name, story and history stay its own, and no game keeps any stats.
- A piece of terrain can only be on a board once it has a size, and a mission can use more pieces than the group owns, which gives a warning.
- A mission keeps where its pieces are, but not their shapes. So a corrected size counts for every mission.
- Every campaign change produces a log entry, with who made it, so any player can undo it and the map can be replayed.

## Test

From the repository root:

```sh
cargo test -p shared
```

This needs Node.js, whose built-in SQLite checks that the records match the tables in [`api/migrations`](../api/migrations).
