# ADR-0346. A container rolls its loot when its contents are first needed

## Context

Generated structures store a loot table and seed in each container. The kernel owns the containers, must not depend on the loot engine, and reads no NBT.

## Decision

- The kernel fills a container the first time its contents are needed, such as when a player opens it, a hopper moves items, it is broken or a plugin writes to it. On opening, this happens after the `container-open` event, so a cancelled open rolls nothing.
- The roll goes through `LootBook::fill`, so it sees the plugins' table edits. Results cross as item, count and component JSON, and `ContainerFormat` turns them into stacks.
- A loot seed of 0 draws from the table's random sequence of that world, held in memory.
- When the table cannot be rolled, the block entity keeps its `LootTable`, and a warning is logged.

## Consequences

A container that nothing needs stays unrolled and is saved as vanilla saves it. Random sequences restart with the instance. The roll has no luck and no origin, so treasure maps stay blank.
