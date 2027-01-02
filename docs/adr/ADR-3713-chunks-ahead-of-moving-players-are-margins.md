# ADR-3713. The chunks ahead of a moving player are made as margins

## Context

[#1520](https://github.com/orewyn/orewyn/issues/1520) asks for the terrain ahead of a moving player to be made on idle workers, and proposed to warm the caches of the generator. The vanilla generator is now a plugin, and each chunk thread has its own copy of it ([ADR-0201](ADR-0201-a-generator-copy-for-each-worker.md)), so what one copy warms another does not have.

## Decision

A viewer who crossed a chunk border is expected one chunk further the same way. The chunks that a viewer there needs are wanted now, no higher than the status that generation takes a chunk to before it is finished and lit. Nothing changes in the generator contract.

- A step that only this look ahead wants comes after every other step, and is handed out only for a thread that stands idle.
- Such a step that a wanted step waits for, directly or through others, is a wanted step itself. The places of the [writing steps](ADR-0739-writing-steps-run-in-tiles.md) stay as the requests gave them.
- It ends 200 ticks after the crossing, when the viewer leaves, or at the next crossing, which gives a new one. A move of more than one chunk gives none.
- A world that does nothing beside its ticks has none.

## Consequences

- The chunks ahead are in the world, as the margins of every view already are: they can be saved below `full`. None is `full`, so none is ticked, sent or shown to plugins.
- The work and memory ahead are at most two rows of chunks beyond a view for each viewer. A client that turns at every border makes no more than one that walks.
- A viewer in a straight line asks for each row in the same shape and order as without the look ahead, one crossing earlier, so the chunks are the same.
- When a viewer turns, whether the dropped look ahead had already decorated depends on which threads stood idle. So which of two overlapping decorations was written first can differ from run to run. This narrows the consequence of [ADR-0739](ADR-0739-writing-steps-run-in-tiles.md) that the blocks follow from the requests and their order, not from the timing of the threads.
