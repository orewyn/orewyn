# ADR-0591. Plugins read biomes by name from the host

## Context

`host:blocks/read` answers biomes as numbers, and a plugin that takes a number as a place among the vanilla names reads the wrong climate when the registry has more biomes.

## Decision

`host:registry/read` also answers `biome-id`, `biome-name` and `biome-climate`, from the biome registry that clients get and the biome files that the block rules read. The climate is the base temperature, the `frozen` modifier, whether rain or snow falls and whether fire burns out faster. The host only looks up a name or a number, unknown ones are errors, and the permission is that of [ADR-0371](ADR-0371-plugins-read-block-and-item-facts.md).

## Consequences

orewyn does not load biomes from data packs. A loader that does must add them to the registry and to the climates.
