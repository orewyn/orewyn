# ADR-2924. A save shares the chunk and writes its NBT from the model

## Context

A save copied each changed chunk to write the scheduled ticks and falling blocks into the copy, built an NBT tree of it and allocated a new buffer at each step: about 1,050 allocations and 800 KB for each flat chunk.

## Decision

The kernel hands storage the chunk that the world shares, with what the world holds beside it (`Saving`, `WorldStorage::save_shared`). The default copies, for a storage that keeps chunks. Anvil keeps the small keys of a chunk as a tree and writes sections, ticks, heightmaps and block entities as NBT straight from the model, into buffers that the next chunk reuses. `ChunkCodec::encode` reads those bytes back into a tree, so there is one writer.

## Consequences

The bytes are those of the tree before. A format that changes the tree, as Slime does, decodes the bytes once more. A key that the opaque part shares with a part written from the model is dropped from the opaque part.
