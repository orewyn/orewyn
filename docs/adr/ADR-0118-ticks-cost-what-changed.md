# ADR-0118. A tick costs what changed, not what is loaded

## Context

Scanning everything loaded each tick and waking idle threads made an idle instance use much CPU.

## Decision

**Work that repeats each tick looks at what changed since the last tick, never at everything that is loaded.** A thread with nothing to do sleeps until there is something.

- Chunk tickets are counted: each chunk counts, for each status, the viewers that need it. The counts change only when a viewer comes, goes or crosses a chunk border. Chunks behind their wanted status wait in a queue sorted by distance and position, and chunks to unload in a queue sorted by tick.
- A world's tick reports the chunks that became ready and those that unloaded. Queries and client streams apply only these, plus the edge of the view when a player crosses a chunk border.
- The epoch clock of plugin deadlines moves only while a plugin call runs ([ADR-0314](ADR-0314-the-epoch-clock-dozes-between-calls.md)). The reload watcher sleeps to its next poll. The edge runs a connection's chunk timer only while chunks wait for that client.
- A phase uses the pool only when it is worth 500 µs or more, and otherwise stays on the tick thread. Results come back in unit order on both paths, so the clock picks the threads and never a result.
- The event inspector keeps typed records and makes the JSON of [its format](ADR-0042-the-inspector-format.md) only for a file or a reader.
- The system allocator stays. mimalloc saved no CPU and raised peak memory.

## Consequences

Derived state (counts, queues, published chunks) can drift from its source. Tests compare it with a full recomputation and fail when an idle world leaves work queued. Kernel code that needs all chunks each tick must extend the report.
