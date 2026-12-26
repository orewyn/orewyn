# ADR-0404. The loot book answers the enchanting table

## Context

The kernel runs the enchanting table's screen but may not depend on the vanilla providers ([ADR-0312](ADR-0312-four-crates.md)). The loot engine, which the kernel reaches as `LootBook`, has the enchantment data.

## Decision

- A trait `EnchantingTable` in `orewyn_shared::world::enchanting` answers what a table offers and applies, and which blocks give and pass bookshelf power. `LootBook` requires it.
- The kernel keeps the player's seed with the experience bar, saved as vanilla's `XpSeed`.

## Consequences

- A provider of loot tables must also answer the enchanting table.
