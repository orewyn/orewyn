# i0683. The spawn cycle reads structures from the data of the chunks

Status: accepted

## Context

A structure with `spawn_overrides` spawns its own mobs within its bounds, so the spawn cycle ([ADR i0207](i0207-the-spawn-cycle.md)) has to know which structure covers a position. Only the generator knows structures, and a loaded vanilla world has none of its generator's memory. Both have the same thing: the `structures` key of each chunk, which the kernel keeps unread in `Chunk::opaque`.

## Decision

- The spawning provider decodes `structures` from `Chunk::opaque` into the boxes of each start's pieces and the references of the chunk. The kernel calls it once per chunk and keeps the answer; it never reads the NBT itself.
- The cycle reads the chunks around the players, and the chunks that their references name. An answer stays when its chunk unloads.
- The provider applies vanilla's rules: the override's `piece` or `full` box, the 12 blocks that terrain adaptation adds to the full box, and the nether brick rule of the fortress.

## Consequences

- Generated and loaded worlds behave alike, and nothing is written that vanilla would not write.
- A start whose chunk was not loaded since the instance started is unknown until it is. A chunk ticket for it would remove this.
- The answers grow with the explored area, by a few boxes per chunk near a structure.
- A world whose generator saves no structure data has no structure spawns.
