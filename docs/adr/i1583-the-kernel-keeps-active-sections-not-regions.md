# i1583. The kernel keeps active sections, not regions

## Context

Each plugin runs once ([ADR i1582](i1582-each-plugin-runs-once.md)), so no plugin sees a region, and native code asks only whether a position is active.

## Decision

- The kernel keeps the active sections of each world. It has no region map, region key, merge buffer or split delay.
- Sections and footprints are as in [ADR 0064](0064-sections-and-footprints.md). The sections of the loaded circuits that reach into a footprint are active too ([ADR i0236](i0236-circuit-sections-are-active.md)).
- Two circuit sections at most one section apart are one circuit.
- A config with `regions.merge-buffer-sections` or `regions.split-delay-ticks` is refused, with a message that says why. `regions.simulation-distance-chunks` stays.
- A replay records no region changes.

## Consequences

Sharding would need its own way to cut a world, with fixed borders.
