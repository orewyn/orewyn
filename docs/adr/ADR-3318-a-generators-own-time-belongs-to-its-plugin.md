# ADR-3318. A generator's own time belongs to its plugin

## Context

A chunk of a plugin generator costs more processor time than the same generator compiled as native code. Only some of that is Orewyn's to save, and a target in milliseconds holds on one machine only.

## Decision

- Orewyn owns what it adds to a chunk: the calls, the encoding and copying at the boundary, and its own work on the chunk. The time of the generator's code belongs to the plugin.
- Epoch checks stay on in every plugin. They stop a plugin that does not return.
- `cargo orewyn build` does not run `wasm-opt`, and the engine does not turn on the inlining of Cranelift.
- A target for processor time is a ratio to a named build, with both builds measured on one machine in one sitting.

## Consequences

- A generator in a plugin stays slower than the same code compiled natively.
- A generator pays for an epoch check in each function and loop, so fewer calls and loops in its hot paths make it faster.
- A plugin author who wants `wasm-opt` runs it.
