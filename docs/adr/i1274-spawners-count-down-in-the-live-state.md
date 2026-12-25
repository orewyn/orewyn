# i1274. Spawners count down in the live state of their world

Status: accepted

## Context

A spawner counts down in every tick while a player is near. Its settings are in its block
entity, which generated structures and vanilla worlds bring with them. Writing the count there
in every tick would mark the chunk as changed twenty times a second and resend it. Vanilla
keeps the count in memory and saves it with the chunk.

## Decision

- The kernel (`kernel/spawners`) keeps the place of each spawner and its count in the live
  state of the world, taken up as hives are, when a block is set or a chunk is loaded.
- The block entity is the source of the settings. `SpawnerFormat` reads them, so the kernel
  holds no NBT.
- `Delay` is written when a new delay is drawn, together with the next mob, and the viewers
  are told then.
- Whether a mob may appear is asked of the `Spawning` provider (`spawner_allows`), so the
  spawn rules stay in `vanilla:spawning`.

## Consequences

A chunk changes only when a spawner draws. A spawner that is loaded again after a restart
starts the delay that it last drew, not what was left of it. A world without a spawning
provider has spawners that do nothing.
