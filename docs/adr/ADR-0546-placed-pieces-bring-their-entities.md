# ADR-0546. Placed pieces bring their entities as saved NBT

## Context

`place structure`, `place jigsaw` and jigsaw blocks place pieces into the running world, and pieces hold entities.

## Decision

- What the block behaviour and generator providers build names each entity by its block and its data under vanilla's keys, without a UUID.
- The kernel encodes the data as for block entities and places each entity through the path of a structure block's load. So each copy gets new UUIDs, and a mob that orewyn does not run is kept with its chunk.
- A jigsaw that changes no block but brings an entity counts as placed.
- A placed mob does not become the plugin mob that looks like it, unlike in a new chunk ([ADR-0548](ADR-0548-template-mobs-are-entities-of-the-new-chunk.md)).

## Consequences

Mobs that vanilla spawns from piece code are missing.
