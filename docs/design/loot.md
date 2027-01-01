# Loot

The module `orewyn::vanilla::loot` is the vanilla loot table engine. It has no plugin or kernel dependency, so block drops, chests, mobs, fishing, rewards and the `loot` command can all use it.

## Data

The tables, predicates, tags, enchantments, smelting recipes and item defaults come from `data/vanilla/<version>/`, read once. An instance keeps what the tables are made from in its prepared data file, before tags and data packs, so a later start opens none of these files ([ADR-2971](../adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)). Loading is strict: an unknown type of entry, condition, function or number provider, and any unused key, is an error that names it. So a new Minecraft version cannot silently change what drops. Each default component of the items is kept once, as JSON text ([ADR-2687](../adr/ADR-2687-loot-keeps-item-defaults-as-text.md)).

The `loot_table`, `predicate` and `item_modifier` files of the [data packs](../guides/worlds.md#data-packs) lie on top. A condition or a `modifier` can name one of them by its ID. A pack's file that fails the same strict reading is left out instead of stopping the load, and nothing is under its name ([ADR-0733](../adr/ADR-0733-a-broken-loot-file-leaves-nothing.md)).

## A roll

A roll takes a table, a context and a random source, and appends stacks to a list. It follows `LootTable.getRandomItems`:

1. Each pool tests its condition, then rolls `rolls + floor(bonus_rolls * luck)` times.
2. Each roll expands the entries (testing their conditions again) into candidates with the weight `floor(weight + quality * luck)`. One candidate is taken without a draw, several by weight.
3. A stack passes the functions of its entry, then of the composite entries, pool and table around it, one stack at a time. A nested table runs inside that flow with the same random source.
4. Stacks over their maximum size are split and empty stacks are dropped.

The order of the random draws is part of the result, so it follows vanilla exactly, including the draws that vanilla skips (a range with one value, a single candidate).

## Random sources

A loot seed other than 0 gives `LegacyRandomSource`. Without one, the table's named `random_sequence` is used: a Xoroshiro source mixed from the world seed and the ID, which continues across rolls ([ADR-0125](../adr/ADR-0125-loot-random-sources.md)).

## Context

The context is plain borrowed data: tool, block state, block entity components, entities with the facts conditions ask for, damage type, explosion radius, luck and dynamic drops, plus a trait for the world at the origin (biome, block, structure maps). A missing parameter makes its conditions false ([ADR-0126](../adr/ADR-0126-the-loot-context-is-plain-borrowed-data.md)).

## Conditions

`all_of`, `any_of`, `inverted`, named predicates, `match_block`, `match_tool`, `survives_explosion`, `killed_by_player`, `random_chance`, `random_chance_with_enchanted_bonus`, `table_bonus`, `entity_properties`, `damage_source_properties`, `location_check`. These are the conditions the vanilla tables use; predicates support the keys those tables use.

## Number providers

A plugin computes any number provider of vanilla and the packs, or one that it writes out, as `/compute` does (`compute/`). The providers are the files of `context_int_provider/` and `context_float_provider/`, which `extract-data` copies. The arithmetic is Java's: a whole number that overflows or a float that is not finite is an error.

A `storage` provider reads the command storage as the last changes left it. The tick changes the storage and the host reads it, so both reach it through `Worlds` ([ADR-3101](../adr/ADR-3101-providers-read-storage-and-attributes-beside-the-tick.md)).

An `environment_attribute` provider computes the attribute for the call, in vanilla's order: the dimension type, the zoomed biome at the place, the timelines of the dimension type, then the weather. It computes the float attributes, because a provider can read no other kind. A loot table itself reads `constant`, `uniform` and `binomial` only.

## Functions

`set_count`, `limit_count`, `apply_bonus`, `enchanted_count_increase`, `explosion_decay`, `set_damage`, `set_potion`, `set_stew_effect`, `set_ominous_bottle_amplifier`, `set_instrument`, `set_name`, `set_components`, `copy_components`, `copy_state`, `set_enchantments`, `enchant_randomly`, `enchant_with_levels`, `furnace_smelt`, `exploration_map`, `filtered`, `discard`, `sequence`.

## Results

A stack is an item ID, a count and the components that differ from the item's defaults, in the JSON form of vanilla's codecs ([ADR-0123](../adr/ADR-0123-the-loot-crate-and-its-item-stack.md)).

## Plugin edits

A plugin also tests a named predicate and applies a named item modifier, with the context of its roll (`test` and `modify` of `host:loot/tables`, [ADR-0749](../adr/ADR-0749-plugins-use-predicates-item-modifiers-and-dialogs.md)). The table of a roll, the predicate and the item modifier may also be written out as SNBT or JSON, as vanilla's arguments take them ([ADR-2859](../adr/ADR-2859-plugins-write-out-loot-data-and-dialogs.md), [ADR-3167](../adr/ADR-3167-plugins-write-out-predicates.md)).

A plugin reacts to `orewyn:loot/load`, raised in the first tick and after each reload, and edits tables with `host:loot/tables`: it adds or replaces a table, or appends a named pool. Its edits lie on the table of the data packs, else on vanilla's, and `vanilla` gives that table. The host keeps each plugin's edits apart, so the order in which plugins run does not matter, and a reload drops the edits of the plugins that changed ([ADR-0246](../adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)). `orewyn::vanilla::loot::Book` holds the tables and the edits; the plugin host sees it as `orewyn_shared::world::loot::LootBook`.

The instance reads the tables before the first tick, so that no tick waits for them ([ADR-0430](../adr/ADR-0430-loot-tables-are-read-before-the-first-tick.md)). A read that fails is not tried again on the next use: loot gives nothing until a reload of the data packs succeeds.

A plugin can roll one itself.

## Containers

A container block entity with `LootTable` and `LootTableSeed` is filled when a player first opens it, as vanilla's `unpackLootTable` does: the two keys go, the roll is spread over the empty slots and the chunk saves the items ([ADR-0346](../adr/ADR-0346-a-container-rolls-its-loot-when-it-is-opened.md)). Both halves of a large chest are filled. A spectator opens no container, so fills none.

## Enchanting table

The table uses the enchantment data that the loot functions read, so it sits beside them: `EnchantingTable` in `orewyn_shared::world::enchanting` is a supertrait of the loot book, and the kernel reaches it through it ([ADR-0404](../adr/ADR-0404-the-loot-book-answers-the-enchanting-table.md)). The offers and results follow vanilla for the seed of the player, saved as `XpSeed`, and the bookshelves around the table (`#enchantment_power_provider`, with `#enchantment_power_transmitter` between). A press costs one to three lapis lazuli and as many levels, and draws a new seed; a creative player pays no lapis lazuli. No `enchanted_item` advancement is granted yet, and no sound plays.

## Blocks

A block that a player breaks in survival mode rolls `blocks/<name>` with its state and the held tool, unless it needs a tool that the player does not hold. A block that loses what held it up, or that `setblock destroy` removes, rolls without a tool, as do a block that flowing water or a poured water bucket washes away, a dispenser's bucket too, and a leaf that decays; what lava takes, flowing or poured, drops nothing. The stacks drop as items, and `block_drops false` turns this off ([ADR-0353](../adr/ADR-0353-where-block-loot-drops.md)).

Ores, sculk, a monster spawner and a natural creaking heart also give experience orbs when a player breaks them or blows them up, and, but for the heart, when a command destroys them; silk touch takes the orbs of ores and sculk, and `block_drops false` all of them. Vanilla states the points in the code of its blocks, so `orewyn::vanilla::loot` holds them as a table ([ADR-0425](../adr/ADR-0425-block-experience-is-a-table-in-the-loot-book.md)).

A catch on a fishing rod rolls `gameplay/fishing` with the rod, the luck, the biome and whether the water is open, from the random sequence of the table in the bobber's world. A plugin that rolls a catch draws from sequences of its own ([ADR-0674](../adr/ADR-0674-what-the-tick-changes-is-read-from-the-view.md)).

## Mobs

A mob that dies rolls `entities/<type>`, or the table that its body names. The player or mob that dealt the killing blow is the attacker; fire, a fall and other surroundings leave none. A player attacker holds the item in the main hand, so Looting on it adds to the drops and to the chance of a rare one ([`tests/it/looting.rs`](../../crates/orewyn/tests/it/looting.rs)). `killed_by_player` holds when a player hurt the mob in the last 100 ticks, whatever dealt the last blow, as in vanilla ([`tests/it/mobs_hurt/credit.rs`](../../crates/orewyn/tests/it/mobs_hurt/credit.rs)). Looting also adds 1% for each level to the chance that a mob drops a piece of its gear. A table also sees the damage type of the last blow and the entity that hit: an arrow or a lit TNT is the direct attacker, not the player behind it, so what that player holds cooks no meat then ([`tests/it/mobs_hurt/credit.rs`](../../crates/orewyn/tests/it/mobs_hurt/credit.rs)).

## Verification

A Java program runs the server's own loot classes for every table and fixed seeds, and the Rust tests compare ([ADR-0127](../adr/ADR-0127-loot-reference-results-without-a-server.md)).
