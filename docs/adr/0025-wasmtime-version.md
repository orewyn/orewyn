# 0025. Wasmtime 51.0.2

Status: superseded by 0287

## Context

The milestone says to pin Wasmtime to the latest stable release and to record the version. On 2026-12-20 crates.io has `52.0.0-rc.1` (a release candidate), `51.0.2` (2026-12-17) and `50.0.5`. Wasmtime ships a major version each month; the 51 line is the latest stable.

## Decision

- `wasmtime = "=51.0.2"` with default features off and `runtime`, `cranelift`, `component-model`, `pooling-allocator`, `std` on. The version is exact, so an upgrade is a deliberate commit.
- Guest crates use `wit-bindgen` 0.64.1, which `cargo xtask contracts` also uses (through `wit-bindgen-rust`) to write the guest bindings.
- `wit-parser` reads the contracts; its version follows the one that Wasmtime 51 uses.
- Plugins compile to the `wasm32-wasip2` target. The toolchain file lists it.
- Wasmtime 51 has its own `wasmtime::Error` type, so `orewyn-host` uses `wasmtime::Result`.

## Consequences

An upgrade changes `orewyn-host` and the generator together. Wasmtime's own tests cover its API; ours cover the limits we set on it.
