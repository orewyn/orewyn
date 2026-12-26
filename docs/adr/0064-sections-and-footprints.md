# 0064. A section is 8 × 8 chunks, and a footprint is the sections of a simulation distance

Status: accepted; superseded by [ADR i1583](i1583-the-kernel-keeps-active-sections-not-regions.md) where it is about regions

## Context

The parallel regions milestone splits each world into regions that tick in parallel. A region needs a unit of space that is coarse enough to keep the region map small and fine enough that two players who are far apart do not share a region. The only thing that places work in space in that milestone is a player's position, because there are no chunks, blocks or entities other than players yet.

## Decision

- A section is 8 × 8 chunks of one world: 128 × 128 blocks, all heights. A section is identified by the world and the section coordinates `(x, z)`, with `floor(block / 128)`.
- The footprint of a player is every section that overlaps the square of its simulation distance around its position. The simulation distance in chunks comes from the server config (`view-distance` of the edge, `simulation-distance` in the parallel regions milestone is the same value). The square is `[pos - d, pos + d]` in blocks, so a player standing in the middle of a section with distance 10 (160 blocks) has a footprint of 3 × 3 sections.
- A section is active while it is in some footprint. The cause is kept as a list of causes (`Cause::Footprint(player)`), not a boolean, so later milestones add loaded chunks and ticking entities without a change of type.
- Section coordinates are `i32`. A position outside the range of `i32` sections is clamped, which no client can reach (the world border is 30,000,000 blocks).
- Positions that the client sends are not validated in the parallel regions milestone ([ADR 0070](0070-positions-without-validation.md)). NaN and infinite values are dropped at the edge, because they have no section.

## Consequences

The region map is a pure function of the positions of the players and the config, with no thread or timing input. A cluster of players has a footprint that grows with the simulation distance, so a large simulation distance makes regions merge earlier. The section size is not visible to plugins, only the region key is.
