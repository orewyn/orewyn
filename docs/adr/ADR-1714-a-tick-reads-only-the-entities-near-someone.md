# ADR-1714. A tick reads only the entities near someone

## Context

With no player in the world, 10,000 armour stands cost 10 ms a tick: tracking, the blocks that entities touch, the hunt for prey and the gauges each read every entity.

## Decision

- Tracking gives a world's tracker only the entities in the columns of 16 blocks within a watcher's view distance, from the index by section of [ADR-1639](ADR-1639-entities-indexed-by-section.md). The tracker drops the state of the others, and makes it afresh when a watcher comes near.
- The blocks that entities touch and the hunt for prey read only the entities in the footprints. Sitting cats and mobs have a role of [ADR-0551](ADR-0551-entities-indexed-by-role.md).
- The grid that tracking filled with every entity goes. Vibrations ask the index by section.

## Consequences

- An entity that comes into view is shown as it is now. The ticks that its periodic position updates fall on start over, where [ADR-0239](ADR-0239-tracking-in-the-tick.md) counted them from when it was first tracked.
- A push or a changed value of an entity that nobody was near may be sent once more, right after its spawn.
- A step that must see every entity costs every tick again. Take a role or the columns instead.
