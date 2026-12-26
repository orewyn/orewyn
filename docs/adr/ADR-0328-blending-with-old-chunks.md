# ADR-0328. New terrain blends with old chunks inside the generator

## Context

Without blending, new chunks next to terrain from an older version end in cliffs and cut biomes.

## Decision

- Blending is the generator's work. The storage says which stored chunks are old (`WorldStorage::old_chunk`), those that hold `blending_data`, and the kernel hands it to the generator when a world is made (`WorldGenerator::use_storage`). Both default to nothing.
- The surface heights that blending computes for an old chunk go to the storage (`WorldStorage::keep_blending_heights`), which writes them into `blending_data` when the chunk is next saved.
- `blending_data` is read from world files, so its sections must lie in the dimension, or the chunk is refused. The input is bounded by that check and by the chunk size limit of the Anvil reader.

## Consequences

A generator's output depends on the old chunks in storage. A generator that does not blend leaves seams next to them.
