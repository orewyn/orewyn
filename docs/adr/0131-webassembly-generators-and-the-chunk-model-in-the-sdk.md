# 0131. WebAssembly generators, and the chunk model in the SDK

Status: accepted (numbered 0122 until ADR 0126 made numbers unique)

## Context

The overworld milestone asks for `example:flat`, a world generator written with the SDK and run as WebAssembly, that replaces a native generator by config alone. The kernel's chunk manager calls the typed trait `WorldGenerator` of `orewyn-world` ([ADR 0115](0115-chunk-loading-tickets-and-pool-jobs.md)), on pool threads. A WebAssembly plugin implements the contract `orewyn:world-gen/api`, which carries chunks as bytes. Three things were missing: a plugin that can read and write those bytes, a bridge from the contract to the trait, and a way to name a plugin in `generator`.

## Decision

- `orewyn-world` is `no_std` with `alloc`. Its one reader of data, `BlockRegistry::from_report` (it uses `serde_json`), sits behind the default feature `report`; the SDK turns it off. Plugins are `no_std` and have no WASI imports, so the chunk model could not run in one otherwise.
- The SDK re-exports the crate as `orewyn::chunks`. A plugin depends on the SDK only ([ADR 0085](0085-the-sdk-crate-layout-and-the-orewyn-crate-name.md)), so this is the way it gets `Chunk`, the codec, `StatusPlan` and the status and heightmap types.
- `orewyn::plugin::host::WasmGenerator` implements `WorldGenerator` over the registry's `orewyn:world-gen/api` provider. The server makes one for each plugin ID that a world names in `generator` and that no native provider claims. `Host::start` and `Host::headless` bind it to the registry once the plugins have loaded, and refuse to start if the plugin is not the provider, with a message that names the plugin and the contract.
- The bridge issues the world's handle with `SharedHandles::ensure_world` and encodes the chunk, the neighbours and the plan as in `orewyn_shared::world::codec`, so a WebAssembly generator and a native one see the same inputs.
- `ponytail:` a plugin has one copy, so the contract answers `Busy` to a second pool job. The bridge sleeps 250 microseconds and tries again, up to about five seconds, so WebAssembly generation is one chunk at a time. Upgrade path: one copy of the generator for each pool worker. The spawn point of a WebAssembly generator is not asked before the plugins load, so a world with such a generator needs `spawn` in the config until the host asks after the load. Storage and lighting are native only for now; the same bridge applies to them.
- `example:flat` lives in `plugins/example/flat`, outside the plugin workspace, because it needs `cargo orewyn build` (bindings for an engine contract). `cargo xtask plugins` builds it.

## Consequences

A generator can be written in Rust on the SDK without the host, and replaced by config. The chunk model keeps no I/O and no threads, so being `no_std` costs nothing else. Pool jobs wait on one plugin copy, which is the first thing to fix when a WebAssembly generator has to be fast.
