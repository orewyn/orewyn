# loam-light

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR 0112](../../docs/adr/0112-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `loam_world::provider::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` row by row (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`, `Grid`: the pieces that the engine uses.

How it works: the chunk and its neighbours are copied into a grid of light classes (3 by 3 chunks, one chunk section more on each side, a wall around). Sky light starts at 15 in every column from its lowest source up; block light starts at each emitter. In a dimension without sky light (`Dimension::sky_light` false) the sky layer is zero everywhere, which counts as lit. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. The result is the same as vanilla's queue because every step loses at least one level.

Not here: the pool jobs that run it, and which chunks a block change lights again (the kernel, [ADR 0196](../../docs/adr/0196-light-updates-relight-chunks.md)). `changes_light` says whether two states differ in a light property.

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo test -p loam-light` compares the engine with the vanilla engine on the oracle worlds, and does nothing but say so when the data is missing.

Must not depend on: any Loam crate but `loam-world`.
