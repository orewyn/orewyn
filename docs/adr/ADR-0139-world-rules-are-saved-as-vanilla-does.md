# ADR-0139. World rules are saved where vanilla keeps them

## Context

In vanilla, game rules and weather are one for a whole save and the border is one for each dimension. orewyn worlds can share one save ([ADR-0107](ADR-0107-worlds-share-a-vanilla-save-folder.md)).

## Decision

- orewyn reads and writes `data/minecraft/game_rules.dat`, `data/minecraft/weather.dat` and `dimensions/<namespace>/<path>/data/minecraft/world_border.dat`, so a save moves between vanilla and orewyn.
- Worlds that share a save share its game rules and weather; each dimension has its own border. A world with its own save folder has its own of all three.
- Keys that orewyn does not know stay in the file.

## Consequences

Two worlds in one save cannot have separate rules or weather: that would need a file that vanilla does not read.
