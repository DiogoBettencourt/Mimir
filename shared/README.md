# shared

Types and rules used by [`web`](../web/README.md), [`map3d`](../map3d/README.md) and [`api`](../api/README.md).

> **Status: started.** The API's error format, its health check, the reasons why signing in can fail, what the API gives about Wars, campaigns, lore and changes, and the records for users, sessions, invites, guesses at invites, memberships, Wars and their players, campaigns, factions, lore entries and their pictures, next games, battles, kill teams, operatives and their sheets, terrain and missions exist so far, without the fields that later milestones need. The rest describes what the crate will hold.

## What belongs here

- The records passed between the API and the browser.
- Every rule of the app: who may see what, when a battle counts, what it changes in the histories, and what an undo does. The rules of the game itself stay on the tabletop.
- Tests for those rules.

Who holds what in the galaxy is worked out by [`galaxy`](../galaxy/README.md).

Database access, network calls, interface code and rendering belong in the other crates. This crate must compile both natively, for tests, and to `wasm32-unknown-unknown`.

## Records

| Record | Main fields |
| --- | --- |
| User, Membership | Discord ID, name, campaign |
| Change | Player, time, what changed, the record before and after |
| Session, Invite | Hash of the secret, user, expiry |
| War, WarPlayer | Name, and who plays in it |
| Campaign | War, name, template |
| Faction | War, name, colour, sign, the picture that is its icon if it has one. A new War gets the four in [`faction.rs`](src/faction.rs), all of them original |
| Team | War, name, faction, the player who leads it, what it is on the tabletop, KTDash link, story, the sheet that it uses |
| Operative | Team, name, nickname, role, story, its entry in the sheet of the team. The rest of the history follows from the battles |
| Sheet, SheetVersion | The player who filled it in, name, revision, and its content: operatives with their stats and weapons, and the rules of the team, its operatives and its weapons |
| Terrain | Name, count, where it is from, shape and size in hundredths of an inch, whether the size was measured |
| Mission | Name, kind, its board with pieces, start zones and objectives, and what the players agree on |
| NextGame | The address of a planet in the galaxy, the two players with their kill teams, and the mission if there is one |
| Battle | The address of a planet in the galaxy, the two players with their kill teams, which side won, story, the operatives who fought with their kills, scars and whether they fell, who reported and confirmed it, the mission it was played with |
| LoreEntry, Event | Text, author, links, pictures, visibility, place in the chronicle, and for a relic who held it since when |

The campaigns of a War share its galaxy, factions, teams and operatives. A War has only one campaign so far ([#162](https://github.com/DiogoBettencourt/Mimir/issues/162)). Special events are planned, but have no records yet ([#110](https://github.com/DiogoBettencourt/Mimir/issues/110)). Rewards such as Renown are [to be decided](../docs/spec.md#to-be-decided).

## Rules

- A battle counts in the [galaxy](../galaxy/README.md#rules), the chronicle and the histories of operatives only after a player other than the one who reported it confirms it. Any other player can, also one who did not play.
- Any player can correct or remove a report that nobody confirmed. Who corrects it counts as the one who reported it, so players who disagree go on until one accepts what the other wrote.
- What is confirmed stays as it is until a player takes the confirmation back. The galaxy is then as if the game had not counted. If something later needs the game, such as a change to the planet that it won, that has to be taken back first.
- Whether the winner takes the planet follows from the rules of the galaxy, and nobody says so in a report.
- A game is between the kill teams of two different players, which can fight for the same faction. It stays the game of the players who led them then, whoever leads them later.
- A kill team that has a game stays.
- The chronicle has the confirmed battles in the order in which they were reported, and the lore entries that have a place in it. A place is a time: the entry comes right after the battles that were reported until then. It stays when a battle is taken back or removed.
- The chronicle of a player is made only from what that player may see. No count, number or gap tells of a hidden entry.
- What operatives did follows from the confirmed battles, so taking a confirmation back takes that back too. Who fell in one is not added to other battles. An operative whom a battle names cannot be removed. Both go for the battles of all campaigns of the War.
- Two players have at most one next game, which only they plan. Anyone can call it off, and reporting a game of these two ends it.
- Any player can add, change and remove factions. One stays while a kill team fights for it, a story links to it or it held a relic, and a War keeps at least one. A private story does not stop a player who may not see it.
- A kill team fights for one faction, and a player of the War leads it. It can fight in every campaign of the War that this player is in. Only addresses in KTDash are accepted for its roster.
- A sheet has the stats and rules of a kind of kill team. Everything in it except the names can stay empty. Mimir only keeps what players write there, and applies none of it.
- Everyone who may see a sheet can use and copy it, but only the player who filled it in changes it.
- A rule is written once in a sheet, and all operatives or weapons that have it point to it.
- An operative has the stats of the entry that it is linked to, or else of the one that is called like its role or its name. Its name, story and history stay its own, and no game keeps any stats.
- A piece of terrain can only be on a board once it has a size, and a mission can use more pieces than the group owns, which gives a warning.
- A mission keeps where its pieces are, but not their shapes. So a corrected size counts for every mission.
- A battle keeps a copy of the mission that was planned for it, with the pieces on its board, unless the players say that they played something else. No later change reaches the copy. When its report is removed, the plan comes back with its mission, unless these players have planned another game since or the mission is gone.
- Every campaign change produces a log entry, with who made it, so any player can undo it.

## Test

From the repository root:

```sh
cargo test -p shared
```

This needs Node.js, whose built-in SQLite checks that the records match the tables in [`api/migrations`](../api/migrations).
