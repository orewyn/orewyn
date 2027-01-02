<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-behaviour

Purpose: the behaviours of the vanilla game that stay in the core ([what the core is](../../docs/design/core.md)). `orewyn::vanilla` re-exports each module, so `orewyn::vanilla::light` stays.

| Module | What it is |
|---|---|
| `worldgen` | What vanilla world data drives in a running world: Java-exact random sources, noise, features, jigsaw structures, biome temperature and zoom |
| `light` | `vanilla:lighting`: initial sky and block light, and its updates |
| `physics` | `vanilla:physics`: collision of a box with block shapes, and the movement of a player |
| `loot` | The loot table engine |
| `rules` | World rules: game rules, weather, sleeping, the world border |
| `progress` | Advancements and statistics |
| `reports` | The tables of `reports/behaviour.json` that the block rules and the items read, as plain data |

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-shared` and `orewyn-model`. A module uses no other module, except that `loot` and `rules` use `worldgen`.

Tests: unit tests next to the code, and the integration tests that need only this crate in `tests/it/`. Most need the vanilla data (`cargo xtask extract-data`).

## `worldgen`

Purpose: what vanilla world data drives in a running world. The core generates no vanilla terrain ([ADR-0564](../../docs/adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).

- `random`: the crate [`orewyn-random`](../orewyn-random/README.md), re-exported: the Java random sources, the position seed and the seed text rule.
- `math`: `strict_sin` and `strict_cos` (fdlibm, for arguments below 12), `sin` and `cos` (the `Mth` tables, built with fdlibm's `sin`), `floor`, `lerp`, `lerp2`, `lerp3`, `smoothstep`, `pow2` and `log` (from `orewyn-random`). The crate-private `math::java` holds Java's number conversions (`l2i`, `d2i`, `i2f` and the rest, some from `orewyn-random`) and the conversions between `int` and `usize`; the generator has no cast lint exception, so it converts through these, `From` and `cast_signed`/`cast_unsigned`.
- `features`: the features of the vanilla data for `/place feature` and tree growth, the behaviour of block states (`State`, flags, survival) and the placement of templates and jigsaw pieces. `features::shared_registry` shares one `StateRegistry` of a data directory, so that an instance can take it from its prepared data file.
- `structure`: jigsaw assembly over template pools, for `/place jigsaw` and jigsaw blocks.
- `biome`: biome temperatures and the zoom from noise biomes to block biomes.
- `noise`, `data`: the noises that state providers read, and the worldgen JSON of `data/vanilla/<version>`.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::kernel`, Wasmtime.

## `light`

Purpose: `vanilla:lighting`, the initial sky and block light of a chunk with the rules of the vanilla light engine ([ADR-0090](../../docs/adr/ADR-0090-the-vanilla-light-engine-and-its-oracle.md)). Native, Tier 1.

Public API:

- `VanillaLighting`: implements `orewyn::model::lighting::Lighting`. `light_chunk(chunk, neighbours)` gives the `ChunkLight` of a chunk from itself and its eight neighbours; a neighbour that is missing counts as a wall. `update(chunks, changed)` gives the light sections that block changes make different.
- `LightProps`: the light properties of every block state (emission, dampening, face shapes, air), read from `reports/light.json` row by row (`LightProps::from_report`) or built from a list (`LightProps::from_states`, for tests).
- `StateLight`, `Mask`: the pieces that `LightProps` is built from.

How it works: the chunk and its neighbours become bit masks, one bit for each block and one `u64` for each row (3 by 3 chunks, from one chunk section below the dimension to one above the highest block that is not air, a wall around). Sky light is 15 in every column down to its lowest source, found a row of columns at a time; block light starts at each emitter. In a dimension without sky light (`Dimension::sky_light` false) the sky layer is zero everywhere, which counts as lit. Each level, from 15 down to 2, passes `level - max(1, dampening)` to the six neighbours, unless the facing face shapes close the gap. Cells with cost 1 and no face shape spread 64 at a time; the rest go one at a time. The result is the same as vanilla's queue because every step loses at least one level ([ADR-0181](../../docs/adr/ADR-0181-light-spreads-on-bit-masks.md)).

