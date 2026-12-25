# i1479. Placed pieces bring their entities as saved NBT

Status: accepted

## Context

`place structure`, `place jigsaw` and a jigsaw block placed the blocks of their pieces and dropped their entities ([issue 1479](https://github.com/orewyn/orewyn/issues/1479)). World generation writes those into new chunks, and a structure block's load places saved ones into the running world.

## Decision

- What the block behaviour and generator providers build names each entity by its block and its data under vanilla's keys, without a UUID.
- The kernel encodes the data as it does for block entities and places each entity through the path of a structure block's load. So each copy gets new UUIDs, and a mob that orewyn does not run is kept with its chunk.
- A jigsaw that changes no block but brings an entity counts as placed.
- A placed mob does not become the plugin mob that looks like it, unlike in a new chunk ([ADR i0209](i0209-plugin-mobs-of-structure-templates.md)): it is placed as a structure block places it.

## Consequences

- Mobs that vanilla spawns from piece code are still missing, as in generation.
- A plugin's generator that builds into the running world can bring entities the same way.
