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
| `--set terrain` or `--set features` | Record one set (default: both) |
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

`cargo test -p loam-anvil --test terrain_parity --release` generates each target chunk of the `terrain` set with `loam_vanilla_gen::terrain::TerrainGenerator` and compares every block (name, and the properties that the generator names) with the recorded chunk. It skips the `order_dependent` chunks and counts them. A water or lava block that the generator left as air next to a fluid that it marked for post processing is counted as fluid spread, not as a difference: vanilla ticks marked fluids when it promotes a chunk. Without a recording the test says so and passes. By default it compares the first six targets of each seed, because the generator is slow in a debug build. `LOAM_PARITY_ALL=1 cargo test -p loam-anvil --test terrain_parity --release` compares them all (242 chunks of four seeds, about two minutes, with no difference).

## The features parity check

`cargo test -p loam-anvil --test features_parity --release -- --nocapture` generates each target chunk of the `features` set with `loam_vanilla_gen::features::FeatureWorld` (the terrain of the 5 by 5 chunks around it and the decoration of the 3 by 3 chunks around it) and compares every block state id with the recorded chunk. It skips the `order_dependent_blocks` chunks and counts them. It prints the first differing blocks of each chunk and a table of the most frequent pairs (what Loam has against what vanilla has), which shows the feature type that is still missing. Options, all environment variables:

| Variable | Meaning |
|---|---|
| `LOAM_PARITY_LIMIT=n` | Compare the first `n` targets of each seed (default 2) |
| `LOAM_PARITY_ALL=1` | Compare all of them |
| `LOAM_PARITY_IGNORE_ORDER=1` | Do not skip the load order dependent chunks, to see how far a feature is from vanilla |

Without a recording the test says so and passes.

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
