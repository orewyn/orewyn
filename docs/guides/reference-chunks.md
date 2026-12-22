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
| `--set terrain`, `--set features` or `--set structures` | Record one set (default: all) |
| `--seed <n>` | Record one seed instead of the three fixed ones |
| `--quick` | A small chunk set, to try the recorder |
| `--java <path>` | The Java binary (default: `$JAVA` or `java`) |
| `--verify <world>` | Do not record: open a copy of a world folder in the vanilla server, force every stored chunk to load and fail if the log has a warning or error |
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

For each seed the recorder first starts the server once to read the world spawn from `level.dat` (`Data.spawn.pos`), because the chunk set is planned around it. It then starts a fresh world, forces one batch of up to 16 by 16 chunks to load with `forceload add`, saves, and reads the region files with `loam-anvil` until every chunk of the batch has status `full`, then the next batch. The second run does the same with the batches in reverse order.

## Check that vanilla opens a Loam world

```
cargo xtask reference-chunks --accept-eula --verify worlds/world
```

The task copies the world (vanilla never changes yours), starts the vanilla server on the copy, loads every chunk that the overworld region files store, and prints the warnings and errors that the server logged. It ignores the offline-mode notice and "Can't keep up". It passes when nothing else is logged. Stop the Loam instance first or the copy carries nothing of its `session.lock`.

## The terrain parity check

`cargo test -p loam-anvil --test terrain_parity --release` generates each target chunk of the `terrain` set with `loam_vanilla_gen::terrain::TerrainGenerator` and compares every block (name, and the properties that the generator names) with the recorded chunk. It skips the `order_dependent` chunks and counts them. A water or lava block that the generator left as air next to a fluid that it marked for post processing is counted as fluid spread, not as a difference: vanilla ticks marked fluids when it promotes a chunk. Without a recording the test says so and passes. By default it compares the first six targets of each seed, because the generator is slow in a debug build. `LOAM_PARITY_ALL=1 cargo test -p loam-anvil --test terrain_parity --release` compares them all (about a thousand chunks for each recorded seed, under a minute for each, with no difference).

## The structures parity check

`cargo test -p loam-anvil --test structure_parity --release -- --nocapture` computes the structure starts and references of the stored chunks around each target of the `structures` set and compares them with the chunks that vanilla wrote: the structure IDs, the piece boxes of jigsaw structures and mineshafts, and, for jigsaw starts, the NBT that Loam would save, field by field (without `liquid_settings`). It takes the first 100 chunks of each seed; `LOAM_PARITY_ALL=1` takes all. Without a recording the test says so and passes.

`cargo test -p loam-anvil --test structure_terrain_parity --release -- --nocapture` checks terrain adaptation: in the chunks of the `structures` set that hold blocks, it compares the blocks that the beardifier changes, outside the boxes of the pieces. Vanilla has run its feature step over them, so a few differ: on seed 12345 (361 chunks) vanilla has Loam's block in 421,261 of 444,646, and agrees on solid or not in 97.6%; the terrain without adaptation has the vanilla block in 74. It takes four chunks by default; `LOAM_PARITY_ALL=1` takes all (8 minutes).

## The features parity check

`cargo test -p loam-anvil --test features_parity --release -- --nocapture` generates each target chunk of the `features` set with `loam_vanilla_gen::features::FeatureWorld` (the terrain of the 5 by 5 chunks around it and the decoration of the 3 by 3 chunks around it) and compares every block state id with the recorded chunk. It skips the `order_dependent_blocks` chunks and counts them. It prints the first differing blocks of each chunk and a table of the most frequent pairs (what Loam has against what vanilla has), which shows the feature type that is still missing. Options, all environment variables:

| Variable | Meaning |
|---|---|
| `LOAM_PARITY_LIMIT=n` | Compare the first `n` targets of each seed (default 2) |
| `LOAM_PARITY_ALL=1` | Compare all of them |
| `LOAM_PARITY_IGNORE_ORDER=1` | Do not skip the load order dependent chunks, to see how far a feature is from vanilla |

Without a recording the test says so and passes.
