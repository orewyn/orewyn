# ADR-2781. A command fills the plugin cache

## Context

The cache of compiled plugins ([ADR-0065](ADR-0065-the-precompiled-plugin-cache.md)) filled only when an instance started, so a new container and every upgrade paid for the compile while nobody could play.

## Decision

- `orewyn compile` compiles every package of a config into `plugins.cache-dir`, as a start would, and ends.
- It fails when there is no usable cache, a package does not compile, or an entry was not written.
- The cache and its rules are those of ADR-0065: the command reads only the WebAssembly of a package, and no precompiled code comes with one.

## Consequences

An entry is bound to the version of Wasmtime and to the processor. A cache that was filled for another one costs the compile again, and nothing else.
