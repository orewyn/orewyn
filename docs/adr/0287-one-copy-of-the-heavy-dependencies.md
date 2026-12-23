# 0287. Wasmtime 52, Rust 1.98 and one copy of the heavy dependencies

Status: accepted

## Context

A clean build compiled several libraries twice. Wasmtime 51 pinned `wasmparser`, `wasm-encoder`, `wasm-metadata`, `wit-component` and `wit-parser` 0.263, while the generator, `orewyn-plugin` and `cargo-orewyn` use 0.264. `orewyn-storage` used `zstd` 0.13 and Wasmtime 0.14. `sqlx` used the `ring` TLS provider next to the `aws-lc-rs` provider of `orewyn-link` and `reqwest` ([ADR 0009](0009-dependencies.md)).

## Decision

- `wasmtime = "=52.0.1"`, with the features of [ADR 0025](0025-wasmtime-version.md). It needs Rust 1.98, so the toolchain moves to 1.98.0.
- `zstd` 0.14 in `orewyn-storage`.
- `sqlx` uses `tls-rustls-aws-lc-rs`, so `ring` is no longer built.
- A Wasmtime upgrade moves `wasmparser` and `wit-parser` to the version that Wasmtime uses, in the same commit.

## Consequences

On 4 cores a clean `cargo build --workspace` went from 122 s to 113 s. Database TLS now runs on the same library as the rest of the instance. Rust 1.98 added clippy lints (`chunks_exact_to_as_chunks` among them), which the code now follows.
