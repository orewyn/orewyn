# 0320. Block behaviour that features read, and what happens after decoration

Status: accepted

## Context

The features parity check could not tell a wrong feature from a different load order: most chunks are skipped, and the rest differ in blobs and patches. A trace of the vanilla server (every `setBlock` of each decoration, replayed in the same order against orewyn) showed the real differences:

- `BlockReport.java` asked `FluidTags.LAVA` whether a fluid is lava. No tag is loaded when the report runs, so no state was marked, and every feature read lava as water.
- `MossyCarpetBlock.placeAt` draws from `WorldGenRegion.getRandom()`, not from the feature's source: one source for each decorated chunk, from the factory `minecraft:worldgen_region_random` at the chunk's lowest corner.
- A water lake freezes its surface in a cold biome.
- `TreeFeature` ends with `StructureTemplate.updateShapeAtEdge`, which removes vines and other blocks that the tree left without support.
- When a chunk becomes full, `LevelChunk.postProcessGeneration` gives each marked block the shape its neighbours give it.

## Decision

- The report compares the fluid type with `Fluids.LAVA`. Loading refuses flags that mark no lava and says to run `cargo xtask extract-data` again, so an old extract cannot generate a different world.
- `Region` owns the level random source, set by `begin` at the start of each decoration.
- `features::promote` has one `update_shape` for each block class that generation reaches. The tree's edge update and the promotion of a chunk both use it. `FeatureWorld::generate` promotes the target chunk after its 3 by 3 neighbourhood is decorated.
- A block whose update only schedules a tick (leaves, sugar cane, cactus, falling blocks) stays as it is: ticks belong to the running world.

## Consequences

- Every overworld and Nether chunk that was traced matches the server's writes in every decoration. Ores write into chunk sections and are not in the trace; the parity check covers them.
- What the parity check still reports on these seeds comes from the order of decoration. Replaying the recorded order makes it exact.
- An existing `data/vanilla` extract must be made again.
- A tree now walks the faces of its box after its leaves.

A served chunk is promoted too. It loads the chunks beside it that its marks at the border look into, with only the decorations that also write into it (a `ponytail:` comment in `provider/decorated.rs` names the upgrade).