Only what can change the light of the middle chunk is computed ([ADR-0182](../../docs/adr/ADR-0182-light-spreads-only-where-it-can-matter.md)): the masks of a layer of chunk sections are written when light first needs them, light spreads in the band of heights that it can reach, and a cell too far from the middle chunk for its level to arrive there stays dark. A thread keeps its row arrays from one chunk to the next. Chunks are lit one at a time, not in a grid for a whole wave ([ADR-3695](../../docs/adr/ADR-3695-a-wave-of-chunks-is-still-lit-one-chunk-at-a-time.md)).

Tests (`tests/it/light/`): `oracle` compares with the vanilla engine, `differential` and `terrain` compare with a second engine that works one cell at a time (`tests/it/light/reference/`), on random worlds and on worlds shaped like terrain, and `rules` states each rule, and `updates` holds `update` to the light of a new lighting.

A block change does not light a chunk again: `update` takes the light away that may have come through the changed cell and spreads the light around it again, with vanilla's decrease and increase queues, and returns the light sections that differ ([ADR-0215](../../docs/adr/ADR-0215-block-changes-update-light-with-queues.md)). Its cost follows the light that changes.

Not here: the pool jobs that run it, and when a chunk is lit as a whole in place of an update (the kernel). `changes_light` says whether two states differ in a light property.

Data: `cargo xtask extract-data` writes `reports/light.json` and `light-oracle/` under `data/vanilla/<version>/`. `cargo nextest run -p orewyn-behaviour --test it light::` compares the engine with the vanilla engine on the oracle worlds of the overworld, the Nether and the End, and does nothing but say so when the data is missing.

Depends on `orewyn_shared::world` and `orewyn_model::model::lighting`.

## `physics`

`vanilla:physics`, the first provider of `orewyn:physics/api` ([ADR-0149](../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md)). It moves any box through the collision shapes of vanilla: it stops at blocks and steps up as the game does. `Physics::tick` moves a player by one tick under its keys, with fluids, climbing, the blocks that change movement, elytra and creative flight ([ADR-0214](../../docs/adr/ADR-0214-player-movement-in-vanilla-physics.md)); `crates/orewyn/tests/it/movement_physics.rs` holds it to the recorded courses.

The shapes, and the friction, speed, jump and bounce of the blocks, are read from `reports/collision.json`, which `cargo xtask extract-data` writes.

## `loot`

Purpose: the vanilla loot table engine of the [loot and stations milestone](../../docs/milestones/loot-and-stations.md) ([loot](../../docs/design/loot.md)): it reads the loot tables of `data/vanilla/<version>/` and produces the stacks the Java server produces for the same seed.

Public API:

