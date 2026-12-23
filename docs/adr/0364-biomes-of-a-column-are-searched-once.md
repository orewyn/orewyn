# 0364. The biomes of a column are searched once

Status: accepted

## Context

The noise biome search was the largest single cost of the terrain step after [ADR 0149](0149-prune-by-bounds-then-vectorise-terrain-noise.md)'s first steps: each of the 1,536 quarts of a chunk walked the search tree. In the dimensions that search a climate list, only the depth changes along Y, and the list has a handful of depth ranges.

Vanilla starts each search from the answer of the search before, which then wins an exact tie. orewyn's batch path took the first nearest entry in tree order, and 12 biome cells of 994 reference chunks of one overworld seed differed from vanilla's.

## Decision

- For a column, find once the nearest entry of each depth range by the other dimensions, and let each height pick among those. A column with more than 8 depth ranges, or whose other climate values change with Y, is searched point by point.
- Then walk the chunk in vanilla's order (chunk section, X, Y, Z) and keep the entry before when it is exactly as near.
- A neighbour's margin is read from that chunk's whole grid, never from a strip, so that a tie is decided the same way whoever asks.

## Consequences

- The biome cost of a chunk falls by more than four fifths, and all recorded overworld biome cells match.
- A neighbour that is not cached costs its whole grid, which the column search makes cheap.
- The first search of a chunk has no entry before it. Vanilla's has whatever its thread searched last, so an exact tie at that one quart depends on vanilla's load order.
