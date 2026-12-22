# loam-loot

Purpose: the vanilla loot table engine of milestone 0.5.0 ([loot](../../docs/design/loot.md)): it reads the loot tables of `data/vanilla/<version>/` and produces the stacks the Java server produces for the same seed.

Public API:

- `LootTables::load(vanilla_dir)`: every table, with the predicates, tags, items, enchantments and smelting recipes they name. Anything the engine does not implement is a `LootError` that names it.
- `Roller`: `roll(table, &context, &mut random, &mut out)`. Keep one roller to reuse its buffers.
- `LootContext`, `Entity`, `BlockState`, `LootWorld`: what the caller knows about the cause of the loot, as borrowed data.
- `LootRandom`, `RandomSequences`: the random source. Pass `LegacyRandom::new(seed)` for a loot seed other than 0, else `sequences.get(table.random_sequence())`.
- `fill(stacks, free_slots, random)`: where vanilla puts the stacks in a container.
- `ItemStack`, `Components`, `Id`: the neutral result ([ADR 0170](../../docs/adr/0170-the-loot-crate-and-its-item-stack.md)).

Data: `cargo xtask extract-data` writes `data/minecraft/loot_table/`, `predicate/`, `recipe/` and `reports/items/`. A checkout with older data must run it again. Without the loot tables the tests say so and pass.

Must not depend on: the protocol, the edge, the kernel, the plugin crates or Wasmtime (`cargo xtask check` enforces it).

## The Java reference

`reference/loot.txt` holds what the vanilla server's own classes drop for every table with fixed seeds, for named sequences and for chest filling ([ADR 0174](../../docs/adr/0174-loot-reference-results-without-a-server.md)). Java 25, server 26.4.1. To record it again, with `CP` set to the server jar and the jars under `.cache/libraries/`:

```sh
javac -d /tmp/loot -cp "$CP" crates/loam-loot/reference/LootReference.java
java -cp "/tmp/loot:$CP" LootReference | grep -v '^\[' > crates/loam-loot/reference/loot.txt
```

`LootReference bench` times the tables of `benches/roll.rs` in Java.

The reference has no entity, world or origin, so `tests/context.rs` and `tests/world.rs` check those conditions against the behaviour read from the classes.

## Benchmark

`cargo bench -p loam-loot` rolls four tables. Measured on 2026-12-22 on a 4-core machine that other builds were using (both sides under the same load, so treat the ratios as rough):

| Table | loam-loot | Java 26.4.1, warm | Ratio |
|---|---|---|---|
| `blocks/oak_leaves` | 65 ns | 101 ns | 1.5 |
| `entities/zombie` | 77 ns | 142 ns | 1.9 |
| `chests/simple_dungeon` | 0.78 µs | 1.7 µs | 2.2 |
| `chests/end_city_treasure` | 2.5 µs | 4.6 µs | 1.8 |

The target of twice Java is met only by one of the four. A roll allocates only for stacks with components and for the enchanting functions.

## What comes next

Not built yet; each waits for a milestone that is not finished:

- Block drops and entity drops in the kernel (0.2.2 inventories, 0.3.x mobs), and moving the fixed drop, barter and trade lists to tables.
- Chest loot: keep `LootTable` and `LootTableSeed` of generated chests (0.1.5) and fill on first open with `fill`.
- The plugin event that adds and changes tables, with its ADR and the `loam-extension` skill.
- Fishing (0.3.0), with `in_open_water` and luck.
- Saving the random sequences in the world.
- A `loot` scenario in `bench/` once the kernel rolls tables.
- Conditions and functions that no vanilla 26.4.1 table uses (time and weather checks, lore, attributes and so on) are load errors; datapacks are out of scope.
- The number providers that `loam_vanilla_gen::features` also reads are not shared yet: that module is being rewritten.
