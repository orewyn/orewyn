# ADR-0814. Plugins find the nearest biome and point of interest

## Context

A plugin could not do what `locate biome` and `locate poi` do. `find-points` gives every point of at most 128 blocks around a position, and `locate poi` looks 256 blocks and names one.

## Decision

- `host:blocks/read` gets `locate-biome` and `locate-point` (permission `host:blocks/read`). Both return a ticket. The answer is a message from `host:blocks/located` that holds the ID and the position, because a tag does not say which biome or type was found. The SDK gives `ctx.locate_biome`, `ctx.locate_point` and `#[orewyn::located_nearest]`.
- Both run on the search thread of [ADR-0200](ADR-0200-structure-searches-run-beside-the-tick.md), and the answer is a recorded input of the tick, so a replay searches nothing. They share its limit of 4 open searches for each plugin.
- A biome search is the search of the world's generator, as `/locate biome` is.
- A point search is the search of `/locate poi`: the kernel takes the loaded points at the end of the tick, and the thread reads the stored chunks.
- `find-points` stays for a plugin that wants every point.

## Consequences

The queue of the search thread has no bound of its own. The limit of open searches bounds it, so a search is no longer refused as busy. A point search reads up to 1,089 chunks from disk beside the tick.
