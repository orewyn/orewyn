# ADR-0106. A world's `type` is a vanilla dimension type

## Context

Height and sky light differ between dimensions, so they cannot be constants.

## Decision

- A world's `type` is a vanilla dimension type ID. The config accepts `minecraft:overworld`, `minecraft:the_nether` and `minecraft:the_end`.
- The server reads the type from the vanilla data. `Dimension`, which every chunk carries, holds `min_y`, `height` and `sky_light`, so the light engine and the edge read them from the chunk. The edge sends no sky masks for a dimension without sky light.
- Storage gets the dimension type when it opens a world.
- A world whose generator does not list its type in `dimension-types` stops the start. Contracts carry no `list<string>`, so the function returns one string with one ID on each line.

## Consequences

Dimension types of data packs need the accepted list to come from the data.
