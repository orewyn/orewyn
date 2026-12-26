# ADR-0583. A plugin runs fishing through the bobber that orewyn keeps

## Context

A plugin that runs fishing has to know the bobbers, mark a bite, give a catch and have it count as vanilla counts it. Separate functions for items, orbs, rod wear and the trigger would repeat the reel, and other plugins would not see the catch.

## Decision

The bobber stays in orewyn, which flies, floats and reels it. The plugin changes only what a bite is.

- It reads a player's bobber with `host:players/state.fishing`. The cast and the removal are the `orewyn:player/fish` event and the entity events.
- `host:players/change.bite` marks the bobber as biting, dips it and hangs the catch, its experience and the rod wear on the line. `end-bite` takes them off. The reel brings up what hangs there as a vanilla catch: the items fly to the player, the experience orbs come, `fishing_rod_hooked` is raised, `fish_caught` counts, and `orewyn:player/fish` lets another plugin cancel or change it.
- `host:loot/tables.roll-fishing` rolls a table with a rod, luck, open water and a position. `host:blocks/read` answers `has-collision` and `rain`.

## Consequences

A bite applies at the end of the tick, and the bobber is read as the last tick left it. A bite lasts until the plugin ends it. The splash, the particles and the wait for a fish are the plugin's.
