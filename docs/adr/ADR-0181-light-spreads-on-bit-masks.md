# ADR-0181. Light spreads on bit masks

## Context

Light held and walked one cell at a time is too slow for the efficiency target against vanilla.

## Decision

- The grid of `vanilla:lighting` is bit masks: one bit for each block, one `u64` for each row of `x`. Light levels are four bit planes.
- A cell that costs 1 to enter and has no face shape (air, water, glass, leaves) spreads 64 at a time: the cells of one level, shifted to the six neighbours and masked, are the cells of the next. Other cells go through a list. Cells that no light enters need nothing.
- Sky sources are found a row of columns at a time.
- The grid stops one chunk section above the highest block that is not air. Everything higher is sky light 15 and no block light.
- A chunk section whose states all give the same masks and no light is filled without reading its blocks. A block that gives light too far from the middle chunk to reach it is left out. A dimension without sky light gets no sky light.
- An engine that works one cell at a time is kept in the tests, and a property test compares the two on random worlds.
