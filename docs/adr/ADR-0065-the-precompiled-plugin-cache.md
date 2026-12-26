# ADR-0065. Cache compiled plugins with Wasmtime's own cache

## Context

Compiling a component takes much longer than loading machine code, and `Component::deserialize` is `unsafe`.

## Decision

- Use the `cache` feature of Wasmtime.
- `plugins.cache-dir` (default `cache/plugins`; empty turns the cache off) is the directory.
- A corrupt entry is compiled again. A directory that cannot be created or written logs a warning, and the instance runs without the cache.
- The log says whether a package was loaded from the cache or compiled.

## Consequences

The directory holds native code and must be writable only by the instance's user.
