# ADR-0023. Pin Wasmtime to an exact version

## Context

Wasmtime ships a major version each month.

## Decision

- The Wasmtime version is exact (`=`), so an upgrade is a deliberate commit. Default features are off, and `runtime`, `cranelift`, `component-model`, `pooling-allocator` and `std` are on.
- Guest crates use `wit-bindgen`, and `cargo xtask contracts` writes the guest bindings with `wit-bindgen-rust` of the same version.
- `wit-parser` follows the version that Wasmtime uses.
- Plugins compile to the `wasm32-wasip2` target, which the toolchain file lists.

## Consequences

An upgrade changes the host and the generator together.
