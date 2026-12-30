# Mimir

On this file will be listed and spec'd all the features intended for Mimir. The features will be divided in these categories:

- Map
- Lore
- Teams
- Missions
- Battle Day
- Resources; *tbd*
- Diplomacy; *tbd*

## Map

This category contains the features related to the 3dMap of Mimir, what should and should not be capable of doing and possible development points.

### Galaxy Map

Mimir should be able to show clearly in a zoom out view the existing systems in it's "Galaxy Map", having also the options to create new systems in it.

### Solar Systems

Mimir should be capable of creating solar systems containing 1 star and x amount of planets decided on creation.

After the system is already in play it cannot be edited.

In the information about said system should comprise it's planets, total resources of the system, percentage of domitation of the system (based on how many planets are conquered or not and by who), special events tied to said system.

### Planets

Mimir should be capable to generate planets in an already existing system up to the choosen limit.

Each planet, on creation, should have the option to randomly generate a planet or choose one of the existing categories of planet (Hive, Death, Ice, Desert, Forge), a seed and a name. The resources a planet has are randomized and based on the seed and category of the planet.

A planet can only be edited if the system it is apart of is not in play.

In the information about the planet should show it's category, seed, name, resources available, missions, special events tied to the planet and (if aplicable) who owns the planet.

### Warp Portals

Mimir should be capable to show and create warp portals in the systems. When creating a portal a danger level should be assigned randomly aswell as its destination.

Warp portals can be created while the system is at play, since they are considered reasonable variables.

### Special Events

Mimir should be able to create a pool of special events to happen in a system or planet. These events should affect the gameplay aspect of the game in someway.

Special events should be tied to a system depending on the category:
- Fixed - Condition that is constant in said system or planet, should be tied at creation before play
- Variable - Condition that is limited time and can go away, can be tied at any point

Special events should only be an option and not mandatory for all systems and planets.

## Lore

This category contains features related to story development and creation inside of the Mimir system.

### Campaign

Mimir should be able to create and store a campaign comprised of all registered stories and battles inserted by the players. A campaign will have it's own galaxy map that will be created along the way.

A campaign should have a summary, current leader and have it's content organized by books, then chapters. Each chapter will comprise of the stories related to a single planet.

### Book

Mimmir should collect the chapters that exist in a system of it's map and bundle them in a book for ease of use/read.

### Chapters

Mimir should collect the stories registered in a planet of it's map and bundle them in a chapter for ease of use/read.

### Stories

Mimir should let the players of the campaign insert new stories to be stored. Those stories must contain, a title, the manuscript, planet/location associated, players and teams that participated, winner.

The story should have tagged basic information like author and time of creation to help catalog.

### Main Story

Mimir should be able to create Main Story events, those stories are optional and serve to set the setting, tone and overarching quest. A Main Story can be associated with either a chapter, book or the whole campaign depending on the goal it's aiming for.

### Story Engine

*To be decided*. As an option Mimir should have a story engine capable to help generate a story/registry or to develop the campaign and it's Main stories.

## Teams

This category contains features related to Team registration and information inside the Mimir system

### Registration

A player should be able to register as many teams as they have. Mimir should have an easy way to add them, so including all available Kill teams and their respective operative options.

### Team Info

In the Mimir system should be able to see a teams information, all their operatives, each of their operative names and their nicknames, the teams win rate, number of battles and planets conquered.

All of this info should be acessible to the players participating on the campaign

## Missions

This category contains features related to Mission features, mission building, mission pool and events.

### Mission Pool

The Mimir system should have a set of predefined mission that can already be used to play. These missions will be pulled randomly when a battle is requested to happen in a planet.

Mimir should allow players in a campaign to create and add to the pool new mission, needing to provide basic info like title, description, story, objectives, gimmicks and optionally map layout.

### Terrain

Mimir should keep a record of existing terrain owned by the players in the campaign. The record should include the name of the piece, it's shape and if aplicable their set of origin

### Mission Planner

The Mimir system should allow, if not already set by the mission choosen for play, to randomly generate a map layout for the mission using the recorded terrain pieces already registered.

## Battle Day

This category contains features related to Battles, organizing them, choosing mission and recording the battle.

### Battle Picker

The Mimir system should allow the players to choose which planet they want to attack to decide the battle that it's going to happen. At a minimum 2 players need to choose the same planet for a battle to happen. In case they don't select the same planet Mimir should prompt them to decide for themselves or let the system choose where it will happen.

### Mission Picker

After the battle setting is decided the Mimir system should pick a Mission from the mission pool. Missions will be choosen randomly.

Odds manipulation; *tbd*

### Battle Recorder

Mimir should allow to record the battle that occourred including the participants, the winner, battle losses and optionally write a story for the battle.