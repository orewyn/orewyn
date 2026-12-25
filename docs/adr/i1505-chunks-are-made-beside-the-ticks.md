# i1505. Chunks are generated and lit beside the ticks

Status: accepted. Replaces the job budget of [0115](0115-chunk-loading-tickets-and-pool-jobs.md) and the counted jobs of [0402](0402-replays-run-the-chunk-jobs-that-the-recording-counted.md), and changes which copy of [0400](0400-a-generator-copy-for-each-worker.md) answers.

## Context

Generation and lighting ran as pool jobs inside the tick, in waves, for at most `worlds.job-share` percent of it. The tick waited for each wave, so one flying player added tens of milliseconds to it, and the cores had nothing to generate for the rest of the tick. Tick time and generation speed were traded against each other.

0115 chose this so that the result does not depend on the number of workers. That does not need the tick: a step is a pure function of the seed, the position and the chunks that it reads. Only the tick in which a chunk becomes ready can change.

## Decision

- **Threads of their own.** Each instance starts `tick.generation-threads` threads (0, the default, is as many as `tick.workers`) with the first chunk that it makes. The tick's own phases never queue behind a chunk, which a shared pool cannot promise. On Linux the threads run at nice 10, so a tick that wakes up gets a core at once although the threads fill all of them.
- **A tick takes in and hands out.** It applies the steps that have finished, in position order, and then hands out the ones that have become ready, nearest to a player first. It waits for neither. A chunk has at most one step out.
- **Few steps are out.** At most twice as many as the last tick took in, and between 2 and 32 for each thread. That is about two ticks of work: the threads do not run dry between two ticks, and the order still follows the players.
- **A result fits its chunk or is dropped.** A step holds the chunk that it read. If the world holds another one when the step is done, because the chunk left or changed, the result is dropped and the chunk is still in the queue.
- **A block that changes beside a chunk while it is being lit** is not in the result. The chunk is noted, and lit again in the tick that takes it in, on the path of [0550](0550-block-changes-update-light-with-queues.md) for chunks lit as a whole.
- **A recording notes which steps each tick handed out and took in**, by position. A replay hands each out in the same tick, so it reads the same chunks, and runs it in the tick that took it in. The magic of the file is `OREWRPL2`; recordings from before do not load.
- **What needs chunks now** (the save of an entity whose chunk is not loaded) runs the steps of those chunks on the pool of the tick and waits. `Settings::beside_ticks = false` does so for every step, for tests that count ticks.
- **A generator plugin's spare copies answer every `generate`**, with the deadline of a job (`plugin-limits.job-deadline-ms`): no tick waits for the call, and a tick that calls the plugin does not wait for a chunk. A plugin with state hooks has no spares. It keeps its one copy and the hard deadline, and a tick that calls it can wait for one step.
- **A provider that panics** fails its chunk. In the tick it ended the instance.
- **At a stop** the queued steps are left out and the running ones waited for, before the save. A world that closes takes in nothing more, and its queued steps do not run.
- **`worlds.job-share` is gone.** It was a share of the tick, and the tick no longer pays. A limit on the cores that generation may take is still useful, on a shared machine or in a container with a CPU quota, and a count of threads says that directly. The config schema is version 2, and the key is left out of an older file ([i0299](i0299-version-the-config-schema.md)).

Not chosen: steps chained on the threads without the tick. A `vanilla` chunk is one long step and one short one, so the wait for the next tick costs latency and no throughput.

## Consequences

The time of a tick no longer depends on how many chunks are being made, and generation has all cores. Loading and saving still run in the tick (#319, #318).

A chunk needs at least two ticks from ready to `full`: one hands out the generation and one the lighting. A config of version 1 still starts, with a warning; one that is marked as version 2 must not have `worlds.job-share`. A generator plugin may use one more copy than before, and a call to `generate` may take up to 10 seconds in place of 20 ms.
