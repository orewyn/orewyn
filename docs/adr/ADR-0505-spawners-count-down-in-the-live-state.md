# ADR-0505. Spawners count down in the live state of their world

## Context

A spawner counts down every tick while a player is near. Writing the count into its block entity would mark and resend the chunk every tick.

## Decision

- The kernel (`kernel/spawners`) keeps each spawner's place and count in the live state of the world, taken up when a block is set or a chunk is loaded.
- The block entity is the source of the settings. `SpawnerFormat` reads them, so the kernel holds no NBT.
- `Delay` is written when a new delay is drawn, together with the next mob, and viewers are told then.
- The `Spawning` provider says whether a mob may appear (`spawner_allows`).

## Consequences

A spawner loaded again starts the delay that it last drew, not what was left. A world without a spawning provider has spawners that do nothing.
