# loam-light

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR 0112](../../docs/adr/0112-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `loam_world::provider::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`: the pieces that `LightProps` is built from.

How it works: the chunk and its neighbours become bit masks, one bit for each block and one `u64` for each row (3 by 3 chunks, from one chunk section below the dimension to one above the highest block that is not air, a wall around). Sky light is 15 in every column down to its lowest source, found a row of columns at a time; block light starts at each emitter. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. Cells with cost 1 and no face shape spread 64 at a time; the rest go one at a time. The result is the same as vanilla's queue because every step loses at least one level ([ADR 0210](../../docs/adr/0210-light-spreads-on-bit-masks.md)).

Only what can change the light of the middle chunk is computed ([ADR 0211](../../docs/adr/0211-light-spreads-only-where-it-can-matter.md)): the masks of a layer of chunk sections are written when light first needs them, light spreads in the band of heights that it can reach, and a cell too far from the middle chunk for its level to arrive there stays dark. A thread keeps its row arrays from one chunk to the next.

Not here: updates after a block change (0.2.1 adds an update queue on the same grid), and the pool job that runs it (the kernel, track A).

Tests: `tests/oracle.rs` compares with the vanilla engine, `tests/differential.rs` and `tests/terrain.rs` compare with a second engine that works one cell at a time (`tests/reference/`), on random worlds and on worlds shaped like terrain, and `tests/rules.rs` states each rule.

Cost: `cargo test --release -p loam-server --test chunk_cost light_cost -- --ignored --nocapture` lights three terrains of seed 1. With `LOAM_CHUNK_DUMP=<directory>` it writes them for `reference/LightBench.java`, which lights the same chunks with the vanilla engine (run it as `JavaBench` in the [performance design](../../docs/design/performance.md)).

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo test -p loam-light` compares the engine with the vanilla engine on the oracle worlds, and does nothing but say so when the data is missing.

Must not depend on: any Loam crate but `loam-world`.
