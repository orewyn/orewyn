# ADR-1651. Entities split with the tables of their worlds

## Context

[ADR-0588](ADR-0588-split-the-state-by-world.md) splits the state by world, and [ADR-0586](ADR-0586-a-table-of-entities-for-each-world.md) gave each world a table of entities. Much is keyed by entity outside that table. The cost of a split must grow with the worlds and players that move, not with their entities.

## Decision

- What is kept for most entities moves into the table of the world: the IDs by UUID and the minds. A look up by UUID asks each table.
- A table leaves and comes back as one value. The index of which table holds which entity stays with the whole. A part looks an ID up in each of its tables, and a table lists what came and went while it was away, so that the whole notes only that.
- The other maps keyed by entity hold few rows. They give away the rows of the entities and players that leave, and `Part::has` answers for both. It also answers for what clients know by an ID that no table has: NPCs, boats, minecarts, blocks in the air and placed entities.
- The names that plugins give their entities are kept by the world of the name.
- Tracking splits what the steps of a world read or write. What only the tracking pass and the tick thread read stays with the whole: the tab list, the outlines, the last stances and the waypoints.

## Consequences

Splitting and joining 8 worlds takes 7.5 µs with 100 mobs each and 10 µs with 1,000 (`cargo bench -p orewyn-kernel --bench split`). A row of an entity that is gone stays, so a list can come back in another order than it left, for such rows only.
