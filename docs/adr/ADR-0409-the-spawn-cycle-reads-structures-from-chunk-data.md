# ADR-0409. The spawn cycle reads structures from the data of the chunks

## Context

A structure with `spawn_overrides` spawns its own mobs within its bounds. Only the generator knows structures, and a loaded vanilla world has none of its generator's memory; both have the `structures` key of each chunk, which the kernel keeps unread in `Chunk::opaque`.

## Decision

- The spawning provider decodes `structures` from `Chunk::opaque` into the boxes of each start's pieces and the references of the chunk. The kernel calls it once per chunk, keeps the answer and never reads the NBT itself. The spawn cycle is [ADR-0275](ADR-0275-the-spawn-cycle.md).
- The cycle reads the chunks around the players and those their references name. An answer stays when its chunk unloads.
- The provider applies vanilla's rules: the override's `piece` or `full` box, the 12 blocks that terrain adaptation adds to the full box, and the nether brick rule of the fortress.

## Consequences

- A start whose chunk was not loaded since the instance started is unknown until it is.
- The answers grow with the explored area.
- A world whose generator saves no structure data has no structure spawns.
