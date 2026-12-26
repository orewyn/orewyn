# ADR-0229. Falling blocks are kept by the kernel, outside the entity system

## Context

Sand, gravel, concrete powder, anvils and other blocks are entities while they fall ([ADR-0209](ADR-0209-block-events-and-fluid-ticks.md)).

## Decision

- The kernel keeps the falling blocks of each world with its chunks and moves them in the tick step, after random ticks, with vanilla's gravity and drag and the collision of `orewyn:physics/api`.
- `orewyn:block-behaviour/api` says what falls and what a landing does (`land`, `slows_fall`). `vanilla:blocks` holds vanilla's rules.
- A world's physics is the one that it names in `physics`, else `vanilla:physics`. Blocks fall in a world that trusts its clients' moves too.
- A chunk has the falling blocks of its entity list as a typed field (`Chunk::falling`). Storage reads and writes them as vanilla's `minecraft:falling_block` entities and keeps every other entity and field. An entry that is not a readable falling block stays untouched.
- A client is told of a falling block once, with its state and velocity, and moves it by itself until it is removed.

## Consequences

- A falling block moves only down, water currents do not push it, and of the heavy blocks only anvils and stalactites hurt.
- Plugins cannot cancel a fall or a landing.
- A client starts a fall only by changing blocks within reach, and each falling block was a block of a loaded chunk, so their number is bounded by the world.
