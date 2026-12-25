# Reference chunks

Reference chunks are chunks that the vanilla server wrote for a seed. The parity check compares orewyn's world generation with them ([parity](../design/parity.md)). They are vanilla data, so they live in `data/vanilla/` and are never committed ([ADR 0012](../adr/0012-vanilla-data-not-committed.md)).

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
| `--set terrain`, `--set features` or `--set structures` | Record one set (default: all) |
| `--seed <n>` | Record one seed instead of the three fixed ones |
| `--preset <name>` | Record an overworld of a [world preset](worlds.md#world-presets), into `reference/preset_<name>/<set>/<seed>/`: `flat`, `flat_features` (a flat world with features and lakes), `large_biomes`, `amplified` or `single_biome_surface` |
| `--entities` | Record entity and POI files instead, into `data/vanilla/<version>/reference-entities/`, and check that vanilla reopens them after orewyn rewrote them. It also records, for three seeds, the chunks of an area with the animals that vanilla placed while it generated them, into `reference-animals/<seed>/` |
| `--quick` | A small chunk set: enough for the sample of `cargo xtask check`, and to try the recorder |
| `--java <path>` | The Java binary (default: `$JAVA` or `java`) |
| `--set light` | Make the `light` sets of one dimension from its `features` sets (see [the light parity check](#the-light-parity-check)) |
| `--verify <world>` | Do not record: open a copy of a world folder in the vanilla server, force every stored chunk of one dimension (`--dimension`, the overworld by default) to load and fail if the log has a warning or error |
| `--version <id>` | The release (default: the one `schema/java/version.toml` targets) |

## What you get

For each set and seed, `data/vanilla/<version>/reference/<set>/<seed>/` holds a vanilla world folder with the first run's chunks (the target chunks and the lower-status chunks around them), `level.dat` and `data/`, and `manifest.json`:

- `targets`: the chunks to compare, all at status `full`.
- `spawn_chunk`: the chunk of the world spawn.
- `order_dependent`: target chunks whose generated data (blocks, heightmaps, block entities, ticks) differs between the two load orders.
- `order_dependent_blocks`: target chunks whose blocks alone differ between the two load orders. No check skips these; the terrain and light checks skip `order_dependent`.
- `seconds_forward` and `seconds_reverse`: how long vanilla took for each run. These are the baseline for the benchmark of `vanilla:overworld`.

Next to the manifest, `order.txt` lists the chunks in the order in which the first run decorated them, one line `dimension x z` for each. The recorder writes it with a Java agent (`crates/orewyn/java/DecorationOrderAgent.java`, built with the `javac` and `jar` next to `--java`) and fails when two decorations overlapped or a chunk was decorated twice, because the order would not be total ([ADR 0310](../adr/0310-parity-replays-vanillas-decoration-order.md)). It also freezes ticks before it loads chunks.

A run fails when a server ran out of memory or did not exit cleanly, because the world it saved may be incomplete; delete nothing and run the command again with more free memory. A server may use 8 GB of heap; set `JDK_JAVA_OPTIONS` (for example `-Xmx10G`) to change that ([ADR 0610](../adr/0610-the-recorder-refuses-a-failed-server.md)).

Only generated data is compared (status, sections, heightmaps, block entities, ticks). `LastUpdate` and `InhabitedTime` are the clock of the run.

## How it works

For each seed the recorder first starts the server once to read the world spawn from `level.dat` (`Data.spawn.pos`), because the chunk set is planned around it. It then starts a fresh world, forces one batch of up to 16 by 16 chunks to load with `forceload add`, saves, and reads the region files with `orewyn::storage::anvil` until every chunk of the batch has status `full`, then the next batch. The second run does the same with the batches in reverse order.

## What the full check needs

`cargo xtask check` sets `OREWYN_PARITY_REQUIRE=1`, so it fails while a recording is missing ([ADR 0365](../adr/0365-the-full-check-requires-every-recording.md)). Record the small set of each, then the whole `structures` sets, because the small ones hold no village:

```
cargo xtask reference-chunks --accept-eula --quick
cargo xtask reference-chunks --accept-eula --quick --dimension nether
cargo xtask reference-chunks --accept-eula --quick --dimension end
cargo xtask reference-chunks --accept-eula --set structures
cargo xtask reference-chunks --accept-eula --set structures --dimension nether
cargo xtask reference-chunks --accept-eula --set structures --dimension end
cargo xtask reference-chunks --accept-eula --entities
cargo xtask reference-chunks --accept-eula --quick --set features --seed 12345 --preset flat
cargo xtask reference-chunks --accept-eula --quick --set features --seed 12345 --preset flat_features
cargo xtask reference-chunks --accept-eula --quick --set features --seed 12345 --preset large_biomes
cargo xtask reference-chunks --accept-eula --quick --set features --seed 12345 --preset amplified
cargo xtask reference-chunks --accept-eula --quick --set features --seed 12345 --preset single_biome_surface
cargo xtask reference-chunks --accept-eula --quick --set structures --seed 12345 --preset flat
cargo xtask reference-upgrades --accept-eula
cargo xtask slime-tool
```

The last one fetches the [Slime tool](../adr/i0305-the-slime-format-checked-against-the-tool.md), and its [1.21 build](../adr/i0306-slime-maps-of-older-minecraft.md), which needs Java 25 (`--java <path>`). `cargo xtask extract-data` removes the recordings, so record them again after it.

## Check that vanilla opens an orewyn world

```
cargo xtask reference-chunks --accept-eula --verify worlds/world
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension nether
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension end
```

The task copies the world (vanilla never changes yours), starts the vanilla server on the copy, loads every chunk that the region files of the dimension store, and prints the warnings and errors that the server logged. It ignores the offline-mode notice and "Can't keep up". It passes when nothing else is logged. Its server has a port of its own (25599), so it can run next to a recording. Stop the orewyn instance first or the copy carries nothing of its `session.lock`.

## The terrain parity check

`cargo xtask parity` runs the terrain, features and light parity tests of `orewyn::storage` in a release build. The terrain test (`anvil_terrain_parity`) generates each target chunk of the recorded `terrain` sets with the generator of the dimension and compares every block state and biome with the recorded chunk. It skips the `order_dependent` chunks and counts them. A water or lava block that the generator left as air next to the same fluid is counted as fluid spread, not as a difference: vanilla ticks marked fluids when it promotes a chunk.

| Option | Meaning |
|---|---|
| `--dimension overworld`, `nether` or `end` | One dimension (default: all) |
| `--set terrain`, `features`, `light` or `structures` | One set (default: all but `structures`) |
| `--full` | Every recorded chunk, not a sample of each seed |
| `--quick` | The sample, and a missing recording is a failure (`OREWYN_PARITY_REQUIRE=1`) |

## The structures parity check

The common chunks of a seed hold almost no structure, so the overworld `structures` set also records 9 by 9 chunks around one village of each kind, a pillager outpost, an ancient city, trail ruins, trial chambers, strongholds and mineshafts, and an ocean monument, a cold and a warm ocean ruin, a shipwreck, a beached shipwreck, buried treasure, 5 by 5 chunks around a desert pyramid, a jungle temple, a swamp hut, an igloo and a ruined portal of each overworld kind, 15 by 15 chunks around one woodland mansion, and 5 by 5 chunks around one abandoned camp of each of its 18 kinds, and, on seed 424242424242, 5 by 5 chunks of a mangrove swamp (`crates/orewyn/src/bin/xtask/reference/landmarks.rs`). `cargo test -p orewyn --test it anvil_mangrove_parity --release` compares three whole chunks of that swamp, trees and all; with a recording from before the swamp was added it says so and passes, unless `OREWYN_PARITY_REQUIRE` is set. The Nether's set records 13 by 13 chunks around one fortress, bastion remnant, nether fossil and ruined portal. The End's set records one end city for each seed. `cargo test -p orewyn --test it anvil_structure_blocks_parity --release` compares every block, block entity and mineshaft chest minecart inside the pieces of villages, strongholds, mineshafts, pillager outposts, ancient cities, trail ruins, trial chambers, camps, woodland mansions, end cities, temples, swamp huts, igloos, ruined portals, those three and the ocean structures, decorated in vanilla's order, except what fluids and magma did after generation and two known one-block holes in an iceberg, and fails on a recording without one of them. Outside the boxes of a ruined portal it counts only netherrack, magma and jungle leaves. It also compares what the start chunks save.

`cargo test -p orewyn --test it anvil_structure_parity --release -- --nocapture` computes the structure starts and references of the stored chunks around each target of the `structures` set and compares them with the chunks that vanilla wrote: the structure IDs, the piece boxes of jigsaw structures, strongholds, mineshafts, mansions, end cities and the ocean structures, and, for their starts, the NBT that orewyn would save, field by field (without `liquid_settings` and the decoration flags `hps`, `Chest` and `Mob`, and the heights that ocean ruins, shipwrecks and buried treasure find only when a chunk is decorated). It takes about 100 chunks of each seed, spread over the set; `OREWYN_PARITY_ALL=1` takes all. Without a recording the test says so and passes, except in the full `cargo xtask check`, and a recording without a structure fails it.

`cargo test -p orewyn --test it anvil_structure_terrain_parity --release -- --nocapture` checks terrain adaptation: in the chunks of the `structures` set that hold blocks, it compares the blocks that the beardifier changes, outside the boxes of the pieces. Vanilla has run its feature step over them, so it leaves out the blocks that features write over stone, and a few others still differ: on seed 12345 (361 chunks) vanilla has orewyn's block in 421,261 of 444,646, and agrees on solid or not in 97.6%; the terrain without adaptation has the vanilla block in 74. It takes four chunks by default; `OREWYN_PARITY_ALL=1` takes all (8 minutes).

## The features parity check

`cargo test -p orewyn --test it anvil_features_parity --release -- --nocapture` (also part of `cargo xtask parity`) replays each recording of the `features` sets: it decorates chunks with `orewyn::vanilla::worldgen::features::FeatureWorld` in the order of `order.txt` and compares every block state id of a target chunk once nothing can write into it any more. No target is left out for its load order. The test has one function for each dimension (`OREWYN_PARITY_DIMENSION=nether` picks one) and one thread for each seed. Each target is promoted first, as the server does when a chunk becomes full. It counts apart what vanilla did after generation (fluid flowing into air, over the plants that it breaks or into blocks that hold it, bubble columns rising from magma and soul sand), as the terrain check does. It prints the first differing blocks of each chunk and a table of the most frequent pairs (what orewyn has against what vanilla has), which shows the feature type that is still wrong. Options, all environment variables:

| Variable | Meaning |
|---|---|
| `OREWYN_PARITY_LIMIT=n` | Compare `n` targets of each seed (default 2), those far from spawn first because their replay is short |
| `OREWYN_PARITY_ALL=1` | Compare all of them |
| `OREWYN_PARITY_REQUIRE=1` | Fail when a recording is missing, with the command that records it |

The test also replays the `features` set of each world preset, reading the preset from the recorded world, and checks the column of the world spawn. `anvil_structure_parity` compares the structure starts of the flat `structures` set.

A single differing block fails the check ([ADR 0321](../adr/0321-features-parity-allows-no-difference.md)).

For single feature types, compare in a synthetic world instead: `crates/orewyn/reference/vanilla/CarvedFeatureReference.java` runs the server's classes without any order.

### Where the features stand

With `OREWYN_PARITY_ALL=1` on the three recorded seeds (3,264 chunks of each dimension), one recording of 2026-12-23, the Nether matches vanilla in every block. In new recordings of the same day, the overworld of seeds 12345 and 424242424242 (2,176 chunks) does too. Traced chunks match the server block for block ([ADR 0320](../adr/0320-features-are-checked-against-a-trace-of-the-server.md)).

Run `cargo xtask extract-data` again if your extract is older than 2026-12-23: its block flags mark no lava, and generation refuses them.

The test `anvil_vanilla_reference` of `orewyn::storage` also reads the recorded chunks into the chunk model, writes them and reads them again. It takes 256 chunks of each recording, or all of them with `OREWYN_PARITY_ALL=1` and `--release`.

## The block entity parity check

`cargo test -p orewyn --test it anvil_block_entity_parity --release -- --nocapture` compares the block entities that decoration fills with those of the `features` set, field by field. It takes two chunks of each seed that hold one, or every one with `OREWYN_PARITY_ALL=1`, and skips the `order_dependent_blocks` chunks. A position whose block differs is counted and left to the features check. Without a recording the test says so and passes, except in the full `cargo xtask check`.

## The light parity check

The light that vanilla stores while it generates can be older than the blocks of its chunk: a feature of a later chunk places leaves next to a chunk that is already lit. So the light has a set of its own, `reference/<dimension>/light/<seed>/`, which the vanilla server makes from the `features` set ([ADR 0380](../adr/0380-light-reference-and-spawn-on-finished-chunks.md)):

```
cargo xtask reference-chunks --accept-eula --set features --dimension nether
cargo xtask reference-chunks --accept-eula --set light --dimension nether
```

A run without `--set` records the light set too. `--set light` removes the light from a copy of each recorded seed, loads it with the ticks frozen, and saves it again. It takes about a minute a seed.

`cargo test -p orewyn --test it anvil_light_parity --release -- --nocapture` lights each target of the `light` set with `vanilla:lighting`, from the blocks of the chunk and its eight neighbours, and compares every sky and block light value with vanilla's. No chunk is skipped for the load order; a target whose neighbours are not all `full` is not compared. It takes 16 chunks of each seed; `OREWYN_PARITY_ALL=1` takes all.

## The client tests

`crates/orewyn/tests/it/reference_worlds.rs` uses the `light` sets too. In each dimension a test client joins an instance that serves a copy of the recorded world without its light, and must see the recorded blocks, biomes and light exactly. In a world that the instance generates from the recorded seed, it must see the recorded biomes and join at vanilla's world spawn. Without a recording a test says so and passes; with `OREWYN_PARITY_REQUIRE=1` it fails.

## Reference upgrades

Reference upgrades are worlds that old vanilla versions wrote, together with vanilla's own upgrade of them. The upgrade parity check compares orewyn's upgrade with them.

```
cargo xtask extract-data
cargo xtask reference-upgrades --accept-eula
```

The task downloads the server jars of 1.18.2, 1.19.4, 1.20.6, 1.21.1 and the release before the current one into `.cache/`, checked by SHA-1. Each needs a Java of at least the version Mojang names for it; the task looks at `--java`, `$JAVA`, `java` on the path, `/usr/lib/jvm/` and `/opt/jdk/`, and names the versions it could not record. `--version <id>` records one old version. All five take about ten minutes.

For each old version, `data/vanilla/<version>/reference/upgrade/<old-version>/` holds:

| Entry | Content |
|---|---|
| `input/` | The old server's world folder: seed 12345, no structures, the chunks -4 to 3 on both axes at status `full`, and a row of blocks at `y = 120`, `z = 0` with the data that upgrades change (containers, signs, a spawner, banner, head, beehive, jukebox, renamed blocks and items), and south of it, under a roof, summoned entities (mobs with equipment, attributes, effects, leashes, saddles and trades, armor stands, hanging and dropped items, boats, minecarts, projectiles, clouds, displays, passengers) |
| `forced/` | A copy after the current server's `--forceUpgrade` |
| `expected/` | `forced/` after the current server loaded the chunks, with ticks frozen, and saved them |
| `blend_input/` | A copy of `expected/`, with the chunks that the old server left half made |
| `blended/` | `blend_input/` after the current server generated the chunks -12 to 11 around it, with empty feature lists |
| `manifest.json` | The versions, the chunk bounds and the `DataVersion`s |

Compare only the chunks within the manifest's bounds: the others in `expected/` were not loaded again.

`cargo test -p orewyn --test it anvil_blending_parity --release` generates the chunks around `blend_input/` and compares every block and biome with `blended/`, and the terrain of half-made old chunks and the surface heights that old chunks are saved with ([blending](../design/worlds.md#blending-with-old-chunks-adr-i0422)). It takes 12 chunks of each recording, those next to the old ones among them; `OREWYN_PARITY_ALL=1` takes all. A recording without `blending_data`, as of a version close to the current one, has nothing to blend with and is not compared. A recording from before blending has no `blended/`, and one from before half-made chunks were compared has none in `blend_input/`: record it again.

The entity test (`upgrade_reference_entities`) compares the entity files of `input/`, upgraded, with those of `forced/`, entity by UUID. Vanilla's raw upgrade leaves some keys behind after it moved their value, such as `ArmorItems` next to `equipment`; the server drops them when it saves. The test lists them and ignores only their absence in orewyn's output. It skips the few entity chunks that `--forceUpgrade` leaves unchanged.

`--forceUpgrade` alone is not what a player sees. For a chunk from before 26.1 it writes `status: minecraft:noise_biomes`, the old biomes as `noise_biomes`, and `retrogen`, so that the next load makes `biomes` again. Loading fills `biomes`, which differ from the old ones in places, and sets the status back to `full`.
