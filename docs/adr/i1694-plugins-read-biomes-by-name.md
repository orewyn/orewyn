# i1694. Plugins read biomes by name from the host

Status: accepted

## Context

`host:blocks/read` answers biomes as numbers, and `fallow:growth` and `fallow:fire` took a number to be its place among the vanilla names. A registry with more biomes would shift every climate they read ([#1694](https://github.com/orewyn/orewyn/issues/1694)).

## Decision

`host:registry/read` ([ADR i0524](i0524-plugins-read-block-and-item-facts.md)) also answers `biome-id`, `biome-name` and `biome-climate`, from the biome registry that clients get and the biome files that the block rules already read. The climate is the base temperature, the `frozen` modifier, whether rain or snow falls and whether fire burns out faster.

The six questions of the [security standards](../design/security.md#before-you-merge-a-change) have the answers of ADR i0524: the host only looks up a name or a number, unknown ones are errors, and the permission is the same.

## Consequences

A plugin needs no list of biomes. orewyn does not load biomes from data packs ([#424](https://github.com/orewyn/orewyn/issues/424)); the loader that does must add them to the registry and to the climates.
