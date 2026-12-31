# Technical spec

How Mimir is built, and how its features work in the app. The [feature specs](feature_specs.md) decide what Mimir should do. Where the two differ, the feature specs count. The [README](../README.md) covers setup, deployment, backup and decisions. Update this file in the same change as anything that makes it untrue.

Notes that start with **Today** say where the app does not follow the feature specs yet, with the issue that changes it.

## Scope

An invite-only web app, open source under the [MIT licence](../LICENSE), for a group of friends who play Kill Team campaigns. It is hosted on free tiers.

**The Kill Team games are the main focus.** Mimir keeps what happened in them and gives them meaning: why a battle is fought, who fought it and what it changed. The battle reports come first, and the histories of teams and operatives, the 3D star map, the chronicle and the codex grow around them.

**The games are played on the tabletop, not in Mimir.** After a game, one player records who won and another confirms it. The result becomes part of the story and can change who holds a planet. When a new idea is a move, a choice or a cost in the app that decides how the game goes, it does not belong here, unless the feature specs have it. Special events and warp jumps are such exceptions: events change a game only because the players apply them at the table, and jumps only decide where games can happen.

**Mimir is for before and after a game, not during it.** Players plan games, prepare missions, record results, write stories and look at the map. While they play, they should not have to look at their phones, so nothing in Mimir needs anyone to open it then.

