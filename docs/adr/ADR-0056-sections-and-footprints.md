# ADR-0056. Keep sections of 8 × 8 chunks active by footprint

## Context

What ticks must be decided in units coarse enough to keep the map small.

## Decision

- A section is 8 × 8 chunks of one world (128 × 128 blocks, all heights), identified by the world and `floor(block / 128)` on x and z, as `i32`, clamped.
- The footprint of a player is every section that overlaps the square `[pos - d, pos + d]` around it, where `d` is `regions.simulation-distance-chunks` in blocks. A section in a footprint is active.
- Positions that are NaN or infinite are dropped.

## Consequences

The active sections are a pure function of positions and config, with no thread or timing input. The section size is not visible to plugins.
