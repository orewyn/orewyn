<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::vanilla

Purpose: the first-party vanilla providers, which make an orewyn world behave like a Java Edition world. One module for each provider or engine ([ADR 0218](../../docs/adr/0218-fewer-crates.md)):

| Module | What it is |
|---|---|
| `worldgen` | `vanilla:overworld`, `vanilla:nether` and `vanilla:end`: Java-exact random sources, noise, density functions, biomes, surface, carvers, features |
| `light` | `vanilla:lighting`: initial sky and block light |
| `blocks` | `vanilla:blocks`: placement states, shape updates, support rules |
| `physics` | `vanilla:physics`: collision of a box with block shapes, and the movement of a player |
| `spawning` | `vanilla:spawning`: the natural spawn cycle and despawning ([ADR i0207](../../../../docs/adr/i0207-the-spawn-cycle.md)) |
| `mobs` | `vanilla:mobs`: the vanilla mobs that act, on shared behaviours ([AI design](../../../../docs/design/ai.md#vanilla-mobs)) |
| `redstone` | The parity redstone engine of `vanilla:redstone`, on its own `Host` trait |
| `loot` | The loot table engine |
| `rules` | World rules: game rules, weather, sleeping, the world border |
| `progress` | Advancements and statistics |

Depends on `orewyn_shared::world` only. Must not depend on the protocol, the network, the storage formats, the kernel, the plugin model or the host. A module uses no other module, except that `blocks`, `loot`, `rules` and `spawning` use `worldgen` for the Java random sources and the block state registry. `cargo xtask check` enforces both (step "layering").

Tests: unit tests next to the code, and one integration test binary for each module in `tests/<module>/`, run with `cargo test -p orewyn --test <module>`. Most need the vanilla data (`cargo xtask extract-data`). The Java programs and their recorded output are in `reference/`.

## `worldgen`

Purpose: `vanilla:overworld`, `vanilla:nether` and `vanilla:end`, the vanilla generators, native and Tier 1 ([ADR 0103](../../../../docs/adr/0103-the-vanilla-generator-crate-and-java-exact-maths.md)). It computes the same numbers as the vanilla server, bit for bit, so its maths follows Java's rules.

Public API (milestone 0.1.0, track B, in progress):

- `stem`: `Stem`, what differs between dimensions: generator ID, dimension type, extent, ceiling, noise settings and biome source ([ADR 0137](../../../../docs/adr/0137-the-vanilla-worldgen-parent-id.md)). `Stem::OVERWORLD`, `Stem::NETHER`. Every other value comes from the data (`terrain::NoiseSettings`).

- `random`: `RandomSource` and `PositionalFactory`, with `LegacyRandom`, `XoroshiroRandom` and their factories, `JavaRandom` (`java.util.Random`), `get_seed` (`Mth.getSeed`), `java_string_hash` and `seed_from_text`.
- `noise`: `PerlinNoise`, `SmearedPerlinNoise`, `NoiseStack`, `NormalNoise` (including the old `firstOctave` and `amplitudes` form) and the octave stacks of the blended terrain noise. They compute in `f32` as 26.4.1 does, and have a batch path over a `Volume` ([ADR 0104](../../../../docs/adr/0104-vanilla-26-noise-is-float-and-batched.md)).
- `data`, `state`: `WorldgenData` (the worldgen JSON of `data/vanilla/<version>`) and `RandomState` (the seed and its noises).
- `density`: `compile` turns a density function JSON into a `Sampler`, and `compile_all` turns several into samplers that share one flat array of operators, with column caches for what does not depend on Y ([ADR 0148](../../../../docs/adr/0148-density-functions-are-one-shared-graph.md)). `Bounds` gives an upper bound of a function over a box of blocks; the ore veins use it to skip the cells that cannot hold a vein. `Bounds::without_noise_samples` bounds noise by its amplitudes; the terrain fill uses it to leave out the final density of the sky. A `Sampler` has vanilla's point path (`sample_value`) and volume path (`sample_volume`, over a `Volume` and an `f32` buffer; it rounds differently from the point path where vanilla's does). Ported: constants, `noise` with shifts, `shift`, `shift_a`, `shift_b`, `cache` (a pass-through, since every node is cached), the six binary operators, the unary ones, `clamp`, `range_choice`, `lerp`, `gradient`, `spline`, `interval_select`, `find_top_surface`, `upscale` (linear modes), `old_blended_noise`, and `blend_*` and `beardifier` without a blender or structures. The overworld router's `temperature`, `vegetation`, `continents`, `erosion`, `depth`, `ridges`, `final_density` and `chunk_surface_level` match the server, points and volumes. Not yet: `upscale` with only nearest neighbour or the other modes, and the `Blender`.
- `biome::BiomeProvider`: where the noise biomes of a dimension come from; `MultiNoise` is the climate search of the overworld and the Nether.
- `biome`: `BiomeSource`, the multi-noise search tree (built and searched as `Climate.RTree` does) over the overworld parameter list, read from `reports/biome_parameters/overworld.json` of the extracted data. 3,800 searches match the server, with the climate of 800 quart positions. `biome::EndBiomeSource` is the End's source (`TheEndBiomeSource`), which picks by the distance from the middle and the router's `erosion`; the `end_outer_islands`, `distance_to_point` and `slice` density functions under it match the server bit for bit (`reference/EndReference.java` prints `end.txt`: three seeds, 400 island samples and 2,000 biomes each).
- `terrain` (in progress): `Block`, `Bound` (a density function bound to a chunk; its volume path falls back to the point path until the density thread lands it), `NoiseColumn`, and `terrain::material`, the framework of the 26.4.1 material rules (`MaterialRule`, `RuleEvaluator`, `MaterialCondition`, `ConditionEvaluator`, `MaterialContext` with the lazy per-column and per-block caches, and the `block`, `sequence` and `condition` rules). `terrain::aquifer`: the noise based aquifer and the sea fluid picker, matching the server for three seeds and nine chunks (`reference/AquiferReference.java` prints `aquifer.txt`). `NoiseChunk`, `fill_column`, `fill_chunk`, the `ore_vein` rule and `TerrainGenerator` (the `noise` status of the overworld: climate, jittered block biomes, carving mask, aquifer, the material rule tree). `ChunkFillReference.java` prints `chunk_fill.txt`: 24 chunks of three seeds, aquifer, ore veins and stone, match `ChunkTerrainBuilder`. The recorded `terrain` chunks match through `crates/orewyn/tests/it/storage/anvil_terrain_parity.rs` ([ADR 0123](../../../../docs/adr/0123-terrain-fill-and-chunk-biomes-follow-26-4-1.md)). `biome::ChunkBiomes` is vanilla's `CachedChunkBiomeResolver`.
- `features` (in progress, track E, [ADR 0124](../../../../docs/adr/0124-features-follow-the-26-4-1-decoration-step.md)): the 26.4.1 decoration step. The final heightmaps follow block writes and the `_WG` ones keep the terrain's heights. `Decorator` (feature sorter, decoration seed, steps), `Library` (placed and configured features read from the data), `Modifier`, `BlockPredicate`, `RuleTest`, `StateProvider`, `Region` (`WorldGenRegion` with the heightmap rules), `StateRegistry` (block states, the behaviour flags of `crates/orewyn/java/BlockReport.java` and the new block entities of `crates/orewyn/java/BlockEntityReport.java`, which `Region` creates on a write and features fill) and `FeatureWorld` (terrain and decoration of an area). Feature types so far: `ore`, `scattered_ore`, `simple_block`, `block_pile`, `random_selector`, `simple_random_selector`, `random_boolean_selector`, `sequence`, `overlay`, `disk`, `block_column`, `block_blob`, `spring_feature`, `lake`, `vegetation_patch`, `waterlogged_vegetation_patch`, `multiface_growth`, `vines`, `weighted_random_selector`, `bamboo`, `blue_ice`, `underwater_magma`, `huge_brown_mushroom`, `huge_red_mushroom`, `geode`, `monster_room`, `root_system`, `freeze_top_layer`, `spike`, `iceberg`, `speleothem`, `speleothem_cluster`, `large_speleothem`, `coral_tree`, `coral_claw`, `no_op`, `crevasse`, `fossil`, `sculk_patch`, `template` (`features::template` loads the structure templates and places them for features and structure pieces alike, with mirror, rotation, processors, waterlogging and loot seeds, [ADR 0331](../../../../docs/adr/0331-one-template-placement-for-features-and-structures.md); `features::jigsaw` is the jigsaw piece and `features::template_piece` the coded piece that is one template, [ADR 0430](../../../../docs/adr/0430-template-pieces-and-their-shape-updates.md)). A type that is not ported places nothing; `Library::unsupported` lists the ones the data reached. `random::WorldgenRandom` is the decoration random source: Xoroshiro bits read through the legacy `nextInt`, `nextFloat` and `nextDouble`. The parity check is `crates/orewyn/tests/it/storage/anvil_features_parity.rs`.
- `end` (milestone 0.1.2): `spikes(seed)`, the ten obsidian spikes of the central island as `EndSpikeFeature` computes them (position, radius, height, whether caged), shared with the dragon fight of a later milestone. The `end_spike` and `end_platform` feature types place their blocks; each spike gets its end crystal. `reference/EndSpikeReference.java` prints `end_spike.txt`: the spikes of three seeds, and a hash of the blocks of each spike and of the platform.
- `provider`: `VanillaGenerator`, the native `orewyn:world-gen/api` provider of one stem (`VanillaOverworld` is its overworld), which `orewyn` links as `vanilla:overworld`, `vanilla:nether` and `vanilla:end` ([ADR 0125](../../../../docs/adr/0125-the-vanilla-overworld-provider.md)): one step to `features` (terrain, then what the decorations of the 3 by 3 chunks around it changed, each decoration run once with `FeatureWorld::record` in a fixed colour order, so a chunk does not depend on what was generated before it, [ADR 0370](../../../../docs/adr/0370-served-chunks-are-decorated-once-in-a-colour-order.md)), the block biomes, the six heightmaps and the world spawn, with one `FeatureWorld` for each worker thread, and the undecorated chunks and the decorations shared between them. `terrain::TerrainGenerator::generate_with_biomes` and `spawn_search` serve it. It writes the chunk a chunk section at a time: `ChunkBiomes::fill_section` gives the block biomes of a section by groups of blocks that share their noise biomes, and `tests/provider_cost.rs` gates what the provider allocates above the terrain ([ADR 0240](../../../../docs/adr/0240-the-provider-writes-a-chunk-section-at-a-time.md)). The generators share what depends only on the data files: the biome source (`BiomeSource::shared`), the JSON of each file (`WorldgenData`) and the feature library, each read once for the process ([ADR 0266](../../../../docs/adr/0266-tables-are-shared-and-chunks-are-packed.md)).
- `structure` (milestone 0.1.5, in progress, [ADR 0167](../../../../docs/adr/0167-structure-starts-and-templates.md)): `Catalog` (structure sets, structures, biome tags), placements (random spread, concentric rings, exclusion zones, frequency reducers), `WorldStructures` (starts, references and the `nearest` lookup of one seed), the jigsaw assembly, the strongholds, mineshafts and Nether fortresses with their blocks, the piece interface (`piece`), the base of coded pieces (`coded`), the ocean structures (`monument`, `ocean`, `buried_treasure`, [ADR 0440](../../../../docs/adr/0440-the-ocean-structures.md); their template pieces are in `features::ocean`), the layouts of woodland mansions (`mansion`) and end cities (`end_city`), the desert pyramid, jungle temple and swamp hut (`scattered`), the starts of igloos and ruined portals (whose pieces are templates in `features::template_piece`), the order in which decoration places starts ([ADR 0330](../../../../docs/adr/0330-one-piece-interface-for-all-structures.md)), `Beardifier` (terrain adaptation) and `chunk_structures` (what a chunk saves). `reference/StructureReference.java` prints `structure.txt`: ring positions, placement chunks, 2,400 start attempts and the pieces of jigsaw starts of three seeds. All match. `OREWYN_STRUCTURES_ALL=1` checks every line; the default run samples. Its second output, `structure_dims.txt`, holds the starts of the Nether and the End of the same seeds with their generation points; every run checks all of them, and all match ([ADR 0350](../../../../docs/adr/0350-structure-starts-in-the-nether-and-the-end.md)). A search asks `starts_with` instead of building starts, and `terrain::BiomeProbe` with `biome::BiomeFilter` rules a column out by its climate before any terrain height ([ADR 0215](../../../../docs/adr/0215-a-structure-search-asks-for-a-start-point.md)); `reference/locate.txt` holds 340 `/locate` answers of the vanilla server, and all match.
- `volume`: `Volume`, the grid of sample points of the batch path.
- `carver`: `Carver` (cave and canyon, read from `worldgen/carver`), `CarvingMask`, `generate_carving_mask` (the carvers of the 17 by 17 chunks around a chunk, as `generateCarvingMask` does) and the value providers they use ([ADR 0120](../../../../docs/adr/0120-carvers-write-a-mask-before-the-terrain-fills.md)). The cave, extra underground cave, canyon and Nether cave carvers match the server for three seeds and six chunks each.
- `spawn`: `parse_spawn_targets` and `find_spawn_position` (`NoiseSpawnFinder`: the climate search for the origin chunk; matches the server for seven seeds), and the part of `setInitialSpawn` that reads chunks: `spiral_chunk_offsets`, `spawn_pos_in_chunk` and `level_respawn_pos` over a `SpawnColumns` trait (heightmaps and blocks), which the kernel implements over generated chunks ([ADR 0121](../../../../docs/adr/0121-the-world-spawn-search.md)).
- `terrain::surface`: `MaterialSystem` (surface depth, secondary surface noise, the clay bands of the badlands) and `SurfaceExtensions` (eroded badlands pillars on a `NoiseColumn`, frozen ocean icebergs on a `BlockColumn`); both match the server (80 positions, 600 badlands columns, 1,200 iceberg columns).
- `terrain::material`: `Loader` (reads `worldgen/material_rule` and `material_condition`), the conditions in `conditions/`, `BandlandsRule`, `SurfaceEnv` and the context accessors (surface depth, biome, preliminary surface); the overworld tree without ore veins matches the server on 2,048 columns ([ADR 0122](../../../../docs/adr/0122-surface-rules-are-data-and-read-the-world-through-an-environment.md)). `biome::BiomeTemperature` and `noise::SimplexNoise` back the `temperature` condition and the iceberg melt.
- `math`: `strict_sin` and `strict_cos` (fdlibm, for arguments below 12), `sin` and `cos` (the `Mth` tables, built with a port of fdlibm's `sin`), `floor`, `lerp`, `lerp2`, `lerp3`, `smoothstep`, `pow2` and `log`, a port of fdlibm's `__ieee754_log`, which is what `StrictMath.log` runs. The crate-private `math::java` holds Java's number conversions (`l2i`, `d2i`, `i2f` and the rest) and the conversions between `int` and `usize`; the generator has no cast lint exception, so it converts through these, `From` and `cast_signed`/`cast_unsigned`.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::kernel`, Wasmtime.

Tests compare with values recorded from the vanilla server's classes. `reference/*.java` are the programs that print them. Run one from the repository root, after `cargo xtask extract-data`, with Java 25:

```sh
CP=".cache/versions/<version>/server-<version>.jar:$(find .cache/libraries -name '*.jar' | tr '\n' ':')"
javac -cp "$CP" -d /tmp/ref crates/orewyn/reference/vanilla/RandomReference.java
java -cp "/tmp/ref:$CP" RandomReference > crates/orewyn/reference/vanilla/random.txt
```

`JavaBench.java` measures vanilla's cost for a chunk ([performance](../../../../docs/design/performance.md)). `BiomeReference.java` prints `biome.txt`. `MaterialReference.java` prints `material.txt`: the overworld rules over synthetic columns. `SurfaceReference.java` prints `surface.txt`: surface depth, clay bands and the surface extensions. `SpawnReference.java` prints `spawn.txt`: the block X and Z that `NoiseSpawnFinder` finds for seven seeds. `CarverReference.java` prints `carver.txt`: a hash of what each carver removes from a chunk, and the hashes of the sine and cosine tables. `DensityReference.java` prints `climate.txt`, the router's climate functions at fixed points. `NoiseReference.java` prints `noise.txt` the same way, and `TerrainReference.java` prints `terrain.txt` (`final_density` and `chunk_surface_level`, points and volumes), and `MathReference.java` prints `math-log.txt`; they need the server's bootstrap, which the program starts itself.

`CarvedFeatureReference.java` prints `carved_feature.txt`: the `crevasse`, `template`, `fossil`, `sculk_patch`, coral and cave vegetation features in synthetic worlds, compared by a hash of the blocks and the next number of the random source. The templates come from `data/minecraft/structure`, which `extract-data` converts to JSON ([ADR 0211](../../../../docs/adr/0211-structure-templates-are-extracted-as-json.md)).

`HashSetReference.java` prints `hash_set.txt`, the order in which the JDK's `HashSet` yields positions, tree buckets included: the vegetation patches draw random numbers in that order.

`ChorusIslandReference.java` prints `chorus_island.txt`: the `chorus_plant`, `end_island` and `end_gateway` features (also feature types in `features` now) on a synthetic level, compared block for block, random call for random call. The check compares blocks; `anvil_block_entity_parity.rs` of `orewyn::storage` compares the block entities.

Known gap: gaussians use fdlibm `log`, while vanilla calls `Math.log` (an Intel libm routine on x86-64), so a gaussian can differ in its last bit. No terrain step draws one.

## `light`

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR 0112](../../../../docs/adr/0112-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `orewyn::model::lighting::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall. `update(chunks, changed)` gives the light sections that block changes make different.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` row by row (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`: the pieces that `LightProps` is built from.

How it works: the chunk and its neighbours become bit masks, one bit for each block and one `u64` for each row (3 by 3 chunks, from one chunk section below the dimension to one above the highest block that is not air, a wall around). Sky light is 15 in every column down to its lowest source, found a row of columns at a time; block light starts at each emitter. In a dimension without sky light (`Dimension::sky_light` false) the sky layer is zero everywhere, which counts as lit. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. Cells with cost 1 and no face shape spread 64 at a time; the rest go one at a time. The result is the same as vanilla's queue because every step loses at least one level ([ADR 0260](../../../../docs/adr/0260-light-spreads-on-bit-masks.md)).

Only what can change the light of the middle chunk is computed ([ADR 0261](../../../../docs/adr/0261-light-spreads-only-where-it-can-matter.md)): the masks of a layer of chunk sections are written when light first needs them, light spreads in the band of heights that it can reach, and a cell too far from the middle chunk for its level to arrive there stays dark. A thread keeps its row arrays from one chunk to the next.

Tests (`--test light`): `oracle` compares with the vanilla engine, `differential` and `terrain` compare with a second engine that works one cell at a time (`tests/light/reference/`), on random worlds and on worlds shaped like terrain, and `rules` states each rule, and `updates` holds `update` to the light of a new lighting. Cost: `cargo test --release -p orewyn --test it chunk_cost::light_cost -- --ignored --nocapture` lights three terrains of seed 1; with `OREWYN_CHUNK_DUMP=<directory>` it writes them for `reference/LightBench.java`, which lights the same chunks with the vanilla engine ([performance design](../../../../docs/design/performance.md)).

A block change does not light a chunk again: `update` takes the light away that may have come through the changed cell and spreads the light around it again, with vanilla's decrease and increase queues, and returns the light sections that differ ([ADR 0550](../../../../docs/adr/0550-block-changes-update-light-with-queues.md)). Its cost follows the light that changes.

Not here: the pool jobs that run it, and when a chunk is lit as a whole in place of an update (the kernel). `changes_light` says whether two states differ in a light property.

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo test -p orewyn --test light` compares the engine with the vanilla engine on the oracle worlds, and does nothing but say so when the data is missing.

Must not depend on: any orewyn crate but `orewyn_shared::world`.

## `blocks`

Purpose: `vanilla:blocks`, the block behaviour of vanilla: placement states, shape updates, support rules, hardness. Native ([ADR 0208](../../../../docs/adr/0208-the-block-behaviour-contract.md)).

Public API:

- `VanillaBlocks::load(vanilla_dir)`: reads `data/vanilla/<version>`; implements `orewyn_shared::world::behaviour::BlockBehaviour`.
- `VanillaBlocks::family_of(block)`: the family that `src/blocks/coverage.txt` names.
- `Data`, `LoadError`.

Adding a family: implement `family::Family` in a module under `src/blocks/families/`, add its Java class to `families::TABLE`, and update the rows of `src/blocks/coverage.txt`.

Blocks that fall (`families/falling.rs`) fall, land, turn into concrete and crack as in vanilla. A block that breaks on landing drops nothing yet, and scaffolding is not extended by placing against it.

Known differences from vanilla: walls treat every sturdy face as full cover; rails do not turn into corners; a chest does not join a second chest; only full cubes are refused where a player stands.

Data: `cargo xtask extract-data` writes `reports/behaviour.json`.

Must not depend on: the kernel, the edge or the host.

## `physics`

`vanilla:physics`, the first provider of `orewyn:physics/api` ([ADR 0198](../../../../docs/adr/0198-collision-shapes-and-vanilla-physics.md)). It moves any box through the collision shapes of vanilla: it stops at blocks and steps up as the game does. `Physics::tick` moves a player by one tick under its keys, with fluids, climbing, the blocks that change movement, elytra and creative flight ([ADR 0540](../../../../docs/adr/0540-player-movement-in-vanilla-physics.md)); `crates/orewyn/tests/it/movement_physics.rs` holds it to the recorded courses.

The shapes, and the friction, speed, jump and bounce of the blocks, are read from `reports/collision.json`, which `cargo xtask extract-data` writes.

### Block cases

`tests/blocks/cases/` holds what a creative player does with blocks, and `tests/blocks/recordings/` what the vanilla
server did ([ADR 0520](../../../../docs/adr/0520-block-cases-are-recorded-from-vanilla.md)). The runner is in
`orewyn`, so each case goes through a real instance:

```sh
cargo nextest run -p orewyn block_cases
```

A case is one JSON file. Positions are relative: the layer `y = -1` is stone and the player stands at
`(0.5, 0, -3.5)`, so what it clicks or breaks must be within reach of there.

```json
{
  "blocks": [{"at": [3, 0, 0], "state": "minecraft:stone"}],
  "steps": [
    {"do": "use", "item": "minecraft:oak_stairs", "against": [0, -1, 0], "face": "up", "yaw": 0, "pitch": 30},
    {"do": "break", "at": [0, 0, 0]},
    {"do": "step", "ticks": 5},
    {"do": "random", "at": [3, 0, 0], "times": 200}
  ]
}
```

`air` uses an item in the air, as a bucket is used. `use` without an `item` is a click with the empty hand; `cursor` and `sneak` are optional. `"ignore": ["age"]` leaves
out a property that vanilla draws at random, which the recorder writes as its default. After adding or changing a case, record it:

```sh
cargo xtask behaviour-record --accept-eula
```

## `redstone`

The parity redstone engine of `vanilla:redstone`: dust, torches, repeaters, comparators, levers,
buttons, pressure plates, lamps, doors, trapdoors, fence gates and TNT, with vanilla's update
order and tick timing. It depends on `orewyn_shared::world` only. Design:
[redstone](../../../../docs/design/redstone.md).

### API

| Item | Use |
|---|---|
| `Redstone` | The engine of one block registry. Immutable; one method for each block hook of vanilla |
| `Host` | What the world must provide: states, `setBlock`, updates, scheduled ticks, a few facts about blocks and entities |
| `signal` methods of `Redstone` | `signal`, `direct_signal`, `best_neighbor_signal`, `has_neighbor_signal`, `has_quasi_signal` |
| `TorchToggles` | The torch history of a world or region, for burnout |

### Tests

`cargo test -p orewyn --test redstone` runs each circuit of `tests/redstone/cases/` in an in-memory world and
compares it, tick by tick, with `tests/redstone/recordings/`, which holds what the vanilla server did.
It needs `cargo xtask extract-data` once.

To add or change a circuit, edit the case and record it again:

```sh
cargo xtask behaviour-record --accept-eula
```

`cargo bench -p orewyn --bench redstone` measures long lines and many clocks.

## `loot`

Purpose: the vanilla loot table engine of milestone 0.5.0 ([loot](../../../../docs/design/loot.md)): it reads the loot tables of `data/vanilla/<version>/` and produces the stacks the Java server produces for the same seed.

Public API:

- `LootTables::load(vanilla_dir)`: every table, with the predicates, tags, items, enchantments and smelting recipes they name. Anything the engine does not implement is a `LootError` that names it.
- `Roller`: `roll(table, &context, &mut random, &mut out)`. Keep one roller to reuse its buffers.
- `LootContext`, `Entity`, `BlockState`, `LootWorld`: what the caller knows about the cause of the loot, as borrowed data.
- `LootRandom`, `RandomSequences`: the random source. Pass `LegacyRandom::new(seed)` for a loot seed other than 0, else `sequences.get(table.random_sequence())`.
- `fill(stacks, free_slots, random)`: where vanilla puts the stacks in a container.
- `Book`: the tables with the edits of plugins, as `orewyn_shared::world::loot::LootBook` ([ADR 0681](../../../../docs/adr/0681-plugins-edit-loot-tables-through-keyed-edits.md)).
- `LootTables::put` and `remove`: change one table after the load.
- `ItemStack`, `Components`, `Id`: the neutral result ([ADR 0170](../../../../docs/adr/0170-the-loot-crate-and-its-item-stack.md)).

Data: `cargo xtask extract-data` writes `data/minecraft/loot_table/`, `predicate/`, `recipe/` and `reports/items/`. A checkout with older data must run it again. Without the loot tables the tests say so and pass.

Must not depend on: the protocol, the edge, the kernel, the plugin crates or Wasmtime (`cargo xtask check` enforces it).

### The Java reference

`reference/loot.txt` holds what the vanilla server's own classes drop for every table with fixed seeds, for named sequences and for chest filling ([ADR 0174](../../../../docs/adr/0174-loot-reference-results-without-a-server.md)). Java 25, server 26.4.1. To record it again, with `CP` set to the server jar and the jars under `.cache/libraries/`:

```sh
javac -d /tmp/loot -cp "$CP" crates/orewyn/reference/vanilla/LootReference.java
java -cp "/tmp/loot:$CP" LootReference | grep -v '^\[' > crates/orewyn/reference/vanilla/loot.txt
```

`LootReference bench` times the tables of `benches/roll.rs` in Java.

The reference has no entity, world or origin, so `tests/context.rs` and `tests/world.rs` check those conditions against the behaviour read from the classes.

### Benchmark

`cargo bench -p orewyn --bench roll` rolls four tables. Measured on 2026-12-22 on a 4-core machine that other builds were using (both sides under the same load, so treat the ratios as rough):

| Table | orewyn::vanilla::loot | Java 26.4.1, warm | Ratio |
|---|---|---|---|
| `blocks/oak_leaves` | 65 ns | 101 ns | 1.5 |
| `entities/zombie` | 77 ns | 142 ns | 1.9 |
| `chests/simple_dungeon` | 0.78 µs | 1.7 µs | 2.2 |
| `chests/end_city_treasure` | 2.5 µs | 4.6 µs | 1.8 |

The target of twice Java is met only by one of the four. A roll allocates only for stacks with components and for the enchanting functions.

### What comes next

Not built yet; each waits for a milestone that is not finished:

- Entity drops (0.3.x mobs), and moving the fixed drop, barter and trade lists to tables.
- Fishing (0.3.0), with `in_open_water` and luck.
- Saving the random sequences in the world.
- A `loot` scenario in `bench/`.
- Conditions and functions that no vanilla 26.4.1 table uses (time and weather checks, lore, attributes and so on) are load errors; datapacks are out of scope.
- The number providers that `orewyn::vanilla::worldgen::features` also reads are not shared yet: that module is being rewritten.

## `rules`

Purpose: the vanilla rules that hold for a whole world: game rules, the weather cycle, sleeping and the world border ([design](../../../../docs/design/world-rules.md), [ADR 0185](../../../../docs/adr/0185-the-world-rules-crate.md)). Plain state and pure decisions: no I/O, no threads, no packets, no plugin host, and no allocation.

Public API:

- `game_rules`: `GameRule` (every rule of 26.4.1: ID, category, type, default, bounds), the typed keys such as `KEEP_INVENTORY` and `RANDOM_TICK_SPEED`, and `GameRules`, the values of a world. `set` returns a `RuleChange`, the change event.
- `weather`: `Weather` (the saved timers), `WeatherLevels` and `tick` (the fading levels and what players are told), `precipitation`, `is_raining_at`, `freezes`, `snow_layers`, `is_precipitation_tick` and `BlockRandom`.
- `sleep`: `Sleepers` (counted by region, added up for the world) and `NightSkip`.
- `border`: `Border` (size, centre, change over ticks, warning values, damage), `Bounds` (containment) and `BorderSettings` (what is saved).

`orewyn::storage::anvil` saves and loads `GameRules`, `Weather` and `Border`.

Randomness comes from an `orewyn::vanilla::worldgen::random::RandomSource` that the caller seeds. The temperature of a biome is `orewyn::vanilla::worldgen::biome::BiomeTemperature`.

Not here: the day cycle and the `time` command (0.2.4), commands, and applying any decision to blocks, entities or players.

Tests: unit tests for each rule, and `tests/vanilla_reference.rs`, which compares the game rule table, the sleeper count and a border trace with what the vanilla classes said. `crates/orewyn/java/WorldRulesOracle.java` records `tests/rules/data/`; its header has the command ([ADR 0133](../../../../docs/adr/0133-recorded-vanilla-results-as-test-data.md)).

Depends on `orewyn::vanilla::worldgen` only. Must not depend on the protocol, the kernel or the host.

## `progress`

Purpose: advancements. The catalogue of advancements, one player's progress, the triggers that grant criteria, and vanilla's advancement file of a player. It has no threads and no clock, and it knows no Java packet types.

Public API:

- `Catalogue` (`load` an extraction, or `from_json`), `Advancement`, `AdvIdx`, and `catalogue::{Criterion, CritIdx, Display, Frame, Rewards}`.
- `Progress`: `handle` a `TriggerEvent`, `grant`, `revoke`, `grant_all`, `revoke_all`, `take_update`, `from_json`, `to_json`.
- `Trigger` (one for each vanilla trigger type), `TriggerEvent`, `Fact`.
- `predicate`: the compiled conditions, `Verdict` and the `External` seam for loot conditions.
- `Id`, `Tags`, `Timestamp`, `DATA_VERSION`, `Error`.

```rust,ignore
let catalogue = Catalogue::load(Path::new("data/vanilla/26.4.1"))?;
let mut player = Progress::new(&catalogue);
let event = TriggerEvent::new(Trigger::ChangedDimension)
    .with("to", Fact::Id(Id::parse("the_nether")?));
let outcome = player.handle(&catalogue, &event, now, &NoExternal);
for done in outcome.completed {
    // apply catalogue.advancement(done).rewards
}
let changes = player.take_update(&catalogue);
```

A new trigger is a file in `src/trigger/types/` and a line in the table of `src/trigger/mod.rs`.

Tests need the vanilla data (`cargo xtask extract-data`) and skip without it. `cargo bench -p orewyn --bench dispatch` measures trigger dispatch.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::kernel`, `orewyn::plugin::host`, Wasmtime, or any other orewyn crate.

Design: [advancements and statistics](../../../../docs/design/progress.md). Decisions: [ADR 0180](../../../../docs/adr/0180-the-orewyn-progress-crate.md) to [0184](../../../../docs/adr/0184-siblings-are-laid-out-in-identifier-order.md).
