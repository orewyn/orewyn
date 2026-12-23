# 0363. Compile the surface rules for what a chunk holds

Status: accepted

## Context

Steps 7 and 8 of [terrain generation speed](../design/terrain-generation-speed.md) and the rest of step 2. After the earlier steps, filling columns was still the largest part of a terrain chunk that is not noise: biome conditions compared names for tens of thousands of blocks, although most chunks have none of the biomes asked for; the aquifer worked out twelve centres again for every block; and it was asked about every block of the sky.

## Decision

- **A chunk's rule tree is compiled for the biomes the chunk has.** A biome condition that names none of them, or all of them, is a constant. A rule behind a false condition is left out, and a sequence of one rule is that rule. This is general, so data packs get it too. Rules draw only from positional random sources, so leaving one out changes no other block.
- **The aquifer keeps the twelve candidate centres of the last anchor cell** and picks the four nearest with a branchless selection over their distances. No explicit SIMD.
- **Above the sea level and the highest sampling height a gap is air**, with no lookup.
- **A chunk buffer holds two-byte places in its own palette** instead of a reference for each block.

Not built:

- **Evaluating a run of equal blocks once.** Conditions read the block's Y, so a run needs each condition to say over which heights its answer holds. The expected gain is small once the biome rules are gone.
- **Cached tunnels.** The carvers are about 3% of a chunk, and a shared cache needs a size limit.
- **The preliminary surface shared with the surface rules and neighbours.**

## Consequences

- A terrain chunk takes 76 M instructions instead of 94 M, and allocates 8.8 MB in 1,900 calls instead of 9.4 MB in 2,700 (seed 1, callgrind and the allocation gate). Wall time went from about 9.7 to about 6.9 ms on a shared 4-core host. All reference chunks are identical.
- A custom `ConditionEvaluator` may answer `constant()`. A wrong answer changes terrain.
- A custom biome lookup that is given `with_chunk_biomes` must only answer with biomes of that list.
