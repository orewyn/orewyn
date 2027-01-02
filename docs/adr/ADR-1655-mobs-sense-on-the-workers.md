# ADR-1655. Mobs sense on the workers

## Context

Plugins alone run the mobs ([ADR-1536](ADR-1536-plugins-alone-run-the-mobs.md)) and choose for a world in one call on one thread. Before that call the tick thread made the senses of each mob, and each mob read every other mob of a crowded world for those of other types near it.

## Decision

- The senses of each mob, with the mobs of other types and the loose items near it, are made through `Pool::map_paced` from the world as it stands. The tick thread adds what only it knows: notes, jukeboxes and riders.
- The living mobs that a mob can be told of are listed by type, so a mob does not read the mobs of its own type.
- Only the nearest that a mob is told are put in order. What it is told does not change.

## Consequences

- A herd of one type is often too cheap to share, and stays on the tick thread.
- A crowd of several types still reads, for each mob, every mob of another type within range. The upgrade path is the index of entities by chunk.
- The plugin call stays on one thread, so the step `native_mobs` cannot reach the target of [#1516](https://github.com/orewyn/orewyn/issues/1516) by this alone.
