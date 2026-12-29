# ADR-3185. Loot searches for its maps in the tick

## Context

A treasure or explorer map of a loot table points to a structure, so the roll that fills a container needs a structure search. The contents must be there at once, and [ADR-0200](ADR-0200-structure-searches-run-beside-the-tick.md) runs the searches of plugins beside the tick.

## Decision

- The fill of a container searches in the tick, as vanilla does, with `WorldGenerator::find` from the container. It makes a map of what it found, with the marker of the table.
- The search runs only when a table asks for a map. Rolls that a plugin asks for with `host:loot` find nothing.
- This replaces the last sentence of the consequences of [ADR-1620](ADR-1620-plugins-claim-the-loot-of-containers.md).

## Consequences

The first use of a map chest can hold up one tick for as long as the generator searches, which the deadline of the generator's call bounds. The result depends only on the seed and the container, so a replay needs no record of it. No biome preview is drawn, and `skip_existing_chunks` is not read.
