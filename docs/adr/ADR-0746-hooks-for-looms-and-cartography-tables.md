# ADR-0746. The hooks `weave` and `chart` run looms and cartography tables

## Context

[ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md) moves looms and cartography tables to plugins. The client works out what their slots take, which patterns a loom offers and which map can change, so a hook can decide only within that.

## Decision

- `orewyn:block/station` gets `weave` and `chart`, claimed for `minecraft:loom` and `minecraft:cartography_table` as the other stations are.
- The core keeps what mirrors the client: the items that each slot takes, the patterns and the limit of six layers, and the maps of the save, which refuse to scale or lock a map that cannot.
- `weave` gets the inputs and the chosen pattern and returns the banner. `chart` gets the two inputs and returns `copy`, `scale`, `lock` or nothing, because a new map is data of the save that a plugin cannot write.
- A cartography table that a plugin opens with no block makes nothing, as no plugin claims it.
- The patterns are read and both screens take items also with `vanilla:crafting` off.

## Consequences

- With no plugin, both stations open, hold items and make nothing.
- A plugin chooses when a map is copied, scaled or locked, but not another result.
- `host:menus` can still open a cartography table with no block, but it is of no use.
