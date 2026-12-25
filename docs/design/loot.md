# Loot

The module `orewyn::vanilla::loot` is the vanilla loot table engine (0.5.0). It has no plugin or kernel dependency, so block drops, chests, mobs, fishing, rewards and the `loot` command can all use it.

## Data

The tables, predicates, tags, enchantments, smelting recipes and item defaults come from `data/vanilla/<version>/`, read once. Loading is strict: an unknown type of entry, condition, function or number provider, and any unused key, is an error that names it. So a new Minecraft version cannot silently change what drops.

## A roll

A roll takes a table, a context and a random source, and appends stacks to a list. It follows `LootTable.getRandomItems`:

1. Each pool tests its condition, then rolls `rolls + floor(bonus_rolls * luck)` times.
2. Each roll expands the entries (testing their conditions again) into candidates with the weight `floor(weight + quality * luck)`. One candidate is taken without a draw, several by weight.
3. A stack passes the functions of its entry, then of the composite entries, pool and table around it, one stack at a time. A nested table runs inside that flow with the same random source.
4. Stacks over their maximum size are split and empty stacks are dropped.

The order of the random draws is part of the result, so it follows vanilla exactly, including the draws that vanilla skips (a range with one value, a single candidate).

## Random sources

A loot seed other than 0 gives `LegacyRandomSource`. Without one, the table's named `random_sequence` is used: a Xoroshiro source mixed from the world seed and the ID, which continues across rolls ([ADR 0172](../adr/0172-loot-random-sources.md)).

## Context

The context is plain borrowed data: tool, block state, block entity components, entities with the facts conditions ask for, damage type, explosion radius, luck and dynamic drops, plus a trait for the world at the origin (biome, block, structure maps). A missing parameter makes its conditions false ([ADR 0173](../adr/0173-the-loot-context-is-plain-borrowed-data.md)).

## Conditions

`all_of`, `any_of`, `inverted`, named predicates, `match_block`, `match_tool`, `survives_explosion`, `killed_by_player`, `random_chance`, `random_chance_with_enchanted_bonus`, `table_bonus`, `entity_properties`, `damage_source_properties`, `location_check`. These are the conditions the vanilla tables use; predicates support the keys those tables use.

## Functions

`set_count`, `limit_count`, `apply_bonus`, `enchanted_count_increase`, `explosion_decay`, `set_damage`, `set_potion`, `set_stew_effect`, `set_ominous_bottle_amplifier`, `set_instrument`, `set_name`, `set_components`, `copy_components`, `copy_state`, `set_enchantments`, `enchant_randomly`, `enchant_with_levels`, `furnace_smelt`, `exploration_map`, `filtered`, `discard`, `sequence`.

## Results

A stack is an item ID, a count and the components that differ from the item's defaults, in the JSON form of vanilla's codecs ([ADR 0170](../adr/0170-the-loot-crate-and-its-item-stack.md)).

## Plugin edits

A plugin reacts to `orewyn:loot/load`, raised in the first tick and after each reload, and edits tables with `host:loot/tables`: it adds or replaces a table, or appends a named pool. The host keeps each plugin's edits apart, so the order in which plugins run does not matter, and a reload drops the edits of the plugins that changed ([ADR 0681](../adr/0681-plugins-edit-loot-tables-through-keyed-edits.md)). `orewyn::vanilla::loot::Book` holds the tables and the edits; the plugin host sees it as `orewyn_shared::world::loot::LootBook`.

The instance reads the tables before the first tick, so that no tick waits for them ([ADR i0891](../adr/i0891-loot-tables-are-read-before-the-first-tick.md)).

A plugin can roll one itself.

## Containers

A container block entity with `LootTable` and `LootTableSeed` is filled when a player first opens it, as vanilla's `unpackLootTable` does: the two keys go, the roll is spread over the empty slots and the chunk saves the items ([ADR i0461](../adr/i0461-a-container-rolls-its-loot-when-it-is-opened.md)). Both halves of a large chest are filled. A spectator opens no container, so fills none.

## Enchanting table

The table uses the enchantment data that the loot functions read, so it sits beside them: `EnchantingTable` in `orewyn_shared::world::enchanting` is a supertrait of the loot book, and the kernel reaches it through it ([ADR i0662](../adr/i0662-the-loot-book-answers-the-enchanting-table.md)). The offers and results follow vanilla's `EnchantmentMenu` for the seed of the player, saved as `XpSeed`, and the bookshelves around the table (`#enchantment_power_provider`, with `#enchantment_power_transmitter` between). A press costs one to three lapis lazuli and as many levels, and draws a new seed; a creative player pays no lapis lazuli. `reference/EnchantReference.java` records vanilla's offers in `reference/enchant.txt`. No `enchanted_item` advancement is granted yet, and no sound plays.

## Blocks

A block that a player breaks in survival mode rolls `blocks/<name>` with its state and the held tool, unless it needs a tool that the player does not hold. A block that loses what held it up, or that `setblock destroy` removes, rolls without a tool, as do a block that flowing water washes away and a leaf that decays; what lava takes drops nothing. The stacks drop as items, and `block_drops false` turns this off ([ADR i0505](../adr/i0505-where-block-loot-drops.md)).

Ores, sculk, a monster spawner and a natural creaking heart also give experience orbs when a player breaks them or blows them up, and, but for the heart, when a command destroys them; silk touch takes the orbs of ores and sculk, and `block_drops false` all of them. Vanilla states the points in the code of its blocks, so `orewyn::vanilla::loot` holds them as a table ([ADR i0848](../adr/i0848-block-experience-is-a-table-in-the-loot-book.md)).

Not built: the drops of a block that a bucket pours fluid over. Mobs roll nothing yet. A catch on a fishing rod rolls `gameplay/fishing` with the rod, the luck, the biome and whether the water is open, from the random sequence of the table in the bobber's world.

## Verification

A Java program runs the server's own loot classes for every table and fixed seeds, and the Rust tests compare ([ADR 0174](../adr/0174-loot-reference-results-without-a-server.md)).
