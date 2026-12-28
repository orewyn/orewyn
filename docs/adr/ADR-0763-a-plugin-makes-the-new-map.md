# ADR-0763. A plugin makes the new map of a used empty map

## Context

The core turned a used empty map into a blank filled map ([ADR-0687](ADR-0687-the-core-keeps-and-shows-maps.md)). That is survival behaviour, and [ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md) puts such behaviour in plugins. A plugin already hears `orewyn:player/use-item`, reads where the player is and changes the inventory. It had no way to make a map.

## Decision

- `host:maps/write.create` makes a blank map of a world, at a scale, over a block, and returns its number. The permission is `host:maps/write`. It is a contract of its own, so that drawing on maps ([orewyn#533](https://github.com/orewyn/orewyn/issues/533)) can join it.
- The number is ready in the call. The plugin writes it into the `minecraft:map_id` of an item.
- A plugin makes at most 64 maps in one tick, because a map stays in memory until the instance stops.
- The core does nothing for a used empty map. This replaces the first point of the decision of [ADR-0687](ADR-0687-the-core-keeps-and-shows-maps.md); the rest of it stands. `fallow:maps` gives survival the empty map.

## Consequences

Without a plugin an empty map cannot be used. A map that a plugin makes and gives to no one stays in the save.
