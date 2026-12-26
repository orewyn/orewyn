# 0112. The vanilla light engine and its oracle

Status: accepted

## Context

`vanilla:lighting` has to give the same sky and block light as the vanilla server for the same blocks, level by level. Three things stand in the way. The block report that the data generator writes has no light data, so emission, opacity and face shapes have to come from somewhere else. The vanilla engine is a queue that runs updates in the order that light arrives, which is hard to copy and not needed for the result. And parity chunks from the recorder cover only the worlds that the reference seeds make, which have few overhangs, odd shapes or unusual blocks.

## Decision

- **Light properties come from the server's own classes.** `cargo xtask extract-data` runs `crates/orewyn/java/LightReport.java` against the unpacked server jar and writes `reports/light.json`: for every block state its emission, `lightBlock`, two flags (the shape counts for light; the block is air), and the occlusion shape of each face as a 16 by 16 bit mask. It fails if a face shape has a coordinate that is not a multiple of 1/16. The milestone says "the emission of each state from the block report"; the report has none, so this is a change from the prompt.
- **The engine finds the fixed point of vanilla's rules.** A cell passes `level - max(1, dampening)` to each neighbour unless the two facing shapes together cover the whole face. Sky light is 15 from the lowest source of each column upwards. A column is open from the top to the first block with dampening or a shape that closes the gap to the block above ([`ChunkSkyLightSources`] in vanilla). Because every step loses at least one level, running the levels from 15 down to 2 gives the same result as the vanilla queue, in any chunk order.
- **One quirk is copied.** Vanilla skips a chunk section that holds only air and resets the block above to air, so a shape at the bottom of a section above an all-air section does not close the column. orewyn does the same, because parity wants vanilla's levels, not the physically right ones.
- **The work area is 3 by 3 chunks.** Light travels at most 14 blocks, so a chunk is fully determined by itself and its eight neighbours. Missing neighbours count as walls.
- **An oracle checks the engine.** `crates/orewyn/java/LightOracle.java` builds random worlds of 3 by 3 chunks (terrain, caves, overhangs, water, and states picked from every block with emission, partial dampening or a shape that counts), lights them with the vanilla `LevelLightEngine` in two orders (all chunks together, and one at a time with the middle chunk last) and writes blocks and light to `data/vanilla/<version>/light-oracle/`. `cargo test -p orewyn-light` lights the same blocks with orewyn and compares every block of the middle chunk. It runs in `cargo xtask check`, and says how to create the data when it is missing.
- `ponytail:` no updates after a block change. Upgrade path: the breaking and placing milestone adds an update queue on the same grid and spreading code.
- `ponytail:` a grid of 50 by 50 cells by every row of 3 by 3 chunks, filled for each chunk, about 1 million cells. Upgrade path: light only the chunk sections that have light work and skip the all-air ones, when the benchmark shows the cost.

## Consequences

- Light parity does not wait for the reference chunk recorder: the oracle covers many more shapes than a few seeds do, and the recorder's `light` set then checks the same engine against real generated chunks.
- The oracle and the report need Java 25 and the server jar, like the rest of `extract-data`, which now takes a little longer (about 15 seconds).
- A new Minecraft version can change a block's light properties; `extract-data` regenerates both files, and the oracle test fails if the engine no longer matches.
