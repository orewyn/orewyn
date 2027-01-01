# ADR-3284. Random picks test a bit before they read a block

## Context

Random ticks pick 3 blocks in each section that holds a block that they reach, some thousands each tick for the 441 chunks of one player's simulation distance. Reading the block of a pick is a walk through the chunk, its section and its palette, which mostly misses the CPU caches: on 4 shared cores, random ticks of a vanilla world took about 9 ms of every tick, most of the budget of 10 ms.

## Decision

Beside the count of reached blocks of each section, the chunk keeps a bit for each block of a section that has one. A pick whose bit is clear is done. The bits follow each block change, as the counts do, and are looked up again after each random tick, so which blocks tick and in which order does not change.

## Consequences

- A section with a reached block costs 512 bytes, about 1 MiB for one player's simulation distance.
- The bits are made with the counts, by reading every block of the section once, when random ticks first reach a chunk and after its blocks were replaced.
