# ADR-0215. Block changes update light with vanilla's queues

## Context

Lighting whole chunks again after each block change costs far more than vanilla and lags under many edits.

## Decision

- `Lighting::update` takes the chunks around the changes and the changed positions, and returns the light sections that differ. The kernel calls it once at the end of each tick with every change of the tick.
- `vanilla:lighting` takes away the light that may have come through a changed cell, then spreads the light around the hole and of the sources in it again. The result is that of a new lighting.
- The sky sources of a column move as vanilla's `ChunkSkyLightSources` moves them. The lowest source is not stored: it is the lowest cell from which the stored sky light is 15 all the way up.
- Two cases light whole chunks, nine a tick: a change with a chunk among its 3 by 3 that is not loaded as `full`, and more than 512 changes of one chunk in one tick.

## Consequences

A provider implements two ways to get light, which must agree. Like vanilla, an update does not forget a shape that closes a column above a chunk section of air, as a new lighting does ([ADR-0090](ADR-0090-the-vanilla-light-engine-and-its-oracle.md)).
