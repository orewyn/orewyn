# 0260. Light spreads on bit masks

Status: accepted
Date: 2026-12-22

## Context

`vanilla:lighting` took about 3.7 ms for a chunk of generated terrain on one core. It held a light class and two light levels for each of about a million cells, and walked them one at a time. The owner asks for at least twice the efficiency of the vanilla server, and for five times where it can be done.

## Decision

- The grid is bit masks: one bit for each block, one `u64` for each row of `x`. Light levels are four bit planes.
- A cell that costs 1 to enter and has no face shape (air, water, glass, leaves) spreads 64 at a time: the cells of one level, shifted to the six neighbours and masked, are the cells of the next. Cells with another cost or a face shape go through a list. Cells that no light enters need nothing.
- Sky sources are found a row of columns at a time, with the face shape check only where a shape is.
- The grid stops one chunk section above the highest block that is not air. Everything higher is sky light 15 and no block light.
- A chunk section whose states all give the same masks and no light (air, stone with its ores) is filled without reading its blocks. In a section with 4 bit entries, one word is one row, and the blocks of a palette index are found 16 at a time. A block that gives light too far from the middle chunk to reach it is left out, and block light is skipped when none is left. A dimension without sky light gets none, as in vanilla, where the engine had computed it and the packet had dropped it.
- The engine that worked one cell at a time is kept in `crates/orewyn/tests/vanilla/light/reference/`, and a property test compares the two on random worlds.

## Consequences

- About 0.15 ms for a chunk of the same terrain, on one core; the vanilla engine takes about 0.34 ms. The vanilla oracle scenes and the random worlds give the same light, level by level.
- The update queue of the breaking and placing milestone works on the same masks, or keeps a levels array of its own if single changes are cheaper that way.
