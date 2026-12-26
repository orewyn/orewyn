# ADR-0584. Plugin generators get their world and time to search

## Context

A generator needs more than the seed to know a world's preset and whether it has structures, and searches do not fit in the 20 ms hard deadline.

## Decision

- `orewyn:world-gen` 0.2 passes `about` to every function: the world's ID, seed, dimension type, `structures` setting and preset.
- Every function of both interfaces is pure, so a spare copy answers it with the deadline of a job.
- A plugin generator is `slow`: a typed `/locate` or `/place structure` runs on a thread, and RCON waits for its answer. In a function the command runs at once.
- `/place structure` asks `place-area` first, then gives `place` a copy of the loaded chunks of that area (at most 1024). A replay takes each step when the recording did.
- `host:old-chunks/read` also takes blending heights back for storage to save (`keep-heights`).

## Consequences

A plugin with state hooks keeps one copy and the hard deadline. A function or a command block that places or locates holds up its tick.
