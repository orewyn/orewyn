# ADR-3231. Stored chunks load beside the ticks

## Context

The tick that wanted stored chunks read every one of them on the pool and waited, about 0.16 ms of CPU for each Anvil chunk and every disk read: a join at view distance 8 asks for 289 chunks in one tick. Generation, lighting ([ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md)) and saving ([ADR-2953](ADR-2953-chunks-are-saved-beside-the-ticks.md)) no longer make a tick wait.

## Decision

Where a world does work beside its ticks, a tick asks for the chunks that entered memory, nearest to a player first, in batches that run on the chunk threads. At the end of a later tick the kernel applies the batches that are read, in chunk position order. A copy of a template reads its template the same way.

- A position has at most one read under way. A chunk that left memory meanwhile drops the result.
- A write of a plugin to a chunk that is being read waits for it, and the chunk does not leave before the write is applied.
- A save that cannot wait (`save-world`, a backup, an unload of a world, the stop) first reads, on the tick, the chunks that writes or entities wait for.
- A world that unloads waits for the reads under way before its storage closes.
- When a read is done depends on the clock, so a recording notes the chunks that each tick applied, and a replay reads them in that tick. The magic of the replay file is `OREWRPL5`.

## Consequences

A stored chunk reaches a player one or more ticks after it is asked for. The reads share the chunk threads with generation and lighting, so in a world that also generates they wait behind the steps that are out, which the window of [ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md) bounds.
