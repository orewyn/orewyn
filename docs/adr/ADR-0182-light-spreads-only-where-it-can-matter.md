# ADR-0182. Light spreads only where it can matter

## Context

Lighting one chunk takes its eight neighbours, but only the middle chunk's light is kept, and most of the cost was work that could not change it.

## Decision

- The masks of a layer of chunk sections are written when light first needs them (`Grid::ensure`). The search for the sky goes down from the top and stops where every column has closed.
- Sky light spreads from the lowest `y` where the whole grid sees the sky down to 14 blocks below the lowest open cell. Above the band every cell is 15 and below it dark, and neither is computed. Block light spreads in the heights within reach of the blocks that give light.
- A cell with level `v` that is `v` or more steps from the middle chunk stays dark. Every cell on a shortest way from a source to a cell that matters matters too, so the middle chunk gets the same light.
- A bit for each row says whether it holds a cell of the current level, so a level looks only at those rows and their neighbours.
- A thread keeps its row arrays between chunks; who gives one back clears the rows it wrote.
- A row of 16 equal blocks costs one comparison. A chunk section of air is known by its words, not by its palette.

## Consequences

A thread that lights chunks keeps up to 16 row arrays, about 1 MB for a world of 384 blocks. Each chunk is lit with its eight neighbours, so neighbour sections are written several times.
