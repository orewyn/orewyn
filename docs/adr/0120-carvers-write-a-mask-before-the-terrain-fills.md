# 0120. Carvers write a mask before the terrain fills, and `Mth` trigonometry is a table

Status: accepted

## Context

The 1.18 carvers cut into a chunk after the noise step. The 26.4.1 server decouples them: a carver writes to a `CarverOutput`, `NoiseBasedChunkGenerator.generateCarvingMask` collects the result of every carver of the 17 by 17 chunks around a chunk into a `CarvingMask`, and the terrain fill (`ChunkTerrainBuilder.fillColumn`) reads the mask and asks the aquifer what a carved block becomes. The carvers themselves are plain records read from `worldgen/carver/*.json`.

Carvers call `Mth.sin` and `Mth.cos`, which read a table of 65,536 floats. The table is built with `Math.sin`, and four entries (0, 16384, 32768 and 49152) are then set to exact values.

## Decision

- `orewyn-vanilla-gen::carver` ports the 26.4.1 design: `Carver` (cave and canyon), `CarvingMask`, `generate_carving_mask`. The caller gives the carvers of the biome at each source chunk, so the module knows nothing of biomes or the terrain fill.
- The sine table uses a port of fdlibm's `sin` (what `StrictMath.sin` runs) for arguments below 12, and the four exact entries. A test compares all 65,536 entries of both tables with the server through a hash, and the carvers match the server for three seeds, six chunks and four carvers.
- Only the providers that the four vanilla carvers use are ported (constant and uniform and trapezoid floats, constant and very-biased-to-bottom ints, uniform heights). A datapack with other providers is refused with an error that names the provider.

## Consequences

- The fill step, owned by the chunk filling work, only needs `CarvingMask::is_carved`.
- Another provider type means a new variant in `carver/providers.rs` and a reference line.
