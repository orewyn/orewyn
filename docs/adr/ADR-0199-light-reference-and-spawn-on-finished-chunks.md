# ADR-0199. The light reference is relit by vanilla

## Context

The light that vanilla stores while it generates can be older than the blocks, when a later feature changes a chunk next to one that is already lit. So it is no reference.

## Decision

- `cargo xtask reference-chunks --set light` (part of a run without `--set`) makes a `light` set from the `features` set: the light is removed from a copy, and the vanilla server loads it with the ticks frozen, lights it again from the final blocks and saves it.
- A client test serves the recorded world without its light in all three dimensions and expects the recorded blocks, biomes and light exactly.
