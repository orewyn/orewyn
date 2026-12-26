# ADR-0193. Wasmtime is pinned and heavy dependencies are built in one copy

## Context

When Wasmtime and our own code ask for different versions or back ends of a library, a build compiles it twice.

## Decision

- `wasmtime = "=52.0.1"`, an exact version, so an upgrade is a deliberate commit. Default features are off; `runtime`, `cranelift`, `component-model`, `pooling-allocator` and `std` are on.
- The toolchain is Rust 1.98.0 and lists the `wasm32-wasip2` target, to which plugins compile.
- Guest crates and `cargo xtask contracts` use `wit-bindgen` 0.64.1.
- A Wasmtime upgrade moves `wasmparser` and `wit-parser` to the version that Wasmtime uses, in the same commit.
- `zstd` is 0.14, the version Wasmtime uses.
- `sqlx` uses `tls-rustls-aws-lc-rs`, so database TLS runs on the same library as the rest of the instance and `ring` is not built.
