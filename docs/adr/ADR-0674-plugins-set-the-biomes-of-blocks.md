# ADR-0674. Plugins set the biomes of blocks

## Context

A plugin could read biomes but not change them, so it could not do what `fillbiome` and `clone` do ([#1744](https://github.com/orewyn/orewyn/issues/1744)). orewyn stores a biome for each block ([ADR-0095](ADR-0095-biomes-are-stored-for-each-block.md)).

## Decision

`host:blocks/write.set-biomes` takes a list of blocks with a biome ID each, in the 16 bytes that `set` uses for a block, under the permission `host:blocks/write`. The biomes share the limit of 32,768 blocks of a plugin and tick, apply at the end of the tick and reach unloaded chunks as blocks do. A client that holds a changed chunk gets `chunks_biomes` with every section of it, and the chunk is saved.

## Consequences

A plugin sets a box by naming its blocks, which costs 512 KiB for the largest call. There is no call that fills a box in one value. One changed block sends the biomes of its whole chunk, once a tick. Mobs, weather and other rules read the new biome from the next tick.
