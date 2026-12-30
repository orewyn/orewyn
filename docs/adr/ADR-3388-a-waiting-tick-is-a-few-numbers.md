# ADR-3388. A waiting scheduled tick is a few numbers

## Context

Fluids ask for a tick after every neighbour update, and each circuit clock schedules one every few ticks, so a queue that holds names as strings allocates on each request. A world also has many active chunks with nothing due.

## Decision

- A waiting tick takes at most 32 bytes: its due tick, priority, order added, its place in the chunk and the number of its name.
- Each chunk keeps the names that its ticks have had, and a tick names one by its place in that list. The list leaves memory with the chunk. Chunk data still holds names.
- A world keeps the chunks that have ticks waiting by when their first one is due, and a tick of the world looks at no other.

## Consequences

- The ticks of one chunk have at most 4,096 names, more than there are blocks and fluids. A tick with a further name is dropped, which bounds what a crafted chunk costs.
- A chunk with an overdue tick that does not tick is looked at in every tick.
