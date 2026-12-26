# i1605. A plugin runs fishing through the bobber that orewyn keeps

Status: accepted

## Context

With `vanilla:fishing` off the rod still casts and pulls, and no fish bites. A plugin that runs fishing has to know the bobbers, mark a bite, give a catch and have it count as vanilla counts it ([issue 1605](https://github.com/orewyn/orewyn/issues/1605)).

## Decision

The bobber stays in orewyn, which flies, floats and reels it. The plugin changes only what a bite is:

- It reads a player's bobber with `host:players/state.fishing`. The cast and the removal are the `orewyn:player/fish` event and the entity events.
- `host:players/change.bite` marks the bobber as biting, dips it and hangs the catch, its experience and the rod wear on the line. `end-bite` takes them off. The reel brings up what hangs there, as it brings up a vanilla catch: the items fly to the player, the experience orbs come, `fishing_rod_hooked` is raised and `fish_caught` counts, and `orewyn:player/fish` still lets another plugin cancel or change it.
- `host:loot/tables.roll-fishing` rolls a table with a rod, luck, open water and a position. `host:blocks/read` answers `has-collision` and `rain`, which the open water rule and the bite timer need.

Rejected: functions that give items, spawn orbs, wear the rod and raise the trigger one by one. A plugin would have to do what the reel already does, and other plugins would not see the catch.

## Consequences

A plugin needs a tick of delay: a bite applies at the end of the tick, and the bobber is read as the last tick left it. A bite lasts until the plugin ends it. The splash, the particles and the wait for a fish are the plugin's.
