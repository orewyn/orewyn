# i0422. New terrain blends with old chunks inside the generator

Status: accepted

## Context

A world that an older version generated has terrain that the current generator would not make. Without blending, new chunks next to it end in cliffs and cut biomes. Vanilla marks old chunks with `blending_data` and, for each new chunk, builds a `Blender` from the old chunks within 7 chunks. It pulls the terrain offset and the density towards the old terrain, takes old biomes a little into new chunks and keeps carvers away from old blocks.

orewyn's generator takes a chunk from `empty` to `features` in one step with no neighbours. A status plan that loads 225 neighbours for every chunk of every world would be far too costly.

## Decision

- The storage says which stored chunks are old (`WorldStorage::old_chunk`), and the kernel hands it to the generator when a world is made (`WorldGenerator::use_storage`). Both default to nothing.
- `vanilla:overworld` reads old chunks as it needs them and keeps a generator of its own, with its own caches, for each world with a storage. Its density functions compile with their blend functions, which read the blender of the chunk that the thread generates. A generator of a world without a storage is unchanged.
- A chunk is old if it has `blending_data` and terrain. An old chunk with its features is never decorated again: decoration of the chunks around it reads its stored blocks.
- A chunk that the old version left half made, with terrain and no features, keeps its terrain, is decorated, and keeps its `blending_data`. Where its terrain meets new terrain, the generator gives the chunk scheduled ticks for its fluids and leaves, as `Blender.generateBorderTicks` marks them.
- The surface heights that blending computes for an old chunk go to the storage (`WorldStorage::keep_blending_heights`), which writes them into `blending_data` when the chunk is next saved. A chunk that is never saved again has not changed, so its heights come out the same again.

## Consequences

- Terrain next to an upgraded world matches vanilla's in every block and biome, which `anvil_blending_parity` checks.
- A generator now reads the storage, so its output depends on the old chunks there. It stays the same on any worker, since a stored old chunk is not generated again.
- A chunk that cannot be read for blending is logged and counts as new, so one broken chunk fails alone.
- `blending_data` is read from world files, so its sections must lie in the dimension, or the chunk is refused (the [six questions](../design/security.md#before-you-merge-a-change): the input is bounded by that check and by the chunk size limit of the Anvil reader; the caches hold 512 old chunks and 131,072 positions; it adds no listener, key or packet).
- A world with no region file when it opens does not blend and pays nothing.
- A world with a storage looks up the chunks within 7 chunks of each chunk that it generates, once each.
- Not as vanilla:
  - A half-made chunk that was decorated and saved counts as finished from then on, so what its features put into a chunk beside it is missing if that chunk is generated later.
  - Structures of new chunks are placed by the current generator, also next to old chunks.
  - Plugin generators and temporary copies of a template do not blend.