- `LootFiles::read(vanilla_dir)`: what the tables are made from, before tags and data packs. It is serialisable, so a caller may keep it and give it to `Book::with_files` or `LootTables::from_files`.
- `LootTables::load(vanilla_dir)`: every table, with the predicates, tags, items, enchantments and smelting recipes they name. Anything the engine does not implement is a `LootError` that names it.
- `Roller`: `roll(table, &context, &mut random, &mut out)`. Keep one roller to reuse its buffers.
- `LootContext`, `Entity`, `BlockState`, `LootWorld`: what the caller knows about the cause of the loot, as borrowed data.
- `LootRandom`, `RandomSequences`: the random source. Pass `LegacyRandom::new(seed)` for a loot seed other than 0, else `sequences.get(table.random_sequence())`.
- `fill(stacks, free_slots, random)`: where vanilla puts the stacks in a container.
- `Book`: the tables with the edits of plugins, as `orewyn_shared::world::loot::LootBook` ([ADR-0246](../../docs/adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).
- `LootTables::put` and `remove`: change one table after the load.
- `Items`: what loot knows of each item. `Items::load(vanilla_dir)` is public for the test of its memory budget ([ADR-2687](../../docs/adr/ADR-2687-loot-keeps-item-defaults-as-text.md)).
- `ItemStack`, `Components`, `Id`: the neutral result ([ADR-0123](../../docs/adr/ADR-0123-the-loot-crate-and-its-item-stack.md)).

Data: `cargo xtask extract-data` writes `data/minecraft/loot_table/`, `predicate/`, `recipe/` and `reports/items/`. A checkout with older data must run it again. Without the loot tables the tests say so and pass.

Must not depend on: the protocol, the edge, the kernel, the plugin crates or Wasmtime (`cargo xtask check` enforces it).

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
- Conditions and functions that no vanilla 26.4.1 table uses (time and weather checks, lore, attributes and so on) are load errors; datapacks are out of scope.
- The number providers that `orewyn::vanilla::worldgen::features` also reads are not shared yet: that module is being rewritten.

## `rules`

Purpose: the vanilla rules that hold for a whole world: game rules, weather, sleeping and the world border ([design](../../docs/design/world-rules.md), [ADR-0137](../../docs/adr/ADR-0137-the-world-rules-crate.md)). Plain state and pure decisions: no I/O, no threads, no packets, no plugin host, and no allocation.

Public API:

- `game_rules`: `GameRule` (every rule of 26.4.1: ID, category, type, default, bounds), the typed keys such as `KEEP_INVENTORY` and `RANDOM_TICK_SPEED`, and `GameRules`, the values of a world. `set` returns a `RuleChange`, the change event.
- `weather`: `Weather` (the saved timers), `WeatherLevels` and `tick` (the fading levels and what players are told), `precipitation`, `freezes` and `snow_layers`.
- `sleep`: `Sleepers` (counted by region, added up for the world) and `NightSkip`.
- `border`: `Border` (size, centre, change over ticks, warning values, damage), `Bounds` (containment) and `BorderSettings` (what is saved).

`orewyn::storage::anvil` saves and loads `GameRules`, `Weather` and `Border`.

Randomness comes from an `orewyn::vanilla::worldgen::random::RandomSource` that the caller seeds. The temperature of a biome is `orewyn::vanilla::worldgen::biome::BiomeTemperature`.

Not here: the day cycle and the `time` command (chat and commands milestone), commands, and applying any decision to blocks, entities or players.

Tests: unit tests for each rule, and `tests/it/rules/vanilla_reference.rs`, which compares the game rule table, the sleeper count and a border trace with values recorded from vanilla in `tests/vanilla/rules/data/` ([ADR-0104](../../docs/adr/ADR-0104-recorded-vanilla-results-as-test-data.md)).

Depends on `worldgen` only. Must not depend on the protocol, the kernel or the host.

## `progress`

Purpose: advancements. The catalogue of advancements, one player's progress, the triggers that grant criteria, and the advancement file of a player, as vanilla writes it. It holds no vanilla advancements: data packs and plugins give them. It has no threads and no clock, and it knows no Java packet types.

Public API:

- `Catalogue` (`from_json`), `Advancement`, `AdvIdx`, and `catalogue::{Criterion, CritIdx, Display, Frame, Rewards}`.
- `Progress`: `handle` a `TriggerEvent`, `grant`, `revoke`, `grant_all`, `revoke_all`, `take_update`, `from_json`, `to_json`.
- `Trigger` (one for each vanilla trigger type), `TriggerEvent`, `Fact`.
- `predicate`: the compiled conditions, `Verdict` and the `External` seam for loot conditions.
- `Id`, `Tags`, `Timestamp`, `DATA_VERSION`, `Error`.

```rust,ignore
let catalogue = Catalogue::from_json(files, &tags)?;
let mut player = Progress::new(&catalogue);
let event = TriggerEvent::new(Trigger::ChangedDimension)
    .with("to", Fact::Id(Id::parse("the_nether")?));
let outcome = player.handle(&catalogue, &event, now, &NoExternal);
for done in outcome.completed {
    // apply catalogue.advancement(done).rewards
}
let changes = player.take_update(&catalogue);
```

A new trigger is a line in the table of `src/progress/trigger/mod.rs`.

The tests against vanilla's registries and version need the vanilla data (`cargo xtask extract-data`) and skip without it.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::kernel`, `orewyn::plugin::host`, Wasmtime, or any other Orewyn crate.

Design: [advancements and statistics](../../docs/design/progress.md). Decisions: [ADR-0132](../../docs/adr/ADR-0132-the-orewyn-progress-crate.md) to [ADR-0136](../../docs/adr/ADR-0136-siblings-are-laid-out-in-identifier-order.md).
