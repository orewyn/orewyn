<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::vanilla

Purpose: the first-party vanilla providers, which make an orewyn world behave like a Java Edition world. One module for each provider or engine ([ADR-0312](../../docs/adr/ADR-0312-four-crates.md)):

| Module | What it is |
|---|---|
| `worldgen` | `vanilla:overworld`, `vanilla:nether` and `vanilla:end`: Java-exact random sources, noise, density functions, biomes, surface, carvers, features |
| `light` | `vanilla:lighting`: initial sky and block light |
| `blocks` | `vanilla:blocks`: placement states, shape updates, support rules |
| `physics` | `vanilla:physics`: collision of a box with block shapes, and the movement of a player |
| `spawning` | `vanilla:spawning`: the natural spawn cycle and despawning ([ADR-0275](../../../../docs/adr/ADR-0275-the-spawn-cycle.md)) |
| `mobs` | `vanilla:mobs`: the vanilla mobs that act, on shared behaviours ([AI design](../../../../docs/design/ai.md#vanilla-mobs)) |
| `redstone` | The parity redstone engine of `vanilla:redstone`, on its own `Host` trait |
| `loot` | The loot table engine |
| `rules` | World rules: game rules, weather, sleeping, the world border |
| `progress` | Advancements and statistics |

Depends on `orewyn_shared::world` only. Must not depend on the protocol, the network, the storage formats, the kernel, the plugin model or the host. A module uses no other module, except that `blocks`, `loot`, `rules` and `spawning` use `worldgen` for the Java random sources and the block state registry. `cargo xtask check` enforces both (step "layering").

Tests: unit tests next to the code, and one integration test binary for each module in `tests/<module>/`, run with `cargo test -p orewyn --test <module>`. Most need the vanilla data (`cargo xtask extract-data`). The Java programs and their recorded output are in `reference/`.

## `worldgen`

Purpose: what vanilla world data drives in a running world. The core generates no vanilla terrain ([ADR-0564](../../../../docs/adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).

- `random`: `RandomSource` and `PositionalFactory`, with `LegacyRandom`, `XoroshiroRandom` and their factories, `JavaRandom` (`java.util.Random`), `get_seed` (`Mth.getSeed`), `java_string_hash` and `seed_from_text`.
- `math`: `strict_sin` and `strict_cos` (fdlibm, for arguments below 12), `sin` and `cos` (the `Mth` tables, built with a port of fdlibm's `sin`), `floor`, `lerp`, `lerp2`, `lerp3`, `smoothstep`, `pow2` and `log`, a port of fdlibm's `__ieee754_log`, which is what `StrictMath.log` runs. The crate-private `math::java` holds Java's number conversions (`l2i`, `d2i`, `i2f` and the rest) and the conversions between `int` and `usize`; the generator has no cast lint exception, so it converts through these, `From` and `cast_signed`/`cast_unsigned`.
- `features`: the features of the vanilla data for `/place feature` and tree growth, the behaviour of block states (`State`, flags, survival) and the placement of templates and jigsaw pieces.
- `structure`: jigsaw assembly over template pools, for `/place jigsaw` and jigsaw blocks.
- `biome`: biome temperatures and the zoom from noise biomes to block biomes.
- `noise`, `data`: the noises that state providers read, and the worldgen JSON of `data/vanilla/<version>`.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::kernel`, Wasmtime.

Tests compare with values recorded from the vanilla server's classes. `reference/*.java` are the programs that print them. Run one from the repository root, after `cargo xtask extract-data`, with Java 25:

```sh
CP=".cache/versions/<version>/server-<version>.jar:$(find .cache/libraries -name '*.jar' | tr '\n' ':')"
javac -cp "$CP" -d /tmp/ref crates/orewyn/reference/vanilla/RandomReference.java
java -cp "/tmp/ref:$CP" RandomReference > crates/orewyn/reference/vanilla/random.txt
```

`CarvedFeatureReference.java` prints `carved_feature.txt`: the `crevasse`, `template`, `fossil`, `sculk_patch`, coral and cave vegetation features in synthetic worlds, compared by a hash of the blocks and the next number of the random source. The templates come from `data/minecraft/structure`, which `extract-data` converts to JSON ([ADR-0160](../../../../docs/adr/ADR-0160-structure-templates-are-extracted-as-json.md)).

`HashSetReference.java` prints `hash_set.txt`, the order in which the JDK's `HashSet` yields positions, tree buckets included: the vegetation patches draw random numbers in that order.

`ChorusIslandReference.java` prints `chorus_island.txt`: the `chorus_plant`, `end_island` and `end_gateway` features (also feature types in `features` now) on a synthetic level, compared block for block, random call for random call. The check compares blocks; `anvil_block_entity_parity.rs` of `orewyn::storage` compares the block entities.

Known gap: gaussians use fdlibm `log`, while vanilla calls `Math.log` (an Intel libm routine on x86-64), so a gaussian can differ in its last bit. No terrain step draws one.

## `light`

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR-0090](../../../../docs/adr/ADR-0090-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `orewyn::model::lighting::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall. `update(chunks, changed)` gives the light sections that block changes make different.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` row by row (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`: the pieces that `LightProps` is built from.

How it works: the chunk and its neighbours become bit masks, one bit for each block and one `u64` for each row (3 by 3 chunks, from one chunk section below the dimension to one above the highest block that is not air, a wall around). Sky light is 15 in every column down to its lowest source, found a row of columns at a time; block light starts at each emitter. In a dimension without sky light (`Dimension::sky_light` false) the sky layer is zero everywhere, which counts as lit. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. Cells with cost 1 and no face shape spread 64 at a time; the rest go one at a time. The result is the same as vanilla's queue because every step loses at least one level ([ADR-0181](../../../../docs/adr/ADR-0181-light-spreads-on-bit-masks.md)).

Only what can change the light of the middle chunk is computed ([ADR-0182](../../../../docs/adr/ADR-0182-light-spreads-only-where-it-can-matter.md)): the masks of a layer of chunk sections are written when light first needs them, light spreads in the band of heights that it can reach, and a cell too far from the middle chunk for its level to arrive there stays dark. A thread keeps its row arrays from one chunk to the next.

Tests (`--test light`): `oracle` compares with the vanilla engine, `differential` and `terrain` compare with a second engine that works one cell at a time (`tests/light/reference/`), on random worlds and on worlds shaped like terrain, and `rules` states each rule, and `updates` holds `update` to the light of a new lighting. Cost: `cargo test --release -p orewyn --test it chunk_cost::light_cost -- --ignored --nocapture` lights three terrains of seed 1; with `OREWYN_CHUNK_DUMP=<directory>` it writes them for `reference/LightBench.java`, which lights the same chunks with the vanilla engine ([performance design](../../../../docs/design/performance.md)).

A block change does not light a chunk again: `update` takes the light away that may have come through the changed cell and spreads the light around it again, with vanilla's decrease and increase queues, and returns the light sections that differ ([ADR-0215](../../../../docs/adr/ADR-0215-block-changes-update-light-with-queues.md)). Its cost follows the light that changes.

Not here: the pool jobs that run it, and when a chunk is lit as a whole in place of an update (the kernel). `changes_light` says whether two states differ in a light property.

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo test -p orewyn --test light` compares the engine with the vanilla engine on the oracle worlds, and does nothing but say so when the data is missing.

Must not depend on: any orewyn crate but `orewyn_shared::world`.

## `blocks`

Purpose: `vanilla:blocks`, the block behaviour of vanilla: placement states, shape updates, support rules, hardness. Native ([ADR-0158](../../../../docs/adr/ADR-0158-the-block-behaviour-contract.md)).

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

`vanilla:physics`, the first provider of `orewyn:physics/api` ([ADR-0149](../../../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md)). It moves any box through the collision shapes of vanilla: it stops at blocks and steps up as the game does. `Physics::tick` moves a player by one tick under its keys, with fluids, climbing, the blocks that change movement, elytra and creative flight ([ADR-0214](../../../../docs/adr/ADR-0214-player-movement-in-vanilla-physics.md)); `crates/orewyn/tests/it/movement_physics.rs` holds it to the recorded courses.

The shapes, and the friction, speed, jump and bounce of the blocks, are read from `reports/collision.json`, which `cargo xtask extract-data` writes.

### Block cases

`tests/blocks/cases/` holds what a creative player does with blocks, and `tests/blocks/recordings/` what the vanilla
server did ([ADR-0211](../../../../docs/adr/ADR-0211-block-cases-are-recorded-from-vanilla.md)). The runner is in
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

Purpose: the vanilla loot table engine of the [loot and stations milestone](../../../../docs/milestones/loot-and-stations.md) ([loot](../../../../docs/design/loot.md)): it reads the loot tables of `data/vanilla/<version>/` and produces the stacks the Java server produces for the same seed.

Public API:

- `LootTables::load(vanilla_dir)`: every table, with the predicates, tags, items, enchantments and smelting recipes they name. Anything the engine does not implement is a `LootError` that names it.
- `Roller`: `roll(table, &context, &mut random, &mut out)`. Keep one roller to reuse its buffers.
- `LootContext`, `Entity`, `BlockState`, `LootWorld`: what the caller knows about the cause of the loot, as borrowed data.
- `LootRandom`, `RandomSequences`: the random source. Pass `LegacyRandom::new(seed)` for a loot seed other than 0, else `sequences.get(table.random_sequence())`.
- `fill(stacks, free_slots, random)`: where vanilla puts the stacks in a container.
- `Book`: the tables with the edits of plugins, as `orewyn_shared::world::loot::LootBook` ([ADR-0246](../../../../docs/adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).
- `LootTables::put` and `remove`: change one table after the load.
- `ItemStack`, `Components`, `Id`: the neutral result ([ADR-0123](../../../../docs/adr/ADR-0123-the-loot-crate-and-its-item-stack.md)).

Data: `cargo xtask extract-data` writes `data/minecraft/loot_table/`, `predicate/`, `recipe/` and `reports/items/`. A checkout with older data must run it again. Without the loot tables the tests say so and pass.

Must not depend on: the protocol, the edge, the kernel, the plugin crates or Wasmtime (`cargo xtask check` enforces it).

### The Java reference

`reference/loot.txt` holds what the vanilla server's own classes drop for every table with fixed seeds, for named sequences and for chest filling ([ADR-0127](../../../../docs/adr/ADR-0127-loot-reference-results-without-a-server.md)). Java 25, server 26.4.1. To record it again, with `CP` set to the server jar and the jars under `.cache/libraries/`:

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

- Entity drops (entities and mobs milestones), and moving the fixed drop, barter and trade lists to tables.
- Fishing (entities milestone), with `in_open_water` and luck.
- Saving the random sequences in the world.
- A `loot` scenario in `bench/`.
- Conditions and functions that no vanilla 26.4.1 table uses (time and weather checks, lore, attributes and so on) are load errors; datapacks are out of scope.
- The number providers that `orewyn::vanilla::worldgen::features` also reads are not shared yet: that module is being rewritten.

## `rules`

Purpose: the vanilla rules that hold for a whole world: game rules, the weather cycle, sleeping and the world border ([design](../../../../docs/design/world-rules.md), [ADR-0137](../../../../docs/adr/ADR-0137-the-world-rules-crate.md)). Plain state and pure decisions: no I/O, no threads, no packets, no plugin host, and no allocation.

Public API:

- `game_rules`: `GameRule` (every rule of 26.4.1: ID, category, type, default, bounds), the typed keys such as `KEEP_INVENTORY` and `RANDOM_TICK_SPEED`, and `GameRules`, the values of a world. `set` returns a `RuleChange`, the change event.
- `weather`: `Weather` (the saved timers), `WeatherLevels` and `tick` (the fading levels and what players are told), `precipitation`, `is_raining_at`, `freezes`, `snow_layers`, `is_precipitation_tick` and `BlockRandom`.
- `sleep`: `Sleepers` (counted by region, added up for the world) and `NightSkip`.
- `border`: `Border` (size, centre, change over ticks, warning values, damage), `Bounds` (containment) and `BorderSettings` (what is saved).

`orewyn::storage::anvil` saves and loads `GameRules`, `Weather` and `Border`.

Randomness comes from an `orewyn::vanilla::worldgen::random::RandomSource` that the caller seeds. The temperature of a biome is `orewyn::vanilla::worldgen::biome::BiomeTemperature`.

Not here: the day cycle and the `time` command (chat and commands milestone), commands, and applying any decision to blocks, entities or players.

Tests: unit tests for each rule, and `tests/vanilla_reference.rs`, which compares the game rule table, the sleeper count and a border trace with what the vanilla classes said. `crates/orewyn/java/WorldRulesOracle.java` records `tests/rules/data/`; its header has the command ([ADR-0104](../../../../docs/adr/ADR-0104-recorded-vanilla-results-as-test-data.md)).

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

Design: [advancements and statistics](../../../../docs/design/progress.md). Decisions: [ADR-0132](../../../../docs/adr/ADR-0132-the-orewyn-progress-crate.md) to [ADR-0136](../../../../docs/adr/ADR-0136-siblings-are-laid-out-in-identifier-order.md).
