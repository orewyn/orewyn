# Reference chunks

Reference chunks are chunks that the vanilla server wrote for a seed. The storage and client tests of Orewyn read them ([parity](../design/parity.md)). They are vanilla data, so they live in `data/vanilla/` and are never committed ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)).

## Record them

You need the vanilla server and its data, Java 25 or newer, and a network connection for the first step:

```
cargo xtask extract-data
cargo xtask reference-chunks --accept-eula
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA) for the local, throwaway server that the task starts. `eula=true` in the `eula.txt` of the folder you run the task from accepts it too, and then you can leave the flag out. This holds for every task on this page. Without either, the task stops ([ADR-2820](../adr/ADR-2820-eula-txt-accepts-the-eula.md)). The full run starts the server for every set and seed and takes a long time (about two runs of 1,100 chunks for each of three seeds and two sets). Options:

| Option | Meaning |
|---|---|
| `--dimension nether` or `end` | Record the Nether or the End instead of the overworld, into `reference/the_nether/<set>/<seed>/` or `reference/the_end/<set>/<seed>/` |
| `--set terrain` or `--set features` | Record one set (default: both, then `light`) |
| `--seed <n>` | Record one seed instead of the three fixed ones |
| `--preset <name>` | Record an overworld of a [world preset](worlds.md#world-presets), into `reference/preset_<name>/<set>/<seed>/`: `flat`, `flat_features` (a flat world with features and lakes), `large_biomes`, `amplified` or `single_biome_surface` |
| `--entities` | Record entity and POI files instead, into `data/vanilla/<version>/reference-entities/`, and check that vanilla reopens them after Orewyn rewrote them. It also records, for three seeds, the chunks of an area with the animals that vanilla placed while it generated them, into `reference-animals/<seed>/` |
| `--quick` | A small chunk set: enough for the sample of `cargo xtask check`, and to try the recorder |
| `--places <x,z;x,z>` | Squares of 8 by 8 chunks at these chunks, in place of the usual ones: terrain to measure on ([performance](../design/performance.md#lighting-chunk-packets-and-region-files)) |
| `--java <path>` | The Java binary (default: `$JAVA` or `java`) |
| `--set light` | Make the `light` sets of one dimension from its `features` sets (see [the client tests](#the-client-tests)) |
| `--verify <world>` | Do not record: open a copy of a world folder in the vanilla server, force every stored chunk of one dimension (`--dimension`, the overworld by default) to load and fail if the log has a warning or error |
| `--version <id>` | The release (default: the one `schema/java/version.toml` targets) |

## What you get

For each set and seed, `data/vanilla/<version>/reference/<set>/<seed>/` holds a vanilla world folder with the first run's chunks (the target chunks and the lower-status chunks around them), `level.dat` and `data/`, and `manifest.json`:

- `targets`: the chunks to compare, all at status `full`.
- `spawn_chunk`: the chunk of the world spawn.
- `order_dependent`: target chunks whose generated data (blocks, heightmaps, block entities, ticks) differs between the two load orders.
- `order_dependent_blocks`: target chunks whose blocks alone differ between the two load orders. No check skips these.
- `seconds_forward` and `seconds_reverse`: how long vanilla took for each run.

The recorder freezes ticks before it loads chunks.

A run fails when a server ran out of memory or did not exit cleanly, because the world it saved may be incomplete; delete nothing and run the command again with more free memory. A server may use 8 GB of heap; set `JDK_JAVA_OPTIONS` (for example `-Xmx10G`) to change that ([ADR-0224](../adr/ADR-0224-the-recorder-refuses-a-failed-server.md)).

Only generated data is compared (status, sections, heightmaps, block entities, ticks). `LastUpdate` and `InhabitedTime` are the clock of the run.

## How it works

For each seed the recorder first starts the server once to read the world spawn from `level.dat` (`Data.spawn.pos`), because the chunk set is planned around it. It then starts a fresh world, forces one batch of up to 16 by 16 chunks to load with `forceload add`, saves, and reads the region files with `orewyn::storage::anvil` until every chunk of the batch has status `full`, then the next batch. The second run does the same with the batches in reverse order.

## What the full check needs

`cargo xtask check` sets `OREWYN_PARITY_REQUIRE=1`, so it fails while a recording that a test reads is missing ([ADR-0198](../adr/ADR-0198-the-full-check-requires-every-recording.md)):

```
.github/scripts/test-data.sh
```

The script extracts the vanilla data, makes every recording, as [GitHub Actions](github-actions.md) does. To make one recording again, run its line of the script.

`cargo xtask extract-data` removes the recordings, so record them again after it.

## Check that vanilla opens an Orewyn world

```
cargo xtask reference-chunks --accept-eula --verify worlds/world
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension nether
cargo xtask reference-chunks --accept-eula --verify worlds/world --dimension end
```

The task copies the world (vanilla never changes yours), starts the vanilla server on the copy, loads every chunk that the region files of the dimension store, and prints the warnings and errors that the server logged. It ignores the offline-mode notice and "Can't keep up". It passes when nothing else is logged. Its server has a port of its own (25599), so it can run next to a recording. Stop the Orewyn instance first or the copy carries nothing of its `session.lock`.

## The client tests

Two tests use the `light` sets. `crates/orewyn/tests/it/reference_worlds/light.rs` lights the recorded chunks of every seed of every dimension with `vanilla:lighting` and compares each cell with vanilla's light. It takes up to 256 chunks of each seed, or all with `OREWYN_PARITY_ALL=1`. In `reference_worlds.rs`, in each dimension a test client joins an instance that serves a copy of the recorded world without its light, and must see the recorded blocks, biomes and light exactly, and in the overworld it must join at vanilla's world spawn. It takes one seed of each dimension. Without a recording a test says so and passes; with `OREWYN_PARITY_REQUIRE=1` it fails.

## The round-trip world

```
cargo xtask reference-world --accept-eula
```

The task runs a flat vanilla server with a test client as the player `Capture`, and records `data/vanilla/<version>/reference-world/`: a player with items in the hotbar, the inventory, the armour slot, the off hand and the ender chest, containers and entities that hold items with components, the time of day 13000, and a scheduled block tick and fluid tick that are pending because ticks are frozen. `crates/orewyn/tests/it/upgrade_world/round_trip.rs` opens a copy with Orewyn, expects both ticks to run, and compares the containers, the items and the time that Orewyn saves with the recording.

## Reference upgrades

Reference upgrades are worlds that old vanilla versions wrote, together with vanilla's own upgrade of them. The upgrade parity check compares Orewyn's upgrade with them.

```
cargo xtask extract-data
cargo xtask reference-upgrades --accept-eula
```

The task downloads the server jars of 1.18.2, 1.19.4, 1.20.6, 1.21.1 and the release before the current one into `.cache/`, checked by SHA-1. Each needs a Java of at least the version Mojang names for it; the task looks at `--java`, `$JAVA`, `java` on the path, `/usr/lib/jvm/` and `/opt/jdk/`, and names the versions it could not record. `--java <path>` uses that one Java for every version; Java 25 runs them all. `--version <id>` records one old version. All five take about ten minutes.

For each old version, `data/vanilla/<version>/reference/upgrade/<old-version>/` holds:

| Entry | Content |
|---|---|
| `input/` | The old server's world folder: seed 12345, no structures, the chunks -4 to 3 on both axes at status `full`, and a row of blocks at `y = 120`, `z = 0` with the data that upgrades change (containers, signs, a spawner, banner, head, beehive, jukebox, renamed blocks and items), and south of it, under a roof, summoned entities (mobs with equipment, attributes, effects, leashes, saddles and trades, armor stands, hanging and dropped items, boats, minecarts, projectiles, clouds, displays, passengers) |
| `forced/` | A copy after the current server's `--forceUpgrade` |
| `expected/` | `forced/` after the current server loaded the chunks, with ticks frozen, and saved them |
| `manifest.json` | The versions, the chunk bounds and the `DataVersion`s |

Compare only the chunks within the manifest's bounds: the others in `expected/` were not loaded again.

The entity test (`upgrade_reference_entities`) compares the entity files of `input/`, upgraded, with those of `forced/`, entity by UUID. Vanilla's raw upgrade leaves some keys behind after it moved their value, such as `ArmorItems` next to `equipment`; the server drops them when it saves. The test lists them and ignores only their absence in Orewyn's output. It skips the few entity chunks that `--forceUpgrade` leaves unchanged.

`--forceUpgrade` alone is not what a player sees. For a chunk from before 26.1 it writes `status: minecraft:noise_biomes`, the old biomes as `noise_biomes`, and `retrogen`, so that the next load makes `biomes` again. Loading fills `biomes`, which differ from the old ones in places, and sets the status back to `full`.
