# i1583. The kernel keeps active sections, not regions

Status: accepted

## Context

Regions existed so that plugin copies could be cut along them. Since [ADR i1582](i1582-each-plugin-runs-once.md) each plugin runs once, so no plugin sees a region. Native code asked only whether a position is active. The region map still cost work: keys, merges, splits with a delay, and a new layout version that made every query match again.

## Decision

- The kernel keeps the active sections of each world and nothing about regions. It has no region map, no region key, no merge buffer and no split delay.
- A section and a footprint stay as in [ADR 0064](0064-sections-and-footprints.md). The sections of the loaded circuits that reach into a footprint are active too ([ADR i0236](i0236-circuit-sections-are-active.md)).
- Two circuit sections at most one section apart are one circuit. This was the default merge buffer, and it is now fixed.
- `regions.merge-buffer-sections` and `regions.split-delay-ticks` are gone. A config that has one is refused, with a message that says why. `regions.simulation-distance-chunks` stays.
- A replay records no region changes.

## Consequences

One part of the tick is gone, and a move of a player no longer makes every query match again. A recording made before this change does not replay with the same digests. Sharding, when it comes, needs its own way to cut a world, with fixed borders as [worlds](../design/worlds.md#sharding) says.
