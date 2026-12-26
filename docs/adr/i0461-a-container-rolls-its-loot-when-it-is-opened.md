# i0461. A container rolls its loot when a player opens it

Status: accepted

## Context

Generated structures store a loot table and seed in each chest ([loot and stations milestone](../milestones/loot-and-stations.md)). The kernel owns the containers, the loot engine is in `orewyn-vanilla`, which the kernel must not depend on, and only storage reads NBT.

## Decision

- The kernel fills a container as a player opens it, after the `container-open` event, so a cancelled open rolls nothing.
- The roll goes through `LootBook::fill` in `orewyn-world`, so it sees the plugins' table edits. Results cross as item, count and component JSON, and `ContainerFormat` turns them into stacks.
- A loot seed of 0 draws from the table's random sequence of that world, held in memory.
- When the table cannot be rolled, the block entity keeps its `LootTable`, and a warning is logged.

## Consequences

A container that nothing opens stays unrolled and is saved as vanilla saves it. Hoppers, the breaking of a container and plugins that read one must call the same fill when they exist. Random sequences restart with the instance, which only containers placed by hand with no seed notice. The roll has no luck and no world, so treasure maps stay blank.
