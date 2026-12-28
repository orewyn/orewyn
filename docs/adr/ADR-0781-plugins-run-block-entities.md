# ADR-0781. Plugins run block entities: a tick, the containers of a hook and a crafting query

## Context

Hoppers, droppers, dispensers and crafters are survival behaviour, so a plugin must be able to run them ([ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md)). A plugin could claim such a block but had no tick for it, its writes to a container applied only at the end of the tick, and it could not ask what a grid crafts.

## Decision

- `block-entity-tick` is a hook that a block can claim ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)). Every game tick the plugin gets the claimed block entities that a player keeps active, however long they have been there. It replaces the core's own tick of a hopper, a spawner and a daylight detector.
- `host:blocks/level` reads and writes the container at a position. A write is in the block entity at once, in the order of the other writes of the call, and comparators hear of it. It needs `host:inventory/read` or `host:inventory/write` beside the permission of the claim.
- `host:recipes/read.crafting` answers what a grid crafts and what stays in it, from the recipes that the instance has.

The core moves no item for a plugin: which slots of a container take or give an item is the plugin's rule.

## Consequences

- Only blocks with a screen are containers, as for `host:inventory`: not a jukebox, shelf, chiseled bookshelf, decorated pot, campfire or composter.
- A question of a station reads containers and writes none, as the core asks it while it works on them. A write counts towards the 32,768 blocks of a call.
- A write of a container applies what it says. Unlike `host:inventory/write`, nothing is compared, because the read and the write are in one call.
- A write to a furnace or brewing stand keeps its timers, and another input or ingredient starts them again.
- A container that still has its loot table gets its loot when a plugin first reads or writes it, while `vanilla:loot` is on.
- Every block entity of the loaded chunks is looked at in each tick while a plugin claims the hook. Keeping their places is the upgrade path.
- Containers of minecarts and boats are not blocks: a plugin reaches them through their slots (`host:inventory/read.slots`).
