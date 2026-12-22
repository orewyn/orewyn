# 0222. Vanilla tables are read once and shared, and chunks are kept packed

Status: accepted

## Context

An instance with the default vanilla world used 112 MB before a player joined, and 250 MB with nine players at view distance 8. A heap profile showed that the 361 loaded chunks were 18 MB of the 127 MB in use. The rest did not grow with the world at all:

- The block registry kept every state's properties as its own list of owned texts, 11.5 MB, and it was copied: one for the server, one for the Anvil codec and one more for each world that Anvil opened.
- Each pool worker owns a generator ([ADR 0125](0125-the-vanilla-overworld-provider.md)). Every generator read the 3.5 MB biome parameter report into a JSON tree of 20 MB, built its own search tree from it (4.5 MB, more than half of it nodes that the build tried and dropped), kept its own copy of every data file as JSON, and cached 512 biome grids of 24.6 KB each. With four workers and the thread that searched the spawn point that was about 90 MB, and it grew with the core count.
- The light report was read into a JSON tree of 48 MB to make a table of 0.2 MB.
- What these reads freed stayed with the allocator, so the resident size was about twice the heap in use.

In a chunk, a generator writes into containers that start as one value (air, a default biome). That value stays in the palette when nothing holds it any more. Every chunk section of the overworld kept 512 bytes or more of biomes for one biome, and a chunk section of one block state kept 2 KiB. Each container also carried a lookup table from value to palette slot that only a write uses.

Region files were opened on first use and never closed: a player who flies far would hold every file it passed.

## Decision

**Data that depends only on the vanilla files is read once for the process, shared, and stored in the form that is used.**

- `BlockRegistry` is a handle on shared tables: a clone costs nothing and never copies. A state's properties are a `Properties` list that states with equal properties share, and each name and value is stored once (37,840 states, 6,496 lists, 238 texts). `StateInfo::pairs` gives them as `(&str, &str)`.
- `loam_vanilla_gen::shared::Shared` holds one value for each key while somebody uses it. The biome source (by report path) and the data files (by folder) go through it, so every generator of every worker uses the same ones. This is the upgrade path that ADR 0125 names. Generators still share no state that changes while chunks generate: the file cache is locked only when a file is first read.
- Reports are read with typed deserialisers, entry by entry, never as a `serde_json::Value` of the whole file.
- The biome search tree keeps only the nodes that the root reaches, a node's children side by side. The order of the children does not change, so a search gives the same biome.
- A cached biome grid is a short list of its biomes and two bytes for each quart: 1.6 KB.
- The generator that searches the spawn point is dropped after the search.

**A chunk is kept in its smallest form.** `PalettedContainer::pack` drops palette entries that nothing uses and moves to the storage that vanilla's rules give for the values that are left. The kernel calls `Chunk::pack` on what a generation step returns, for every generator, native or WebAssembly. A container has no lookup table: a palette has at most 256 entries, and a write looks through it.

**A dimension keeps at most 64 region files open**, and closes the one used longest ago. Every write is synced when it is made, so closing loses nothing.

**The allocator is not tuned in code.** With glibc, `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072` halves the resident size under load for about a tenth more CPU while chunks generate. The server forbids `unsafe`, so it cannot call `mallopt` or `malloc_trim`; the setting is the operator's, and [the run guide](../guides/run.md) names it.

**The gate.** `crates/loam-server/tests/memory_cost.rs` counts, with a counting allocator, the bytes that stay allocated for the tables, for the first and the next generator and for a loaded chunk, and fails over a budget. The figures do not depend on the machine.

## Consequences

Measured on the 4-core machine of [performance.md](../design/performance.md#memory-010), which has the full table: an idle instance with the vanilla world 112 MB to 29 MB; nine players at view distance 8, 250 MB to 92 MB, of which 31 MB is heap in use; a chunk 50 KB to 30 KB; a start on a saved world 193 ms to 85 ms.

A worker more costs 0.4 MB and its caches, not 6 MB and a 20 MB read.

A packed chunk also sends fewer bytes, because the edge copies containers to the wire as they are. The palette of a generated chunk section is now in order of first use from the lowest block, as it is after a save and a load; a client sees the same blocks and biomes.

`StateInfo::properties` changed type, from `Vec<(String, String)>` to `Properties`. Code that iterates uses `pairs()`.

Shared tables live as long as a generator holds them. A second data directory in one process (tests) gets its own.

What the allocator keeps after a burst of generation is now the largest part of the resident size. The rest of it is the transient memory of the terrain step (17 MB allocated for each chunk), which the terrain work tracks with its own gate.
