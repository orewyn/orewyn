# ADR-0240. The vanilla mobs and their shared behaviours are a native module

## Context

Breeding, growth, taming, following, panic, leashing and anger are used by most vanilla mobs, and the workspace has no crate to spare for a shared library and mob plugins ([ADR-0312](ADR-0312-four-crates.md)).

## Decision

- The vanilla mobs are the module `orewyn::vanilla::mobs`, each mob one small module in it.
- The shared behaviours are its submodule `behaviour`, with one module for each behaviour and a documented API. A mob uses `behaviour`; `behaviour` never names a mob, and what differs between mobs is a parameter.
- The mobs are native code, like `vanilla:blocks`, not WebAssembly plugins. Each has the ID `vanilla:mobs/<name>`, and the toggles of `vanilla:mobs` and of each child apply.
- The vanilla module knows neither the kernel nor the plugin host.
- `orewyn::mobs` of the SDK is the way for third-party mobs, which are WebAssembly plugins.
- `cargo xtask check` holds both borders with its module layering rules.

## Consequences

- A change to a vanilla mob needs a new build and a restart; it cannot be hot reloaded, and a panic in one is not isolated as a trap in a plugin is.
- A third-party plugin cannot use the shared behaviours.
