# 0125. The vanilla overworld provider and the vanilla default world

Status: accepted

## Context

`TerrainGenerator` makes the `noise` status of the overworld, but nothing linked it into the server. A world needs `vanilla:overworld` as an `orewyn:world-gen/api` provider, next to `vanilla:anvil` and `vanilla:lighting`, and [ADR 0108](0108-world-config-keys-and-the-default-world.md) promised that the default world changes from void to vanilla when the last of the three links.

## Decision

- **Where it lives.** `orewyn_vanilla_gen::provider::VanillaOverworld` implements the native `WorldGenerator`. `orewyn-vanilla-gen` now depends on `orewyn-world` (the neutral chunk model); the layering check is unchanged, because it still reaches neither `orewyn-protocol`, `orewyn-edge`, `orewyn-kernel` nor Wasmtime. `orewyn` links it in `first_party.rs` for worlds whose `generator` is `vanilla:overworld`.
- **One step, `carvers`.** The plan is one step with no neighbours: terrain, surface rules, the jittered block biomes and the carvers, in one call. The chunk then goes to lighting. Features and the fluid step are not part of it. When they land they add a step with radius 1 after `carvers` and recompute the heightmaps.
- **Biomes.** The chunk keeps the block biomes that the surface rules read (`TerrainGenerator::generate_with_biomes`), one for each block, as [ADR 0119](0119-biomes-are-stored-for-each-block.md) says.
- **Heightmaps.** The provider fills the six heightmaps from block names: air is free; for the ocean floor, fluids are free as well; motion blocking counts a fluid. `ponytail:` this is right for terrain, where every block is a cube or a fluid. Upgrade path: collision and leaf data from the block report when features place plants and leaves.
- **Per-worker generators.** `TerrainGenerator` is built for a seed from the data files, which costs about 0.4 s, and its density functions share a lock-protected noise table. The provider keeps one generator for each worker thread and seed in a thread local, so pool jobs of one tick share no lock and no cache. Four workers make chunks 3.6 times faster than one. `ponytail:` a worker pays the build once for each seed. Upgrade path: build the data tables once and share them read-only; [ADR 0266](./0266-tables-are-shared-and-chunks-are-packed.md) does this for the biome source and the data files. The WebAssembly generator still has one copy ([ADR 0131](0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md)); one copy for each worker stays open.
- **Noise biome cache.** A chunk reads the noise biome grids of its eight neighbours, so each generator keeps the last 512 grids. A block of neighbouring chunks costs half as much (see [performance](../design/performance.md)).
- **Spawn.** `spawn` runs the exact climate search (`NoiseSpawnFinder`, [ADR 0121](0121-the-world-spawn-search.md)) and then the spiral over the 11 by 11 chunks around the result, generating each chunk it reads. It runs once, when a world has no `spawn` and storage keeps none. `ponytail:` it reads chunks at the `carvers` status, so a tree canopy (a feature) cannot lift the spawn as it can in vanilla. Upgrade path: run it over `features` chunks when that step lands.
- **The default world.** A config with no `[worlds."..."]` table gets `orewyn:world` with `vanilla:overworld`, `vanilla:anvil` at `worlds/world` and `vanilla:lighting`. A table that the config writes keeps exactly the keys it writes, so an empty table is a void world. The harness, the benchmark runner and the test helpers write that empty table. This replaces the `ponytail:` of ADR 0108.
- **Harness.** `Scenario::generator(id)` gives every world of a run a generator, and `Scenario::observe_block(step, player, x, y, z)` records the block that a player's client holds, as `x,y,z name[properties]`, or `unloaded` when the chunk never came. The observation waits for the chunk until the run ends.

## Consequences

- Starting an instance with no world tables needs `data/vanilla` (run `cargo xtask extract-data`) and writes `worlds/world` under the working directory.
- A chunk costs far more than vanilla's (see [performance](../design/performance.md)): the density functions were the main cause, not the provider. [ADR 0148](0148-density-functions-are-one-shared-graph.md) made them faster.
- The first world join generates the spawn area, so a first start takes several seconds.
