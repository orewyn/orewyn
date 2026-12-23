# 0380. The light reference is relit by vanilla, and the spawn search reads finished chunks

Status: accepted

## Context

The light parity check compared `vanilla:lighting` with the light that vanilla stored while it generated the `features` set, and skipped every chunk whose data depends on the load order. On the overworld that left 129 of 1,088 chunks. Comparing all of them showed 25 chunks that differ, in 1,537 values, every one of them brighter in vanilla's data than in orewyn's, and every one next to a chunk border: a later feature placed leaves next to a chunk that was already lit, and vanilla kept the old light. So the stored light is not a function of the stored blocks.

Separately, the world spawn search read terrain without features. Vanilla reads finished chunks (`PlayerSpawnFinder` on a `full` chunk), so a spawn under a tree was wrong by several blocks.

## Decision

- `cargo xtask reference-chunks --set light` (part of a run without `--set`) makes a `light` set from the `features` set: the light is removed from a copy, the vanilla server loads it with the ticks frozen, lights it again from the final blocks and saves it. The light parity check compares every chunk of this set and skips none.
- The spawn search reads decorated chunks, except under a ceiling, where vanilla has no world spawn and orewyn looks for a floor in the bare terrain.
- A client test serves the recorded world without its light in all three dimensions and expects the recorded blocks, biomes and light exactly, and the recorded spawn.

## Consequences

The light check no longer depends on the load order: all 3,264 chunks of each dimension are compared, and all match. Recording needs one more, short, server run. The spawn search costs the decoration of the chunks it walks, once at start, as in vanilla.
