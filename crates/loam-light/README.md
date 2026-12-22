# loam-light

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR 0112](../../docs/adr/0112-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `loam_world::provider::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`: the pieces that `LightProps` is built from.

How it works: the chunk and its neighbours become bit masks, one bit for each block and one `u64` for each row (3 by 3 chunks, from one chunk section below the dimension to one above the highest block that is not air, a wall around). Sky light is 15 in every column down to its lowest source, found a row of columns at a time; block light starts at each emitter. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. Cells with cost 1 and no face shape spread 64 at a time; the rest go one at a time. The result is the same as vanilla's queue because every step loses at least one level ([ADR 0150](../../docs/adr/0150-light-spreads-on-bit-masks.md)).

Not here: updates after a block change (0.2.1 adds an update queue on the same grid), and the pool job that runs it (the kernel, track A).

Tests: `tests/oracle.rs` compares with the vanilla engine, `tests/differential.rs` compares with a second engine that works one cell at a time (`tests/reference/`) on random worlds, and `tests/rules.rs` states each rule.

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo test -p loam-light` compares the engine with the vanilla engine on the oracle worlds, and does nothing but say so when the data is missing.

Must not depend on: any Loam crate but `loam-world`.
