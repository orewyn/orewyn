# 0115. Chunk loading: tickets, statuses and pool jobs

Status: accepted (how the kernel finds the work of a tick is changed by [0160](0160-ticks-cost-what-changed.md); generation and lighting left the tick, and the job budget is gone, with [i1505](i1505-chunks-are-made-beside-the-ticks.md))

## Context

Track A of the overworld milestone loads chunks around players. [ADR 0107](0107-the-world-engine-contracts.md) gives the three providers; this decides how the kernel drives them. Pool jobs were deferred by the parallel regions milestone until a real job existed ([ADR 0074](0074-no-copy-sharing-and-no-job-api.md)).

## Decision

- Each world that loads chunks has a `WorldChunks` in the kernel (`crates/orewyn/src/kernel/chunks`). Players hold tickets: the square of `view-distance` chunks around the chunk they stand in. A ticketed chunk wants `full`.
- The kernel, not the generator, expands a ticket into the chunks that the steps read: from the generator's `StatusPlan`, a step with a radius and a needed status raises the status of the chunks around it, down the steps. A lighting step reads the 3 by 3 chunks around at the last generated status.
- Each tick, a chunk takes at most one step. Ready steps run as pool jobs, nearest to a player first, in waves, until the job budget of the tick (`worlds.job-share` of the tick time) is spent; the first wave always runs. Results are applied after the jobs, in chunk position order, and every job reads the state from before the tick, so the chunks are the same on one worker and on sixteen. Only the tick in which a chunk reaches a status depends on the clock.
- A chunk is asked from storage first (in batches, as pool jobs); a chunk that storage cannot read is marked failed and never generated over or saved. A chunk that storage lacks starts empty.
- A chunk that changed has a higher version than its saved version. Saves run as pool jobs on a snapshot, every `save-interval` ticks, when a chunk unloads, and at shutdown. A chunk with no ticket for `unload-delay` ticks unloads once it is saved; a failed save keeps it loaded and is tried again.
- With no generator the chunk is empty; with no lighting provider it gets full sky light and no block light; with no storage chunks stay in memory. `ponytail:` a step copies its chunk, and a world with no storage never drops chunks. Upgrade paths: move the chunk out of the map when no other job reads it; drop chunks that the generator can make again.

## Consequences

The kernel stays free of generator code. A generator that reads more than its plan says gets only the neighbours that the plan lists. Which tick a chunk is ready in varies with load, so tests that need exact ticks use `job-share` unlimited.