Some features are not decided yet, such as resources and diplomacy. They are listed under [To be decided](#to-be-decided) and in the [feature specs](feature_specs.md#to-be-decided), and should not be built before that.

Out of scope:

- Playing the campaign in the app: rounds and turns, secret orders, downtime actions, fortifying, battle perks and catch-up bonuses.
- Chat, private messages, scheduling, RSVPs and notifications.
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

The repository is a Cargo workspace with five crates: `shared` (types and rules), `web`, `map3d` (the planets of a system), `galaxy` (the stars and who holds what) and `api`.

Free-tier limits to design around:

- Workers allow 10 ms of CPU per request and 100,000 requests a day.
- D1 allows 1,000 queries per request. Keep to 50 and batch them, since CPU time is also tight.
- R2 needs a subscription added to the Cloudflare account, even for free use.

## Access

- There is no game master. Nothing needs approval except the result of a battle, which another player confirms. Players can edit everything they can see, with these exceptions:
    - **Systems and planets:** any player can edit them until the system is in play, which means that a player has entered it. From then on only the owner can, and only the name.
    - **Stories:** only the author can edit them.
    - **[Stats and rules](#stats-and-rules):** only the player who filled them in can edit them.
- **Today**, only the holder of a system or planet can edit it, at any time ([#91](https://github.com/DiogoBettencourt/Mimir/issues/91) and [#92](https://github.com/DiogoBettencourt/Mimir/issues/92)), and everyone who can read a story can edit it ([#165](https://github.com/DiogoBettencourt/Mimir/issues/165)).
- Every change is logged with who made it, and any player can undo it.
- Sign-in uses Discord only, so the app stores no passwords.
- New accounts need an invite code, which any player can create. Each code admits one account and expires after 30 days. A setup code admits the first account.
- The API checks access on every request. Hidden content is filtered there and never sent to players who can't see it.

## Features

The most important come first.

### Battles

- Battles are Kill Team games, played on the tabletop. Afterwards, a player reports the planet, the teams, who won and what happened, on a phone at the table if they like.
- Once another player confirms the report, it appears in the chronicle and on the pages of the planet, the teams and the operatives, and it counts in the [galaxy](#galaxy). Whether the winner takes the planet follows from the rules there.
- Any player except the one who reported it can confirm a result, also someone who did not play. Nobody has to answer: until then the report waits, and changes nothing.
- If a report is wrong, any player corrects or removes it. A correction is the word of the player who made it, so someone else has to confirm it. A confirmation can be taken back, which gives the planet back to who held it, unless a later game changed that again.
- Battles can be reported at any time and in any number. The app does not say whose turn it is.
- A battle has exactly two players. Each chooses the planet they want to attack, in a system they have reached. If they differ, the player with fewer conquered planets decides. If both have the same number, they agree themselves or let Mimir choose one of the two.
- Once the planet is decided, the players draw a random mission from the [pool](#missions) or pick one.
- **Today**, two players plan one planet together, where the one with fewer planets chooses ([#169](https://github.com/DiogoBettencourt/Mimir/issues/169)), and missions can only be picked ([#30](https://github.com/DiogoBettencourt/Mimir/issues/30)).
- The plan for the next game has a planet and two kill teams, without a date. It leads the start of the campaign, and two fleets fight over the planet until the plan changes, is called off, or these two players report a game.

### Teams

- A team belongs to a player and a War, and carries over between the campaigns of that War. Players pick the kill team and its operatives from a list of names, which is loaded from files outside of Mimir.
- The page of a team shows its win rate, its battles and the planets it conquered, from the confirmed battles of the whole War.
- **Today**, a War has only one campaign for its teams to fight in ([#162](https://github.com/DiogoBettencourt/Mimir/issues/162)), players type in the kill team and its operatives ([#167](https://github.com/DiogoBettencourt/Mimir/issues/167)), and its page shows the games and wins of one campaign ([#168](https://github.com/DiogoBettencourt/Mimir/issues/168)).
- A team fights for a faction, which is only part of its story. Two teams can fight for the same one, also against each other.
- A War starts with four factions. Players add more, change their name, colour and sign, and remove those that no team, story or relic needs any more. A change also shows in what was written before.
- A faction can have a picture as its icon, which then shows instead of its sign. The app makes it a small square. Without the icon, the sign is back.
- A team that takes a planet stays there as its garrison. The planet belongs to the player.
- A team comes with one of seven kinds of ships, which fly over the planet of its next game and in the replay. All are designs of our own, and new teams start with the first kind.
- A player can add a link to the KTDash roster when adding or editing a team, as a cross-reference. It is optional, and Mimir copies nothing from KTDash.
- Each operative has a history: battles, kills, scars, nicknames and rivalries. A battle report can say who fought and what became of them. The fallen appear on a memorial.

### Stats and rules

- A sheet has the stats and rules of a kind of kill team: its operatives with their wounds, actions, movement, save and weapons, and its abilities, unique actions, weapon rules, ploys and equipment. Each can name the page in the player's book.
- Players fill it in themselves, in their own words. Mimir ships no rules text, datasheets or art from Games Workshop, and applies none of the rules.
- Only names are needed, so a sheet can be filled in as games are played.
- A sheet belongs to a player instead of a campaign. Teams in all of their campaigns can use it.
- Everyone who shares a War with that player can read it, use it for a team there, and copy it. Only the player who filled it in changes it, because it can be in use in Wars that the others do not know about. The other exceptions are under [Access](#access).
- A sheet also opens to be read. The ways to change it show after its player chooses to edit it.
- To save typing, a rule is written once for all operatives or weapons that have it, an operative or a weapon can start as a copy of another one, and a team can start a sheet from the roles of its operatives.
- An operative of a team is linked to an entry of the sheet. Its name, story and history stay its own.
- A sheet keeps its last 30 versions, and its player can go back to each of them. A change does not affect games that were played, because those keep no stats.

### Map

- The place where the games happen: choosing a planet opens its battles and its story.
- The map of a campaign is the [galaxy](#galaxy). Every player has a colour, which marks the planets and systems that they hold.
- A system shows its domination: the percentage of its planets that each player owns, and that nobody owns. The map shows which systems are in play.
- **Today**, a system only shows how many of its planets are held, and nothing is marked as in play ([#163](https://github.com/DiogoBettencourt/Mimir/issues/163)).
- Each planet has lore and the history of its battles and rulers.
- Special events can be tied to a system or a planet. Each has a short rule for the game on the tabletop, which Mimir shows and the players apply. A fixed event can only be tied before the system is in play, and a variable one at any point, for a limited time. Players add events to a pool, and pick one or let Mimir draw it. An event never changes who owns a planet.
- **Today**, there are no special events ([#110](https://github.com/DiogoBettencourt/Mimir/issues/110)).
- A replay plays the war so far as a short film over the whole view: who took what, who held what then, and the way to each report. Each battle is at the planet that it was about, which takes the colour of the winner if it changes hands. The view of the galaxy shows who holds each planet of every system. Most games pass quickly. Turning points, such as a system of which one player holds every planet, or a new leader, get a title, a closer look and a far larger battle. It ends with who is ahead. Nothing shakes or flashes for people who ask their device for less motion. A slider and buttons go to any game. It is worked out from the games that count, so corrected and removed results are not in it, and it tells nothing about stories.

### Story

The lore gives the games a reason and remembers their results.

- Stories can be read in the order they happened, or by place: a book for each system, with a chapter for each planet. Mimir puts these together, and a filter shows one system.
- A Main Story sets the setting, the tone and the quest. It is tied to a chapter, a book or the whole campaign, and stands out from the others.
- A story about a battle shows the players, teams and winner from the battle record. Only its author can edit a story.
- **Today**, there are no books and chapters ([#164](https://github.com/DiogoBettencourt/Mimir/issues/164)) and no Main Stories ([#166](https://github.com/DiogoBettencourt/Mimir/issues/166)), and everyone who can read a story can edit it ([#165](https://github.com/DiogoBettencourt/Mimir/issues/165)).
- The app also has codex entries and private entries, described below. In the feature specs, both are still [to be decided](feature_specs.md#to-be-decided), so nothing should be added to them until then.
- Codex entries for planets, factions, kill teams, operatives, characters, relics and events, with images and cross-links. An entry can also be a story of its own. The app calls entries stories.
- An entry has up to 10 pictures, each with a line about what it shows. Players choose them from their phone or computer, which makes them smaller and leaves out where a photo was taken. Only players who can read the entry can open its pictures, also with the address. A picture that no entry has any more is removed after a month.
- Players search the titles and texts of the entries they may read.
- Only the author of an entry decides who reads it.
- A link to an entry that a player may not read does not show for them, not even as a gap.
- An entry is public, or private to its author and one other player. An author can make a private entry public, or tie it to a planet so that it is revealed when the planet changes hands.
- A chronicle tells the campaign back to its start, the latest first, and combines battle reports and written entries. It can show only the games, or the codex with every entry and the search. Players choose where an entry stands between the games, or that it is only in the codex. It shows each player only what they may read, without a sign that anything is left out.
- Story arcs, and factions that no player leads. Players write them, also in answer to battles. Such factions hold no planets.
- Recurring villains, called Nemesis leaders: characters whose page grows with every battle they survive. They wait for the decision on codex entries.
- Relics with a history of who held them, which players write down.
- Entries can look like documents from the setting. Bulletins sum up what happened lately, and a finale closes the campaign's story.
- Votes let the group decide where the story goes.

### Planet and system builder

- Every system has planets already. Players change them instead of starting from nothing, and without code.
- Before a system is in play, any player can edit its name and its number of planets: 3, 5, 7, 9 or 11. They can also edit the name, category and seed of each planet, by choosing them or at random, with a 3D preview. The category and the seed decide how a planet looks.
- Once a system is in play, only the owner of the system or planet can edit it, and only the name.
- **Today**, only the holder can edit, also while the system is in play, and can change the size of planets and their orbits too ([#91](https://github.com/DiogoBettencourt/Mimir/issues/91) and [#92](https://github.com/DiogoBettencourt/Mimir/issues/92)).

### Galaxy

A War has one galaxy and holds one or more campaigns, which share who owns what, which systems are in play, and the teams. Every War shows the same pregenerated galaxy, and it is never generated again or reset for a campaign.

A code brings a player into a War. All of its players can look at all of its campaigns, except private stories, and join any of them without a code. Only those who joined take part.

**Today**, a War starts with one campaign, and cannot have a second one yet ([#162](https://github.com/DiogoBettencourt/Mimir/issues/162)).

- The galaxy has its full size, about 400 billion star systems, and every one can be fought over. They are made from a seed, and only what players do is stored.
- Players hold planets and systems, with whichever of their kill teams took them, and write stories about both.
- Every system and planet has a name of its own, and can be found by it. A search also finds systems by who holds them, where they are, what their planets are like and what happened there.
- Planets are won in games on the tabletop, not with moves in the app.
- The galaxy has a setting: zones, a rift and famous systems. It comes with Mimir and is the same in every War.
- Players travel to other systems only by warp jump. A jump goes up to 10,000 light years. Everyone starts with two, and each battle brings both players one more. Each jump has a random danger level, which shows before the player confirms it. Arriving puts the system in play.
- **Today**, a campaign can import another setting ([#131](https://github.com/DiogoBettencourt/Mimir/issues/131)). It can also turn warp travel off, and jumps have no danger level ([#130](https://github.com/DiogoBettencourt/Mimir/issues/130)).
- The app works without 3D too: lists and the search lead to every place.

The [rules](../galaxy/README.md#rules) are a first version to play with.

### Campaign builder

- Players create a campaign without code: its name, its War, its factions and its opening story.
- It begins in a system that is random or chosen by the players, which is in play from then on.
- It has a summary and a current leader: the player who conquered the most planets in it. When it ends, its stories and battles stay.
- **Today**, a campaign has a name and a description, and starts with four factions. It always begins in the same system, and in a new War. A campaign in a War that exists already, the choice of the starting system ([#58](https://github.com/DiogoBettencourt/Mimir/issues/58) and [#162](https://github.com/DiogoBettencourt/Mimir/issues/162)) and the leader ([#42](https://github.com/DiogoBettencourt/Mimir/issues/42)) are missing.

### Missions

- Missions are in one open pool, which every player sees. Mimir comes with a set of its own, and players add more. None of them are official, and none need approval.
- A mission needs a title, a description, a story, objectives and gimmicks. A map layout is optional. If it has none, Mimir can generate one from the terrain that the players own.
- **Today**, the pool starts empty ([#48](https://github.com/DiogoBettencourt/Mimir/issues/48)), a mission only needs a name ([#61](https://github.com/DiogoBettencourt/Mimir/issues/61)), and layouts are made by hand ([#62](https://github.com/DiogoBettencourt/Mimir/issues/62)).

### Mission builder

- Players create missions for their tabletop games without code, and build the battlefield from the terrain the group owns.
- Each piece is drawn on the killzone board as a simple shape with its real size, not as a 3D model.
- A list has the terrain the group owns, the same in all campaigns. Any player can add, change and remove pieces, each with a name, a count, where it is from, a height and a shape: a rectangle, a circle, an L-shape or an outline with straight sides.
- A piece is marked as not measured until someone types its real size, and is then drawn with a dashed line. **Today**, the list starts with pieces named after official boxes, with made-up sizes. They will be replaced, because Mimir contains no official content ([#89](https://github.com/DiogoBettencourt/Mimir/issues/89)). A piece without any size cannot be placed.
- The board is 30 by 22 inches unless a mission says otherwise. Players place, move and turn pieces by touch, mouse or keyboard, and add start zones and objectives. The builder shows how many of each piece are left, and warns when a mission needs more than the group owns.
- A mission can also say its kind, killzone, turn limit, scoring, twists, event cards and consequences, in the players' own words. Mimir applies none of it.
- Every player sees and can change every mission. A mission is shared by all campaigns, and any of them can choose it for its next game.
- It is for planning a game and setting up the table, not for use during play.
- Changes to terrain and missions are logged and can be undone, apart from the log of a campaign. A piece that a mission uses cannot be removed.
- A battle keeps the mission it was played with as it was that day, with its board and the shapes and sizes of its pieces. Later changes to missions and terrain leave it alone. Its report leads to it, and the chronicle names it.

### Look and feel

- An atlas in near-black and off-white, with the galaxy next to every page. On a phone, a campaign opens on it, and it is over the pages about places and games. [`web`](../web/README.md#rules-for-this-crate) has its rules. Sound that can be muted is an idea for later.
- Readable and usable on a phone first.

## To be decided

The [feature specs](feature_specs.md#to-be-decided) list what is intended for Mimir but not decided yet: resources, diplomacy, a story engine, what the danger of a warp jump does, warp portal invasions, private stories, codex entries, larger battles, and changing the odds of the mission draw.

The features below come from an earlier plan, when Mimir also ran the gameplay, and are not in the feature specs. Each could stay, change into something about the story, or go.

| Feature | The plan so far |
| --- | --- |
| Operative XP | A number that grows with each confirmed battle, next to the operative's history |
| Renown, achievements and bounties | Renown comes from playing, writing lore and hosting, and unlocks titles, banners and map icons. Players place and claim bounties. Any player can edit the values |
| Winning | Victory conditions and a winner, next to the leader that a campaign has. Campaign templates set them: Conquest, Narrative, Nemesis, Invasion, Relic crusade and Escalation |

## Data and rules

The records and rules are listed in [`shared`](../shared/README.md), which will implement them.

## Screens

Sign-in, Wars led by the next game on its planet, a War with its campaigns and players, galaxy map with what comes next, system view, planet page, codex, chronicle, team, operative, stats and rules, battle report, terrain, missions with their board, galaxy settings, and campaign settings.

## 3D map

- Orbit, zoom and click controls, with player colours.
- Planets are generated in the browser from a seed and a type: hive, death, ice, desert or forge.
- Noise-based terrain, atmosphere and clouds, plus effects for storms and battle scars.
- Weak devices get lists of places and the search instead, and the replay as a list of what changed.

## Quality targets

- At least 30 frames per second on the test phone named in [`map3d`](../map3d/README.md#targets).
- Each hosted file under Cloudflare's 25 MiB limit.
- Menus and lore usable without loading the 3D view.
- Regular database exports as backup.
- No Games Workshop rules text, datacards or art in the repository.

## Milestones

The milestones and their state are in the [README](../README.md#milestones). Work on one at a time, in order, and stop for review after each.
