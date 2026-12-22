# 0119. Biomes are stored for each block

Status: accepted

## Context

The milestone prompt and the first chunk model held 64 biomes (4 by 4 by 4) for each chunk section. The chunk NBT that the vanilla 26.4.1 server writes has 4096 entries: the biome data of every palette in 3,000 recorded sections has the length of 4096 entries (64 longs for 1 bit, 128 for 2 or 4 bits, 196 for 5 or 6). The server's `Strategy` classes confirm it: `createForBiomes` has 4 bits for each axis (4096 entries) and linear palettes up to 4 bits and hash palettes up to 8 bits, while `createForNoiseBiomes` (64 entries, linear up to 3 bits) is used only while a chunk is generated. A recorded `level_chunk_with_light` from the vanilla server parses exactly with 4096 biomes and a `fluid count` short after the block count in each chunk section.

## Decision

The chunk model, the contract bytes, the edge and the test client store and send 4096 biomes for each chunk section, with vanilla's rules for the final biome container. `biome_index` is `block_index`. A generator still works on noise biomes at 4 by 4 by 4 inside its own code and writes block biomes into the chunk. The reference chunks and Anvil keep the same layout.

## Consequences

Chunks are larger in memory by up to 4 KiB for each chunk section when the biomes vary (a single value stays one entry). The edge copies the container as before. Generators (track B) resolve a biome for each block, as vanilla does.
