# 0197. Plugin block writes are bounded batches

Status: accepted

## Context

Plugins need to set blocks (breaking and placing milestone; it expected a write from the temporary worlds milestone, which is not built). One unbounded call could stall a tick and fill memory.

## Decision

- A host contract `host:blocks/write` with one function, `set(world, blocks, updates)`, and the permission of the same name. Decide handlers may not call it.
- A plugin writes at most 32768 blocks in one tick. A call that would pass the limit fails with the reason and writes nothing. A state that does not exist fails the call too.
- The kernel writes at the end of the tick, through the writer that players use ([0161](0195-block-changes-apply-in-the-kernel.md)). A block in a chunk that is not loaded is left out: a write never loads a chunk.
- A write raises no event.

## Consequences

The cost of one tick is bounded for each plugin. A plugin splits a larger shape over ticks itself; the SDK does not do it yet, and `orewyn-kit` shapes are not wired to it. Writing block entity data is not part of the contract yet.
