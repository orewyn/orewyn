# ADR-0596. The copies of a plugin share a cache

## Context

The copies of a generator plugin ([ADR-0201](ADR-0201-a-generator-copy-for-each-worker.md)) each have their own memory and compute the same terrain and decorations again. WebAssembly shared memory lacks limits, fuzzing and security fixes in Wasmtime and support in the component model, and a larger step plan does not fit decorations.

## Decision

orewyn keeps one cache for each plugin, which all its copies read and write through the host contract `host:cache/shared` (`orewyn::cache` in the SDK), with the permission `host:cache/use`.

- A value is bytes under a key of at most 256 bytes. The cache holds at most `plugin-limits.shared-cache-mib` (default 256 MiB, 0 to 4096) for each plugin, keys and a fixed cost for each entry included. The value used longest ago goes first. A reload starts an empty cache.
- A copy claims a key that is not there, so that one copy computes it. Another copy waits for it or does other work. A claim ends when the value is put, and at the latest when the call that made it ends, also by a trap or a deadline.
- A wait cannot deadlock. It is refused when the holder of the claim waits, directly or through others, for the asker, and it stops after half of what is left of the call. The asker then computes the value itself.
- A missing value is never an error, so what a plugin does must not depend on it.

## Consequences

A value crosses the boundary as a copy. The memory of the cache is the host's and counts against no copy's `memory-mib`.
