# 0187. World rules are saved where vanilla keeps them

Status: accepted

## Context

The weather and sleep milestone says that weather, game rules and the border are per world, saved where the current vanilla version keeps them. In 26.4.1 game rules and weather are one for a whole save (`data/minecraft/game_rules.dat` and `weather.dat`), and the border is one for each dimension (`dimensions/<namespace>/<path>/data/minecraft/world_border.dat`). orewyn worlds can share one save ([ADR 0136](0136-worlds-share-a-vanilla-save-folder.md)).

## Decision

- Read and write exactly those files, so a save moves between vanilla and orewyn.
- Worlds that share a save share its game rules and weather; each dimension has its own border. A world with its own save folder has its own of all three.
- Keys that orewyn does not know stay in the file.

## Consequences

"Per world" holds for a world with its own save. Separate rules or weather for two worlds in one save would need a file of orewyn's own, which vanilla would not read; the owner can ask for it.
