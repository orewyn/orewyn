# ADR-0090. `vanilla:lighting` computes the fixed point of vanilla's light rules

## Context

`vanilla:lighting` must give vanilla's sky and block light level by level. The block report has no light data, and vanilla's update order is hard to copy and not needed for the result.

## Decision

- `cargo xtask extract-data` reads the light properties from the server's own classes into `reports/light.json`: for each block state its emission, `lightBlock`, whether the shape counts and whether it is air, and the occlusion shape of each face as a 16 by 16 bit mask. It fails on a face coordinate that is not a multiple of 1/16.
- A cell passes `level - max(1, dampening)` to each neighbour unless the two facing shapes together cover the face. Sky light is 15 from the lowest source of each column upwards. Every step loses at least one level, so running the levels from 15 down gives vanilla's result in any chunk order.
- One vanilla quirk is copied: a chunk section of only air is skipped and resets the block above to air, so a shape at the bottom of a section above it does not close the column.
- The work area is 3 by 3 chunks, because light travels at most 14 blocks. Missing neighbours count as walls.
- Block changes update light as [ADR-0215](ADR-0215-block-changes-update-light-with-queues.md) says.
- An oracle test compares the engine with vanilla's `LevelLightEngine` on random worlds, written to `data/vanilla/<version>/light-oracle/` and never committed.

## Consequences

The report and the oracle need Java 25 and the server jar.
