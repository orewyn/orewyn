# 0124. Features follow the 26.4.1 decoration step

Status: accepted

## Context

Track E of the overworld milestone places the vanilla world features (ores, vegetation, trees, lakes and the rest) with the same blocks as the vanilla server. The milestone prompt describes the 1.18 feature system. Reading the 26.4.1 classes showed what is different, and what the generator must reproduce:

- `ChunkGenerator.applyBiomeDecoration` sorts all features of the biomes of the biome source into steps (`FeatureSorter`, a depth first topological order over the biomes in the order of the parameter list). For each chunk it seeds a `WorldgenRandom` with `setDecorationSeed(seed, chunkMinX, chunkMinZ)`, then for each step and each feature that a biome of the 3 by 3 chunks lists, in sorted order, calls `setFeatureSeed(decorationSeed, indexInStep, step)`. A feature missing from the pipeline therefore does not shift the random numbers of any other feature.
- `WorldgenRandom` extends `LegacyRandomSource` and only replaces `next(bits)` with the top bits of a Xoroshiro long. `nextInt(bound)`, `nextFloat` and `nextDouble` use the legacy algorithms over those bits, not Xoroshiro's own methods.
- The data differs from the 1.21 format: block states are `"minecraft:x"` or `{"id", "properties"}`, `block_state_provider` is a registry, and the ore feature has height specific targets.
- Block placement during generation (`WorldGenRegion.setBlock`) updates no neighbours. The final heightmaps (`WORLD_SURFACE`, `OCEAN_FLOOR`, `MOTION_BLOCKING`, `MOTION_BLOCKING_NO_LEAVES`) follow a write and the `_WG` ones do not, because `ChunkStatus.heightmapsAfter` of every status from `terrain` on is the final set. Ores write into the section without touching the heightmaps at all.
- Blocks that a feature marks for post processing are updated when the chunk is promoted to `full`. `LevelChunk.postProcessGeneration` ticks fluids and calls `updateFromNeighbourShapes`, which is not part of the feature step.

## Decision

- `orewyn-vanilla-gen::features` ports the pipeline: `Decorator` (sorter, seeds, steps), `Library` (placed and configured features read lazily from `worldgen/placed_feature` and `worldgen/feature`), `Modifier` (placement modifiers), `BlockPredicate` and `RuleTest`, `StateProvider`, and `feature::Feature`, one module for each feature type. `Region` is `WorldGenRegion` over a map of chunks, with the heightmap rules above. `FeatureWorld` generates terrain with `TerrainGenerator` for the 5 by 5 chunks around a target and decorates the 3 by 3 chunks around it, x outside and z inside: that order matches the vanilla server, where blobs and fungi that cross a chunk border depend on which chunk decorates first.
- Block behaviour that the Java classes decide (replaceable, solid, liquid, fluid state, sturdy faces, the class chain of each block) is not in the data generator's reports. `crates/orewyn/java/BlockReport.java` dumps it from the server's own classes into `reports/block_flags.json` and `reports/block_classes.json`, as `LightReport.java` does for light. `canSurvive` is decided by block class (`features::survive`).
- A feature type that is not built yet places nothing and is noted in `Library::unsupported`, so the pipeline runs and the parity check reports what is left.
- The parity check compares the `features` reference set (`orewyn-anvil/tests/features_parity.rs`). The recorder now also lists `order_dependent_blocks`, the targets whose blocks (not heightmaps or ticks) differ between the two load orders. The first recording flagged 1,026 of 1,088 chunks by their heightmaps and ticks alone.

## Consequences

- Feature parity grows one feature type at a time, and the test shows which block pairs still differ.
- `extract-data` runs one more Java program and writes two more reports. The block flags are Java data, so a new vanilla version needs no hand edits.
- The `_WG` heightmaps are taken when the terrain chunk enters the region and keep the terrain's heights. A final heightmap is primed when first read and follows later writes. (This ADR first said the opposite, which put trees on the wrong blocks; corrected with the tree fix.)
- Post processing at promotion (fluid ticks and `updateFromNeighbourShapes` of marked blocks) is a separate step, not done yet.
