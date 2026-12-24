# 0261. Light spreads only where it can matter

Status: accepted
Date: 2026-12-22

## Context

[ADR 0260](0260-light-spreads-on-bit-masks.md) put light on bit masks and reported 0.15 ms for a chunk against 0.33 ms for the vanilla engine. That was measured on one place, which is open ocean. On land the same engine took 0.23 ms and the vanilla engine 0.12 to 0.16 ms: orewyn was slower. The owner asks for at least twice the efficiency of the vanilla server.

A profile showed where the time went. 58 % wrote the masks of every chunk section of all nine chunks, though light reads few of them. The rest allocated and cleared some twenty arrays of 65 kB for each chunk, spread light at depths that no light reaches, and spread it through all of the eight neighbours, though the chunk that is lit is the only one whose light is kept.

## Decision

- **Layers on demand.** The masks of a layer of chunk sections are written when light first needs them (`Grid::ensure`). The search for the sky goes down from the top and stops where every column has closed.
- **A band of heights.** Sky light spreads from the lowest `y` where the whole grid sees the sky down to 14 blocks below the lowest open cell. Above the band every cell is 15 and below it every cell is dark, and neither is computed. Block light spreads in the heights within reach of the blocks that give light.
- **Reach.** A cell with level `v` that is `v` or more steps from the middle chunk stays dark (`reach`). Every cell on a shortest way from a source to a cell that matters is nearer and brighter, so it matters too: the middle chunk gets the same light.
- **Rows with light.** A bit for each row says whether it holds a cell of the current level, so that a level looks only at those rows and the ones next to them.
- **Arrays that stay.** A thread keeps its row arrays between chunks (`scratch`). Who gives one back clears the rows that it wrote.
- **Whole rows.** A row of 16 blocks that are all the same, as most rows of stone and of air are, costs one comparison. A chunk section of air is known by its words, not block by block: a generator leaves the blocks it replaced in the palette, so the palette alone does not say.
- Finding the blocks of each palette index in turn, in place of the table for mixed rows, was measured and is slower.
- The measurement is `light_cost` in `crates/orewyn/tests/chunk_cost.rs`, on three places of seed 1: ocean, land and coast. `crates/orewyn/reference/vanilla/LightBench.java` lights the same chunks with the vanilla engine.

## Consequences

One core, for each chunk, terrain without features. The vanilla engine is given twice: all chunks lit in one run, which is its best case and what a busy server does, and one chunk at a time.

| Terrain | Before | Now | Vanilla, one run | Vanilla, one at a time |
|---|---|---|---|---|
| Ocean | 0.185 ms | 0.052 ms | 0.318 ms | 0.664 ms |
| Land | 0.231 ms | 0.091 ms | 0.124 ms | 0.158 ms |
| Coast | 0.268 ms | 0.100 ms | 0.190 ms | 0.317 ms |

- Ocean is 6 times faster than the vanilla engine's best case and coast 1.9 times. **Land is 1.4 times faster, 1.7 times against one chunk at a time: the target of 2 is not met there.** The vanilla figures are flattered a little: it lights 64 chunks of which the 28 at the edge have fewer neighbours, and orewyn is measured on the 36 inner ones.
- What is left on land is the cost of lighting one chunk with eight neighbours: 45 % still writes masks of neighbour chunk sections, which each of nine lightings writes again, and the rest spreads light around the surface of nine chunks to keep one. The vanilla engine lights each chunk once. The next step is to light a strip of chunks in one grid, which needs the kernel to hand over the chunks of a tick together; a strip of 6 chunks would cost 4 chunk areas for each chunk instead of 9.
- `tests/terrain.rs` compares the engine with the one that works a cell at a time on worlds with surfaces at different heights, shafts with covered pits, tunnels and lamps. A band that ends two blocks early, or a reach that is two steps short, fails it.
- A thread that lights chunks keeps up to 16 row arrays, about 1 MB for a world of 384 blocks.
