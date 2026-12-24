# i0662. The loot book answers the enchanting table

Status: accepted

## Context

The kernel runs the enchanting table's screen, but may not depend on the vanilla providers ([ADR i0313](i0313-four-crates.md)). The enchantment data and vanilla's `selectEnchantment` are already in the loot engine, which the kernel reaches as `LootBook`.

## Decision

A trait `EnchantingTable` in `orewyn_shared::world::enchanting` answers what a table offers and applies, and which blocks give and pass bookshelf power. `LootBook` requires it, so no second handle is wired. The kernel keeps the player's seed with the experience bar, as vanilla saves it (`XpSeed`).

## Consequences

The selection code and the data are loaded once. A provider of loot tables must also answer the enchanting table; split the two when a plugin replaces one and not the other.
