# 0240. The provider writes a chunk section at a time, and its cost has a gate

Status: accepted

## Context

[ADR 0149](0149-prune-by-bounds-then-vectorise-terrain-noise.md) sets the target for the terrain step and measures `TerrainGenerator`, which stops at its own buffer. What a world pays for a chunk is `VanillaOverworld::generate`, which also converts that buffer to the chunk model and computes the heightmaps.

Measured with callgrind on 16 neighbouring chunks of seed 1, a chunk through the provider cost 308 million instructions: 210 million for the terrain and 98 million, 32%, for the conversion. The conversion made one `set_block` and one `set_biome` call for each of the 98,304 blocks, grew each palette one step at a time, looked every block up in a map of strings, searched the nearest of eight noise biomes for every block although blocks share them in groups of 64, and read the heightmaps through block names. None of it was in the plan, in its profile or behind a gate, and at about 10 ms it was ten times the 1 ms target by itself.

## Decision

- **A paletted container takes all its entries at once.** `PalettedContainer::set_all` ends exactly as `set` for each entry in order: the same palette order, kind and storage. A property test compares the two. A container of one value is built in one pass; any other takes the path of `set`.
- **Block biomes are computed for a chunk section, by groups.** `ChunkBiomes::fill_section` gives the answers of `ChunkBiomes::biome`. The 64 blocks that share their eight noise biomes share one table of squared distances, with the same float operations in the same order, and a group whose eight noise biomes are equal needs no search. A chunk inside one biome skips the step.
- **The heightmaps are not part of this decision**: `Chunk::prime_heightmaps` of `orewyn-world` computes them, and its cost is not measured here.
- **The features step uses the same writer**: a decorated chunk is written a chunk section at a time, and the terrain that decoration reads parses each block state once for a chunk.
- **The conversion has its own gate**: `crates/orewyn/tests/it/vanilla/worldgen/provider_cost.rs` limits what the provider allocates for a chunk above the terrain. A return to one write for each block grows palettes step by step and fails it.
- **The cost of a chunk is reported for the provider**, with the conversion as its own row in [performance](../design/performance.md).

## Consequences

- The conversion costs 11 million instructions a chunk instead of 98 million, and a chunk through the provider 221 million instead of 308 million, 28% less. Every chunk section and heightmap is identical: a test compares the result with the block-by-block conversion.
- 11 million instructions are still about 1.2 ms on the reference machine, more than the stretch target for the whole terrain step. The rest needs the fill to hand over state IDs in runs instead of a buffer of 98,304 blocks, which belongs to steps 2 and 8 of the [plan](../design/terrain-generation-speed.md).
- The gate counts allocations, not instructions, so it catches the old shape of the code but not every slowdown. The instruction counts are measured by hand with callgrind.
