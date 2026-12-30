# Mimir feature specs

This file lists the features intended for Mimir and what each one should do. It is the vision for the project, and sits beside the technical spec as a guideline until the two are merged.

> **AI tools should not change this file on their own.** Every change to its content needs approval from a contributor first. If a change seems needed, propose it and wait for the answer.

## How to read this file

- Every feature has an ID, such as `MAP-3`. Use it to refer to the feature in issues, pull requests and prompts.
- Every feature has a goal, what it **should** do, and what it **should not** do. Both lists are strict: a change that breaks one of them is wrong, even if it works.
- If something is not covered here, ask before building it instead of guessing.
- Rules marked *(proposed)* are suggestions that are not approved yet. The mark goes away once they are.
- **Base** features are part of the first version of Mimir. **TBD** features are intended for later, and are still to be decided.
- Anything marked *tbd* inside a base feature is not part of the base yet, and should not be built until it is decided. All of these are collected under [To be decided](#to-be-decided).

## Overview

| ID | Feature | Goal | Status |
| --- | --- | --- | --- |
| WAR-1 | [War](#war-1-war) | Hold several campaigns in one shared galaxy | Base |
| MAP-1 | [Galaxy Map](#map-1-galaxy-map) | See all systems of the pregenerated galaxy | Base |
| MAP-2 | [Solar Systems](#map-2-solar-systems) | Edit the systems of the galaxy | Base |
| MAP-3 | [Planets](#map-3-planets) | Edit the planets of a system | Base |
| MAP-4 | [Warp Jumps](#map-4-warp-jumps) | Travel to other systems, at a risk | Base |
| MAP-5 | [Special Events](#map-5-special-events) | Affect the gameplay in a system or planet | Base |
| LORE-1 | [Campaign](#lore-1-campaign) | Store the stories and battles of a campaign | Base |
| LORE-2 | [Books](#lore-2-books) | Bundle the chapters of a system | Base |
| LORE-3 | [Chapters](#lore-3-chapters) | Bundle the stories of a planet | Base |
| LORE-4 | [Stories](#lore-4-stories) | Let players add stories | Base |
| LORE-5 | [Main Story](#lore-5-main-story) | Set the setting, tone and overarching quest | Base |
| LORE-6 | [Story Engine](#lore-6-story-engine) | Help generate stories | TBD |
| LORE-7 | [Story Browser](#lore-7-story-browser) | Read the stories by time or by place | Base |
| TEAM-1 | [Registration](#team-1-registration) | Register the teams of a player | Base |
| TEAM-2 | [Team Info](#team-2-team-info) | See a team, its operatives and its record | Base |
| MISSION-1 | [Mission Pool](#mission-1-mission-pool) | Keep missions that are ready to play | Base |
| MISSION-2 | [Terrain](#mission-2-terrain) | Record the terrain the players own | Base |
| MISSION-3 | [Mission Planner](#mission-3-mission-planner) | Generate a map layout for a mission | Base |
| BATTLE-1 | [Battle Picker](#battle-1-battle-picker) | Decide where the next battle happens | Base |
| BATTLE-2 | [Mission Picker](#battle-2-mission-picker) | Draw or pick the mission for a battle | Base |
| BATTLE-3 | [Battle Recorder](#battle-3-battle-recorder) | Record what happened in a battle | Base |
| - | [Resources](#to-be-decided) | | TBD |
| - | [Diplomacy](#to-be-decided) | | TBD |

### How the parts fit together

A War has one galaxy and holds several campaigns, which all take place in that galaxy. Inside a campaign, the lore is organized by the places on the map:

| On the map | In the lore |
| --- | --- |
| Galaxy | War, with its campaigns |
| System | Book of a campaign |
| Planet | Chapter of a book, made of the stories registered on that planet |

A battle goes through these steps:

1. The players choose a planet (`BATTLE-1`).
2. A mission is drawn randomly from the pool, or picked by the players (`BATTLE-2`, `MISSION-1`).
3. If the mission has no map layout, Mimir can generate one from the recorded terrain (`MISSION-3`, `MISSION-2`).
4. A player records the result, optionally with a story, and another player confirms it (`BATTLE-3`, `LORE-4`).

### Terms

- **In play:** a system is in play once a player has entered it, in any campaign of the War. From then on, only the names of the system and its planets can change, to keep the War consistent.
- **Enter:** a player enters a system by arriving there with a warp jump, or by beginning a campaign there.
- **Owner:** the player who conquered a planet, or who owns more than half of the planets of a system.
- **Seed:** the value that a planet is generated from.
- **Pool:** a collection that Mimir draws from, such as missions or special events.

## War

The top level of Mimir, above the campaigns. The structure is: War, campaign, book, chapter, story.

### WAR-1: War

**Goal:** hold several campaigns in one shared galaxy.

**Should:**

- Have exactly one galaxy (`MAP-1`), shared by all of its campaigns.
- Hold one or more campaigns (`LORE-1`).
- Keep one record of who owns each planet and which systems are in play. A planet won or a system entered in one campaign counts in all of them.
- Keep teams (`TEAM-1`) and their history between campaigns.

**Should not:**

- Generate a new galaxy, or reset ownership, when a campaign starts or ends.
- Share ownership, teams or stories with another War.

## Map

The 3D map of Mimir.

### MAP-1: Galaxy Map

**Goal:** show the existing systems clearly in a zoomed-out view.

**Should:**

- Show the same pregenerated galaxy in every War.
- Let a player open any system from the map.
- Show which player owns a system, and which systems are in play.
- Lead to editing a system, when its rules allow it (`MAP-2`).

**Should not:**

- Let players add systems to the galaxy or remove them.
- Generate the galaxy again for a campaign.

### MAP-2: Solar Systems

**Goal:** let players make the systems of the galaxy their own.

**Should:**

- Have exactly 1 star.
- Have 3, 5, 7, 9 or 11 planets. The number is odd, so that two players cannot own half of the system each.
- Before the system is in play: let any player edit it, including its name and number of planets.
- Once the system is in play: let only its owner edit it, and only its name.
- Belong to the player who owns more than half of its planets.
- Show its planets, its special events, and its domination: the percentage of its planets that each player owns, and the percentage that nobody owns.

**Should not:**

- Let anyone change the number, category or seed of its planets once it is in play, not even its owner.
- Let anyone tie a fixed special event to it once it is in play. Variable events are still allowed (`MAP-5`).
- Go back to not being in play, also not when a new campaign starts.

**Later:** the total resources of the system (*tbd*).

### MAP-3: Planets

**Goal:** let players edit the planets of an existing system.

**Should:**

- Have exactly one category (Hive, Death, Ice, Desert or Forge), one seed and one name.
- Before the system is in play: let any player edit these, either by choosing them or by generating them randomly.
- Once the system is in play: let only the owner of the planet edit it, and only its name.
- Look the same for every player, because the category and the seed decide how it looks.
- Belong to one player at most.
- Change owner only through a confirmed battle (`BATTLE-3`).
- Go to the winner of 1 battle if nobody owns it, or of 2 battles in a row there if another player does.
- Show its category, seed, name, owner, missions and special events.

**Should not:**

- Have a category outside of these five.
- Change its category or seed once the system is in play.
- Change owner through a story, an event or an edit.

**Later:** resources, randomized from the seed and category (*tbd*).

### MAP-4: Warp Jumps

**Goal:** let players travel to other systems.

**Should:**

- Be the only way for a player to travel from one system to another.
- Let the player choose the destination.
- Put the destination in play when the player arrives.
- Have a danger level, which Mimir assigns randomly.
- Show the danger level before the player confirms the jump.
- Reach up to 10,000 light years. Each player starts with 2 jumps and gets 1 more after each battle, won or lost.

**Should not:**

- Have a random destination.
- Let the player choose the danger level or draw it again.

**Later:** what the danger level does to the player who jumps (*tbd*).

### MAP-5: Special Events

**Goal:** have a pool of special events that can happen in a system or planet, and change how a game goes, as gimmicks.

| Category | What it is | When it can be tied |
| --- | --- | --- |
| Fixed | A constant condition of the system or planet | Only before the system is in play |
| Variable | A condition that lasts a limited time and can go away | At any point |

**Should:**

- Have a title, exactly one category, and an effect: a short rule for the game on the tabletop, such as "The defenders start without their leader".
- Be tied to one system or one planet.
- Let any player add events to the pool.
- Offer two ways to tie an event to a place: a player picks one, or Mimir draws one at random from the pool.
- Show the effect on the page of that place, and in the plan of every battle there.
- Say when it ends, if it is variable.

**Should not:**

- Be required. A system or planet can have none.
- Be calculated or enforced by Mimir. The players apply the effect at the table.
- Change who owns a planet. Only a confirmed battle does that (`BATTLE-3`).
- Decide who wins a battle.
- Be removed if it is fixed and the system is in play.

**Warp portal:** a variable event that opens a portal in a system, through which the system is invaded. It can happen while the system is in play. It is not a way to travel. It cannot change who owns a planet by itself. Who invades, and what the invasion changes, is still open (*tbd*).

## Lore

The stories of a campaign, and how they are organized.

### LORE-1: Campaign

**Goal:** create and store a campaign made of all the stories and battles that its players register.

**Should:**

- Belong to exactly one War, and take place in its galaxy.
- Begin in a system that is either random or chosen by the players when the campaign starts. That system is in play from then on.
- Have a summary and a current leader.
- Have as leader the player who conquered the most planets in this campaign.
- Organize its stories in books, then chapters.

**Should not:**

- Have a galaxy or a record of ownership of its own.
- Lose its stories and battles when it ends.

### LORE-2: Books

**Goal:** make the lore of a system easy to use and read.

**Should:**

- Collect all chapters of one system, from one campaign.
- Be put together by Mimir, without work from the players.

**Should not:**

- Mix systems or campaigns.
- Exist for a system without stories.

### LORE-3: Chapters

**Goal:** make the lore of a planet easy to use and read.

**Should:**

- Collect all stories registered on one planet, from one campaign.
- Be put together by Mimir, without work from the players.

**Should not:**

- Mix planets.
- Exist for a planet without stories.

### LORE-4: Stories

**Goal:** let the players of a campaign add new stories.

**Should:**

- Have a title, a manuscript and a planet or location.
- Have the author and the time of creation, which Mimir fills in.
- Let only its author edit it.
- If it is about a battle, show the players, teams and winner from the battle record (`BATTLE-3`).

**Should not:**

- Ask for teams or a winner if it is not about a battle.
- Let players type in a winner that differs from the battle record.
- Change the result of a battle or the owner of a planet.

**Later:** private stories, shared with one other player (*tbd*), and codex entries, such as characters and relics (*tbd*).

### LORE-5: Main Story

**Goal:** set the setting, the tone and the overarching quest with Main Story events.

**Should:**

- Be tied to exactly one of these: a chapter, a book or the whole campaign.
- Stand out from the other stories where it is shown.

**Should not:**

- Be required for a campaign, book or chapter.

### LORE-6: Story Engine

**Status:** *tbd*

**Goal:** optionally help to generate a story or registry, or to develop the campaign and its main stories.

### LORE-7: Story Browser

**Goal:** let players choose how they read the stories of a campaign.

**Should:**

- Show all stories and battles in the order they happened.
- Show the same stories by place, as books and chapters.
- Filter by a specific system.

**Should not:**

- Hide a story in one view that shows in the other.
- Need a story to be entered twice.

## Teams

The registration of teams and the information about them.

### TEAM-1: Registration

**Goal:** let a player register as many teams as they have.

**Should:**

- Let a player pick the kill team and its operatives from a list.
- Load that list from configuration files that come from outside Mimir.
- Have only the names of kill teams and operatives in that list.
- Belong to one player and one War, and carry over between its campaigns.
- Let the player give each operative a name and a nickname.

**Should not:**

- Limit how many teams a player has.
- Include any official content in Mimir or its repository: no names, stats, rules, datacards or art.
- Check a team against the official rules.

### TEAM-2: Team Info

**Goal:** let all players of the campaign see the information of every team.

**Should:**

- Show all operatives, with their names and nicknames.
- Show the win rate, the number of battles and the planets conquered.
- Count only confirmed battles, from all campaigns of the War.

**Should not:**

- Be hidden from other players of the campaign.
- Let players type in the win rate, battles or planets. Mimir works them out.

## Missions

The pool of missions, and the tools to build and prepare them.

### MISSION-1: Mission Pool

**Goal:** have missions that are ready to play.

**Should:**

- Come with a set of predefined missions, written for Mimir.
- Let players create new missions and add them to the pool.
- Need a title, description, story, objectives and gimmicks for each mission.
- Let a mission have a map layout, which is optional.

**Should not:**

- Include official missions.
- Need approval before a new mission joins the pool.

### MISSION-2: Terrain

**Goal:** keep a record of the terrain that the players of the campaign own.

**Should:**

- Have a name and a shape for each piece, and its set of origin if there is one.
- Have the real size and the number of each piece, so that layouts fit the table.

**Should not:**

- Need 3D models or pictures of the pieces.

### MISSION-3: Mission Planner

**Goal:** randomly generate a map layout for a mission.

**Should:**

- Generate a layout only if the mission does not have one.
- Use only registered terrain (`MISSION-2`), and no more of each piece than the players own.
- Let players generate another layout, or change it by hand.

**Should not:**

- Replace a layout that the mission already has.
- Let pieces overlap or stand outside of the board.

## Battle Day

Organizing a battle, choosing its mission and recording it. The battle itself is played on the tabletop.

### BATTLE-1: Battle Picker

**Goal:** let the players decide where the next battle happens.

**Should:**

- Have exactly 2 players.
- Let each of them choose the planet they want to attack.
- Happen on that planet if both choose the same one.
- Otherwise, let the player with fewer conquered planets decide.
- If both have the same number, let them agree themselves or let Mimir choose one of the two planets.

**Should not:**

- Start without a planet.
- Let a player choose a planet in a system they have not reached.

**Later:** battles with 3 or more players (*tbd*).

### BATTLE-2: Mission Picker

**Goal:** pick the mission once the place of the battle is decided.

**Should:**

- Let the players choose between a random mission and picking one themselves.
- Take the mission from the mission pool (`MISSION-1`) in both cases.
- Give every mission the same chance in a random draw.

**Should not:**

- Pick a mission before the planet is decided.

**Later:** odds manipulation (*tbd*).

### BATTLE-3: Battle Recorder

**Goal:** record the battle that occurred.

**Should:**

- Have the participants, the winner, and the battle losses.
- Allow a draw, which changes no ownership.
- Have a story of the battle, which is optional (`LORE-4`).
- Count only once a player other than the one who recorded it confirms it.
- Let players correct a result, which then has to be confirmed again.

**Should not:**

- Change ownership, win rates or the leader before it is confirmed.
- Be needed during the battle. Mimir is for before and after it.

## To be decided

These are intended for Mimir, but are not part of the base. They should not be built until they are decided here.

| Topic | What is known so far | Affects |
| --- | --- | --- |
| Resources | Planets have resources, randomized from their seed and category. A system shows its total | `MAP-2`, `MAP-3` |
| Diplomacy | Nothing yet | |
| Story engine | Optional help to generate stories and develop the campaign | `LORE-6` |
| Danger of warp jumps | Each jump has a random danger level. What it does is open | `MAP-4` |
| Warp portal invasions | A portal opens in a system, which is invaded. Who invades and what it changes is open | `MAP-5` |
| Private stories | Stories that only the author and one other player can read | `LORE-4` |
| Codex entries | Entries about characters, relics and similar, next to the stories | `LORE-4` |
| Larger battles | Battles with 3 or more players | `BATTLE-1` |
| Odds manipulation | Changing the odds of the random mission choice | `BATTLE-2` |
