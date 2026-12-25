# 0160. A tick costs what changed, not what is loaded

Status: accepted, amended by [i0343](i0343-the-epoch-clock-dozes-between-calls.md) for the epoch clock

## Context

An instance with 100 players who stood still used 10 ms of CPU for each 50 ms tick. Profiles showed why: each tick the kernel looked at every loaded chunk several times (which chunks are wanted, which are ready, what to publish, what each client lacks) and rebuilt the region map; the epoch thread of the plugin host woke 1,000 times a second and the reload watcher 200 times; a phase of a few microseconds woke every pool worker; and the event inspector built a JSON tree for every state change, although nobody read it. The project's goal is at least twice the efficiency of the Java server.

## Decision

The rule: **work that repeats each tick looks at what changed since the last tick, never at everything that is loaded.** A thread with nothing to do sleeps until there is something.

- **Chunk tickets are counted.** Each chunk counts, for each status, the viewers that need it. The counts change only when a viewer comes, goes or crosses a chunk border. What a viewer needs is one shape, computed from the generator's plan once and moved to the viewer's chunk. Chunks behind their wanted status wait in a queue sorted by distance and position; chunks to unload wait in a queue sorted by tick. This replaces the scan of [ADR 0115](0115-chunk-loading-tickets-and-pool-jobs.md) and keeps its order and its results.
- **Publishing and streaming take a report.** A world's tick returns the chunks that became ready and those that unloaded. Queries and client streams ([ADR 0117](0117-chunks-to-the-client.md)) apply only these, plus the edge of the view when a player crosses a chunk border.
- **The region map is updated only after a move that can change it**: a player who enters another section, or whose footprint covers other sections. A change of world always counts.
- **The epoch clock runs only during a plugin call.** Deadlines are relative to the epoch at the start of the call, so they do not change. The reload watcher sleeps to its next poll. The edge runs the chunk timer of a connection only while chunks wait for that client.
- **A small phase stays on the tick thread.** `Pool::map_paced` remembers what a lane costs and uses the pool only when the phase is worth 500 µs or more. Results come back in unit order on both paths ([ADR 0067](0067-the-single-worker-path.md)), so the clock picks the threads and never a result.
- **The inspector keeps typed records** with shared names, and makes the JSON of [ADR 0049](0049-the-inspector-format.md) only for the file or a reader. The format does not change.
- **The block report is read as a stream** into the registry, with no JSON tree in between.
- **The system allocator stays.** mimalloc was tried, as `performance.md` advised. It saved no CPU in any scenario and raised the peak memory by about 60 %.

## Consequences

With 100 idle players a tick costs 0.25 ms of CPU instead of 10 ms, and an idle instance with a world 0.1 ms instead of 1.8 ms; peak memory falls by about half. The figures are in [performance.md](../design/performance.md#cpu-and-memory-of-the-tick-010).

Derived state (counts, queues, published chunks) can now drift from its source, which a full scan could not. A property test compares the counts and the queue with a full recomputation after random moves, and `a_settled_world_has_no_work_left` fails when an idle world leaves work queued. New kernel code that needs "all chunks" each tick must extend the report instead.
