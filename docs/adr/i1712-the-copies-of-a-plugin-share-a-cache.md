# i1712. The copies of a plugin share a cache

Status: accepted

## Context

A generator plugin answers `generate` on one copy for each thread that calls it ([ADR 0400](0400-a-generator-copy-for-each-worker.md)), and each copy has its own memory. Decorating one chunk reads the terrain and the earlier decorations of the chunks around it, so copies compute the same values again. Keeping a thread to its tiles ([ADR i1615](i1615-a-chunk-thread-keeps-to-its-tiles.md)) removes only part of that.

Measured with `pregenerate` of 32 by 32 chunks of `fallow:world-gen`, 4 cores, seeds 1 to 5, medians, orewyn 44d89e6:

| Generation threads | CPU ms per chunk | Chunks per second | Peak memory |
|---|---|---|---|
| 1 | 54 | 18.7 | 618 MiB |
| 4 | 190 | 20.3 | 1,774 MiB |

A profile of seed 1 puts the added time in the terrain (33 to 125 CPU seconds), the decorations (8 to 30) and the packing of kept chunks (2 to 7). Reading and parsing the vanilla data is under 3 CPU seconds with 4 threads.

## Decision

orewyn keeps one cache for each plugin, which all its copies read and write through the host contract `host:cache/shared` (`orewyn::cache` in the SDK), with the permission `host:cache/use`.

- A value is bytes under a key of at most 256 bytes. The cache holds at most `plugin-limits.shared-cache-mib` (default 256 MiB, 0 to 4096) for each plugin, keys and a fixed cost for each entry included. The value used longest ago goes first. A reload starts an empty cache.
- A copy claims a key that is not there, so that one copy computes it. Another copy waits for it or does other work. A claim ends when the value is put, and at the latest when the call that made it ends, also by a trap or a deadline.
- A wait cannot deadlock. It is refused when the holder of the claim waits, directly or through others, for the asker, and it stops after half of what is left of the call. The asker then computes the value itself.
- A missing value is never an error, so what a plugin does must not depend on it.

## Alternatives

- **WebAssembly shared memory and threads.** One copy could then generate on every core with no copying of values. Wasmtime's pool of instances refuses shared memory, its limits do not cover it, it is not fuzzed, and Wasmtime issues no security fixes for it ([tier list](https://docs.wasmtime.dev/stability-wasm-proposals.html)). It would also need threads in the guest, which the component model does not have.
- **A larger step plan**, so that the instance keeps the terrain and hands it to the next step as a neighbour. It fits terrain, not the decorations, which write into the chunks around them.

## Consequences

A value crosses the boundary as a copy, and a generator has to write what it keeps as bytes. The copies of a generator share what they compute once the plugin uses the cache; until then nothing changes. The memory of the cache is the host's and counts against no copy's `memory-mib`.
