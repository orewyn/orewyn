# Reference chunks

Reference chunks are chunks that the vanilla server wrote for a seed. The parity check compares Loam's world generation with them ([parity](../design/parity.md)). They are vanilla data, so they live in `data/vanilla/` and are never committed ([ADR 0012](../adr/0012-vanilla-data-not-committed.md)).

## Record them

You need the vanilla server and its data, Java 25 or newer, and a network connection for the first step:

```
cargo xtask extract-data
cargo xtask reference-chunks --accept-eula
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA) for the local, throwaway server that the task starts. The full run starts the server for every set and seed and takes a long time (about two runs of 1,100 chunks for each of three seeds and two sets). Options:

| Option | Meaning |
|---|---|
| `--dimension nether` or `end` | Record the Nether or the End instead of the overworld, into `reference/the_nether/<set>/<seed>/` or `reference/the_end/<set>/<seed>/` |
| `--set terrain` or `--set features` | Record one set (default: both) |
| `--seed <n>` | Record one seed instead of the three fixed ones |
| `--quick` | A small chunk set, to try the recorder |
| `--java <path>` | The Java binary (default: `$JAVA` or `java`) |
| `--verify <world>` | Do not record: open a copy of a world folder in the vanilla server, force every stored chunk of the overworld, the Nether and the End to load and fail if the log has a warning or error |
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

`cargo xtask parity` runs `loam-anvil`'s `terrain_parity` test in a release build. It generates each target chunk of the recorded `terrain` sets with the generator of the dimension and compares every block state and biome with the recorded chunk. It skips the `order_dependent` chunks and counts them. A water or lava block that the generator left as air next to the same fluid is counted as fluid spread, not as a difference: vanilla ticks marked fluids when it promotes a chunk. A dimension with no recording says so and passes.

| Option | Meaning |
|---|---|
| `--dimension overworld`, `nether` or `end` | One dimension (default: all). With `end`, the check also compares the `features` set. |
| `--full` | Every recorded chunk, not the first six of each seed |

## The features parity check

`cargo test -p loam-anvil --test features_parity --release -- --nocapture` generates each target chunk of the `features` set with `loam_vanilla_gen::features::FeatureWorld` (the terrain of the 5 by 5 chunks around it and the decoration of the 3 by 3 chunks around it) and compares every block state id with the recorded chunk. It skips the `order_dependent_blocks` chunks and counts them. It prints the first differing blocks of each chunk and a table of the most frequent pairs (what Loam has against what vanilla has), which shows the feature type that is still missing. Options, all environment variables:

| Variable | Meaning |
|---|---|
| `LOAM_PARITY_LIMIT=n` | Compare the first `n` targets of each seed (default 2) |
| `LOAM_PARITY_ALL=1` | Compare all of them |
| `LOAM_PARITY_IGNORE_ORDER=1` | Do not skip the load order dependent chunks, to see how far a feature is from vanilla |

Without a recording the test says so and passes.

## The light parity check

`cargo test -p loam-anvil --test light_parity --release -- --nocapture` lights each target chunk of the End's `features` set with `vanilla:lighting`, from the blocks of the recorded chunk and its eight neighbours, and compares every sky and block light value with the light that vanilla stored. It skips the `order_dependent` chunks and counts them: in such a chunk vanilla's stored light can be older than a block that a neighbour wrote later. `cargo xtask parity --dimension end` runs it with the terrain and features checks.
