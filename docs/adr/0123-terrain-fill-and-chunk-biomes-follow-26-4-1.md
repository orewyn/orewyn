# 0123. The terrain fill and the chunk biomes follow 26.4.1

Status: accepted

## Context

The milestone prompt describes chunk filling as the 1.18 design: `NoiseChunk` with cell interpolation, `OreVeinifier`, then a separate surface step. 26.4.1 is different, and the first full-chunk comparison with recorded vanilla chunks showed one more difference:

- `ChunkTerrainBuilder.fillColumn` evaluates one `MaterialRule` tree for each solid block (`worldgen/material_rule/overworld.json`: bedrock, the two `ore_vein` rules, the surface rules under `above_preliminary_surface`, `underground`, stone). Ore veins are a rule type in that tree, so there is no ore vein step.
- `NoiseChunk` samples `final_density` over the whole chunk volume with the batch path, runs every cell through the aquifer (`computeSubstance`) and finds the top of each column.
- Biomes that the surface rules read are not the noise biomes. `createBiomes` stores, for each block, the nearest of the eight surrounding noise biomes after a jitter from a hash of the world seed (`CachedChunkBiomeResolver`). The noise biomes of a chunk come from the batch path of the six climate functions at 4 block steps, so a point sample can flip a biome at a border.

## Decision

- `orewyn-vanilla-gen::terrain` holds `NoiseColumn`, `NoiseChunk`, `aquifer`, `material` (the rule and condition traits, context, the `block`, `sequence`, `condition` and `ore_vein` rules, and the loader), `fill_column` and `fill_chunk`. `TerrainGenerator` runs the `noise` status of the overworld: noise biomes by volume, the jittered block biomes, the carving mask, the aquifer, the material rule tree.
- Block states are `Block`, the text form of a state. The provider maps them to registry IDs. `ponytail:` string compare; upgrade path: interning.
- The generator is checked against `ChunkTerrainBuilder` itself (`reference/ChunkFillReference.java`, aquifer, ore veins and stone, 24 chunks of 3 seeds) and against recorded chunks of the `terrain` set (`orewyn-anvil/tests/terrain_parity.rs`).
- Vanilla ticks the fluids that generation marked for post processing when a chunk is promoted, so a recorded chunk can hold water one block beyond the aquifer's output. The parity check counts these blocks and does not fail on them. Fluid ticking is the fluid step, not terrain.

## Consequences

- Surface rules and ore veins share one evaluator, so track B's steps 5 and 6 are one piece of code with two owners' files.
- The parity test lives in `orewyn-anvil` (a dev dependency on `orewyn-vanilla-gen`) because the generator crate must not reach `orewyn-protocol`.
- Biome zoom costs 9 volume samples of the climate functions for each chunk. `ponytail:` no cache between chunks. Upgrade path: a small cache of noise biome grids in the generator.
