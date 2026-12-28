# ADR-2601. Plugins read the merged tags of fluids, biomes, enchantments and entity types

## Context

Vanilla decides rules by these tags, and data packs change them. A plugin that provides such a rule cannot follow the packs if it only reads block and item tags.

## Decision

- `tag` and `tagged` of `host:registry/read` also take the registries `fluid`, `biome`, `enchantment` and `entity_type`, under the same permission. The answers are the tags as the world's data packs merged them.
- A registry has the name that the plugin author knows, so biomes are `biome`, not the folder `worldgen/biome`.
- `tagged` fails for a member that the registry does not have, as it does for blocks and items.
- The SDK has one pair of calls over a `TagRegistry` enum, not a pair for each registry. No new host import.

## Consequences

Tags of other registries, such as damage types or points of interest, are not answered. Another registry is one more name.
