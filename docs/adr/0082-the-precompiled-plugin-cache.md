# 0082. The precompiled cache is Wasmtime's own, with the `cache` feature

Status: accepted

## Context

Compiling a component takes much longer than loading its machine code. A reload must compile off the tick thread, and a start of many plugins should not compile each time. `Component::deserialize` is `unsafe`, and orewyn forbids `unsafe`. The owner said: use Wasmtime's own compilation cache; if it fails the cache tests, stop and ask.

## Decision

- Enable the `cache` feature of `wasmtime` 51.0.2 (it adds `wasmtime-internal-cache` and its small dependency set; [ADR 0009](0009-dependencies.md)). In 51 `Component::new` goes through the cache. No `unsafe` in orewyn.
- `plugins.cache-dir` (default `cache/plugins`; empty turns the cache off) is the cache directory. The key covers the package bytes, the Wasmtime version and the engine configuration.
- The host tells a hit from a miss by a fingerprint of the cache entries before and after `Component::new`, and logs `package loaded from the cache, nothing compiled` or `package compiled and cached`. Usage statistics files do not count.
- A corrupt entry is ignored by Wasmtime, which compiles again and rewrites it. A directory that cannot be created or written logs a warning and the instance runs without the cache.
- The guide states that the directory holds native code and must be writable only by the instance's user.

## Consequences

The cache tests (second start compiles nothing, asserted on the log because start times differ less than a loaded machine varies; a changed package compiles again; a corrupt entry is recompiled; an unwritable directory warns) pass on Wasmtime 51, so the `unsafe` question is closed. Wasmtime cleans old entries with its own worker.
