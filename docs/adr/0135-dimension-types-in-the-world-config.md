# 0135. Dimension types in the world config

Status: accepted

## Context

The Nether milestone adds the Nether, and the End milestone the End. The height and the sky light of a world were constants of the overworld in the server, the Anvil codec and the test client.

## Decision

- A world's `type` is a vanilla dimension type ID. The config accepts the types in `DIMENSION_TYPES`.
- The server reads the type from the vanilla data (`DimensionType`). `Dimension`, which every chunk carries, holds `min_y`, `height` and `sky_light`, so the light engine and the edge read them from the chunk.
- The edge sends the registry ID of the type, and no sky masks for a dimension without sky light.
- `WorldStorage::open` gets the dimension type.
- `orewyn:world-gen/api` has `dimension-types`. A world whose generator does not list its type stops the start. Contracts carry no `list<string>`, so the function returns one string with one ID on each line.

## Consequences

A new dimension type is one entry in the config list, one `Dimension` constant for tests and clients, and a generator that lists it. Dimension types of data packs need the config list to come from the data.
