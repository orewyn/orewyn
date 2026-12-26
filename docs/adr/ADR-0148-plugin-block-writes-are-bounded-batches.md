# ADR-0148. Plugin block writes are bounded batches

## Context

Plugins set blocks, and one unbounded call could stall a tick and fill memory.

## Decision

- The host contract `host:blocks/write` has `set(world, blocks, updates)`, with the permission of the same name. Decide handlers may not call it.
- A plugin writes at most 32768 blocks in one tick. A call that would pass the limit fails with the reason and writes nothing. A state that does not exist fails the call too.
- The kernel writes at the end of the tick, through the writer that players use ([ADR-0147](ADR-0147-block-changes-apply-in-the-kernel.md)). In a world with storage, a block in a chunk that is not loaded is left out: a write does not load it. Worlds without storage load it ([ADR-0249](ADR-0249-writes-to-unloaded-chunks-of-temporary-worlds.md)).
- A write raises no event.

## Consequences

The cost of one tick is bounded for each plugin. A larger shape is split over ticks.
