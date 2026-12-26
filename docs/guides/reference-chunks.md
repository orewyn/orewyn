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

`cargo xtask check` sets `OREWYN_PARITY_REQUIRE=1`, so it fails while a recording that a test reads is missing ([ADR 0365](../adr/0365-the-full-check-requires-every-recording.md)):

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
