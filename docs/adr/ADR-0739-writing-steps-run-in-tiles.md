# ADR-0739. Writing steps run in tiles

## Context

[ADR-0690](ADR-0690-a-generator-step-may-write-the-chunks-around-it.md) runs overlapping writing steps in x then z order. Each step waits for a tick, so over a wide area they advance as a narrow front that leaves threads idle, and each hands nine chunks to the plugin.

## Decision

- The chunks that one request adds at the writing step are cut into tiles of 2 by 2, from the north-west corner of what the request needs at that step. The corner follows from the request alone.
- The tiles of a request take the step in four turns, by whether their column and row are even or odd. Tiles of one turn do not overlap and run at the same time.
- A tile waits for every chunk whose writes overlap its own and that comes before it: of an earlier request, or of an earlier turn of its own. In a tile the chunks go in x then z order. This replaces the order of ADR-0690.
- A viewer that enters a chunk, a ticket and a unit of a pre-generation are one request each. A pre-generation asks for units of 128 chunks, at most 384 at once.
- A tile is one job. A generator plugin may provide `orewyn:world-gen/tiles` to take it in one call; for any other the chunks of the tile are made one after the other, with the same result.
- When the job of a tile fails, its next chunk is tried alone.
- When the last step of a chunk changes a block in a way that can change light, the chunks beside it that this light reaches are lit again, and a chunk leaves memory, or is saved at shutdown, only after that.

## Consequences

- The blocks follow from the requests and their order, not from the timing of the threads.
- One chunk asked alone takes four calls in place of nine.
- A plan with two writing steps orders both by the tiles of the first.
