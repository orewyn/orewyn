# ADR-0550. Chunks are generated and lit beside the ticks

## Context

A tick that waits for generation and lighting trades tick time against generation speed. A step is a pure function of the seed, the position and the chunks it reads, so only the tick in which a chunk becomes ready can depend on timing.

## Decision

- Each instance starts `tick.generation-threads` threads (0, the default, is as many as `tick.workers`) with the first chunk it makes. The tick's own phases never queue behind a chunk. On Linux the threads run at nice 10.
- A tick applies the finished steps in position order, then hands out the ready ones, nearest to a player first. It waits for neither. A chunk has at most one step out.
- At most twice as many steps are out as the last tick took in, and between 2 and 32 for each thread.
- A step holds the chunk that it read. If the world holds another one when the step is done, the result is dropped and the chunk stays in the queue.
- When a block changes beside a chunk while it is being lit, the chunk is lit again in the tick that takes it in, on the path of [ADR-0215](ADR-0215-block-changes-update-light-with-queues.md) for chunks lit as a whole.
- A recording notes which steps each tick handed out and took in, by position. A replay hands each out in the same tick and runs it in the tick that took it in. The magic of the file is `OREWRPL2`.
- What needs chunks now (the save of an entity whose chunk is not loaded) runs the steps of those chunks on the pool of the tick and waits. `Settings::beside_ticks = false` does so for every step, for tests that count ticks.
- A generator plugin's spare copies answer every `generate`, with the deadline of a job (`plugin-limits.job-deadline-ms`), and no tick waits for the call. A plugin with state hooks has no spares: it keeps one copy and the hard deadline, and a tick that calls it can wait for one step.
- A provider that panics fails its chunk.
- At a stop the queued steps are left out and the running ones waited for, before the save. A world that closes takes in nothing more, and its queued steps do not run.
- There is no `worlds.job-share`; the count of generation threads limits the cores. A config of version 1 that has the key starts with a warning; one marked as version 2 must not have it ([ADR-0308](ADR-0308-version-the-config-schema.md)).

## Consequences

- A chunk needs at least two ticks from ready to `full`: one hands out the generation and one the lighting.
- Loading and saving run in the tick.
