# Reference chunks

Reference chunks are chunks that the vanilla server wrote for a seed. The parity check compares Loam's world generation with them ([parity](../design/parity.md)). They are vanilla data, so they live in `data/vanilla/` and are never committed ([ADR 0012](../adr/0012-vanilla-data-not-committed.md)).

## Record them

You need the vanilla server and its data, Java 25 or newer, and a network connection for the first step:

```
cargo xtask extract-data
cargo xtask reference-chunks --accept-eula
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA) for the local, throwaway server that the task starts. The full run starts the server for every set and seed and takes a long time (about two runs of 1,100 chunks for each of three seeds and three sets). Options:

| Option | Meaning |
|---|---|
| `--dimension nether` or `end` | Record the Nether or the End instead of the overworld, into `reference/the_nether/<set>/<seed>/` or `reference/the_end/<set>/<seed>/` |
| `--set terrain` or `--set features` | Record one set (default: both) |
| `--set terrain`, `--set features` or `--set structures` | Record one set (default: all) |
| `--seed <n>` | Record one seed instead of the three fixed ones |
| `--entities` | Record entity and POI files instead, into `data/vanilla/<version>/reference-entities/`, and check that vanilla reopens them after Loam rewrote them |
| `--quick` | A small chunk set, to try the recorder |
| `--java <path>` | The Java binary (default: `$JAVA` or `java`) |
| `--verify <world>` | Do not record: open a copy of a world folder in the vanilla server, force every stored chunk of one dimension (`--dimension`, the overworld by default) to load and fail if the log has a warning or error |
| `--version <id>` | The release (default: the one `schema/java/version.toml` targets) |

## What you get

For each set and seed, `data/vanilla/<version>/reference/<set>/<seed>/` holds a vanilla world folder with the first run's chunks (the target chunks and the lower-status chunks around them), `level.dat` and `data/`, and `manifest.json`:

- `targets`: the chunks to compare, all at status `full`.
- `spawn_chunk`: the chunk of the world spawn.
- `order_dependent`: target chunks whose generated data (blocks, heightmaps, block entities, ticks) differs between the two load orders.
- `order_dependent_blocks`: target chunks whose blocks alone differ between the two load orders. The features parity check skips these; the terrain check skips `order_dependent`.
- `seconds_forward` and `seconds_reverse`: how long vanilla took for each run. These are the baseline for the benchmark of `vanilla:overworld`.

Only generated data is compared (status, sections, heightmaps, block entities, ticks). `LastUpdate` and `InhabitedTime` are the clock of the run.

## How it works

For each seed the recorder first starts the server once to read the world spawn from `level.dat` (`Data.spawn.pos`), because the chunk set is planned around it. It then starts a fresh world, forces one batch of up to 16 by 16 chunks to load with `forceload add`, saves, and reads the region files with `loam_storage::anvil` until every chunk of the batch has status `full`, then the next batch. The second run does the same with the batches in reverse order.

## Check that vanilla opens a Loam world

```
cargo xtask reference-chunks --accept-eula --verify worlds/world
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension nether
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension end
```

The task copies the world (vanilla never changes yours), starts the vanilla server on the copy, loads every chunk that the region files of the dimension store, and prints the warnings and errors that the server logged. It ignores the offline-mode notice and "Can't keep up". It passes when nothing else is logged. Its server has a port of its own (25599), so it can run next to a recording. Stop the Loam instance first or the copy carries nothing of its `session.lock`.

## The terrain parity check

`cargo xtask parity` runs the `anvil_terrain_parity` test of `loam-storage` in a release build. It generates each target chunk of the recorded `terrain` sets with the generator of the dimension and compares every block state and biome with the recorded chunk. It skips the `order_dependent` chunks and counts them. A water or lava block that the generator left as air next to the same fluid is counted as fluid spread, not as a difference: vanilla ticks marked fluids when it promotes a chunk. A dimension with no recording says so and passes.

| Option | Meaning |
|---|---|
| `--dimension overworld`, `nether` or `end` | One dimension (default: all). With `end`, the check also compares the `features` set. |
| `--full` | Every recorded chunk, not the first six of each seed |

## The structures parity check

`cargo test -p loam-storage --test it anvil_structure_parity --release -- --nocapture` computes the structure starts and references of the stored chunks around each target of the `structures` set and compares them with the chunks that vanilla wrote: the structure IDs, the piece boxes of jigsaw structures and mineshafts, and, for jigsaw starts, the NBT that Loam would save, field by field (without `liquid_settings`). It takes the first 100 chunks of each seed; `LOAM_PARITY_ALL=1` takes all. Without a recording the test says so and passes.

`cargo test -p loam-storage --test it anvil_structure_terrain_parity --release -- --nocapture` checks terrain adaptation: in the chunks of the `structures` set that hold blocks, it compares the blocks that the beardifier changes, outside the boxes of the pieces. Vanilla has run its feature step over them, so a few differ: on seed 12345 (361 chunks) vanilla has Loam's block in 421,261 of 444,646, and agrees on solid or not in 97.6%; the terrain without adaptation has the vanilla block in 74. It takes four chunks by default; `LOAM_PARITY_ALL=1` takes all (8 minutes).

## The features parity check

`cargo test -p loam-storage --test it anvil_features_parity --release -- --nocapture` (also part of `cargo xtask parity`) generates each target chunk of the `features` set with `loam_vanilla::worldgen::features::FeatureWorld` (the terrain of the 5 by 5 chunks around it and the decoration of the 3 by 3 chunks around it, x outside and z inside) and compares every block state id with the recorded chunk. It has one test for each dimension that has a recording (`LOAM_PARITY_DIMENSION=nether` picks one). It skips the `order_dependent_blocks` chunks and counts them, and counts apart what vanilla's block ticks did after promotion (fluid flowing into air, bubble columns rising from magma and soul sand), as the terrain check does. It prints the first differing blocks of each chunk and a table of the most frequent pairs (what Loam has against what vanilla has), which shows the feature type that is still missing. Options, all environment variables:

| Variable | Meaning |
|---|---|
| `LOAM_PARITY_LIMIT=n` | Compare the first `n` targets of each seed (default 2) |
| `LOAM_PARITY_ALL=1` | Compare all of them |
| `LOAM_PARITY_IGNORE_ORDER=1` | Do not skip the load order dependent chunks, to see how far a feature is from vanilla |
| `LOAM_PARITY_STRICT=1` | Fail on any differing block |
| `LOAM_PARITY_BASELINE=1` | Print the `baseline` lines of `features_parity/baseline.txt` |

Until features are complete, a chunk fails only when it differs by more than the recorded baseline allows ([ADR 0212](../adr/0212-features-parity-is-a-ratchet.md)).

Without a recording the test says so and passes.

### Where the features stand

With `LOAM_PARITY_ALL=1` on the three seeds, one recording of 2026-12-23:

| Dimension | Compared | Skipped for load order | Chunks that differ | Blocks that differ |
|---|---|---|---|---|
| Overworld | 369 | 2,895 | 87 | 6,523 |
| Nether | 1,398 | 1,866 | 64 | 3,971 |

The default sample of two chunks of each seed has no difference. The numbers change from recording to recording, because vanilla's load order does.

The differences come from the order of decoration. Six overworld and twelve Nether chunks, among them the worst of each, were traced in the server: every block that each feature of each decoration wrote, replayed in the server's order, was the same in Loam ([ADR 0320](../adr/0320-features-are-checked-against-a-trace-of-the-server.md)). A feature that crosses a chunk border sees what the neighbours have already written, and two recordings do not catch every chunk that depends on that.

Run `cargo xtask extract-data` again if your extract is older than 2026-12-23: its block flags mark no lava, and generation refuses them.

The test `anvil_vanilla_reference` of `loam-storage` also reads the recorded chunks into the chunk model, writes them and reads them again. It takes 256 chunks of each recording, or all of them with `LOAM_PARITY_ALL=1` and `--release`.

## The block entity parity check

`cargo test -p loam-storage --test it anvil_block_entity_parity --release -- --nocapture` compares the block entities that decoration fills with those of the `features` set, field by field. It takes two chunks of each seed that hold one, or every one with `LOAM_PARITY_ALL=1`, and skips the `order_dependent_blocks` chunks. A position whose block differs is counted and left to the features check. Without a recording the test says so and passes.

## The light parity check

`cargo test -p loam-storage --test it anvil_light_parity --release -- --nocapture` lights each target chunk of the End's `features` set with `vanilla:lighting`, from the blocks of the recorded chunk and its eight neighbours, and compares every sky and block light value with the light that vanilla stored. It skips the `order_dependent` chunks and counts them: in such a chunk vanilla's stored light can be older than a block that a neighbour wrote later. `cargo xtask parity --dimension end` runs it with the terrain and features checks.

The load order matters more than the `order_dependent_blocks` list shows: a chunk can be the same in both recorded orders and still differ from a third. When Loam decorated the neighbours in the reverse order, the differences on the three recorded overworld seeds rose from about 4,000 to 89,000 blocks, so Loam's order (x outside, z inside) is the one the recordings follow. A difference that stays under both of Loam's orders is more likely a real one. For single feature types, compare in a synthetic world instead: `crates/loam-vanilla/reference/CarvedFeatureReference.java` runs the server's classes without any order.

## Reference upgrades

Reference upgrades are worlds that old vanilla versions wrote, together with vanilla's own upgrade of them. The upgrade parity check compares Loam's upgrade with them.

```
cargo xtask extract-data
cargo xtask reference-upgrades --accept-eula
```

The task downloads the server jars of 1.18.2, 1.19.4, 1.20.6, 1.21.1 and the release before the current one into `.cache/`, checked by SHA-1. Each needs a Java of at least the version Mojang names for it; the task looks at `--java`, `$JAVA`, `java` on the path, `/usr/lib/jvm/` and `/opt/jdk/`, and names the versions it could not record. `--version <id>` records one old version. All five take about ten minutes.

For each old version, `data/vanilla/<version>/reference/upgrade/<old-version>/` holds:

| Entry | Content |
|---|---|
| `input/` | The old server's world folder: seed 12345, no structures, the chunks -4 to 3 on both axes at status `full`, and a row of blocks at `y = 120`, `z = 0` with the data that upgrades change (containers, signs, a spawner, banner, head, beehive, jukebox, renamed blocks and items) |
| `forced/` | A copy after the current server's `--forceUpgrade` |
| `expected/` | `forced/` after the current server loaded the chunks, with ticks frozen, and saved them |
| `manifest.json` | The versions, the chunk bounds and the `DataVersion`s |

Compare only the chunks within the manifest's bounds: the others in `expected/` were not loaded again.

`--forceUpgrade` alone is not what a player sees. For a chunk from before 26.1 it writes `status: minecraft:noise_biomes`, the old biomes as `noise_biomes`, and `retrogen`, so that the next load makes `biomes` again. Loading fills `biomes`, which differ from the old ones in places, and sets the status back to `full`.
