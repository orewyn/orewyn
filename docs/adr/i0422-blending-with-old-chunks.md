# i0422. New terrain blends with old chunks inside the generator

Status: accepted

## Context

A world that an older version generated has terrain that the current generator would not make. Without blending, new chunks next to it end in cliffs and cut biomes. Vanilla marks old chunks with `blending_data` and, for each new chunk, builds a `Blender` from the old chunks within 7 chunks. It pulls the terrain offset and the density towards the old terrain, takes old biomes a little into new chunks and keeps carvers away from old blocks.

orewyn's generator takes a chunk from `empty` to `features` in one step with no neighbours. A status plan that loads 225 neighbours for every chunk of every world would be far too costly.

## Decision

- The storage says which stored chunks are old (`WorldStorage::old_chunk`), and the kernel hands it to the generator when a world is made (`WorldGenerator::use_storage`). Both default to nothing.
- `vanilla:overworld` reads old chunks as it needs them and keeps a generator of its own, with its own caches, for each world with a storage. Its density functions compile with their blend functions, which read the blender of the chunk that the thread generates. A generator of a world without a storage is unchanged.
- An old chunk is never decorated again: decoration of the chunks around it reads its stored blocks.

## Consequences

- Terrain next to an upgraded world matches vanilla's in every block and biome, which `anvil_blending_parity` checks.
- A generator now reads the storage, so its output depends on the old chunks there. It stays the same on any worker, since a stored old chunk is not generated again.
- A world with a storage looks up the chunks within 7 chunks of each chunk that it generates, once each.
- Not as vanilla:
  - A chunk that the old version left half made is generated again, and blends with nothing of its own; vanilla keeps its terrain and counts it as old.
  - The surface heights of an old chunk are not saved in its `blending_data`, so a player who digs the edge of an old chunk changes how chunks generated later meet it.
  - Fluids and leaves at the border are not ticked after generation.
  - Structures of new chunks are placed by the current generator, also next to old chunks.
  - Plugin generators and temporary copies of a template do not blend.
