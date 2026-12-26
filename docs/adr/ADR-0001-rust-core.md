# ADR-0001. Write the core in safe Rust

## Context

The core handles untrusted network input from many clients at once.

## Decision

Write the core in safe Rust, on the stable toolchain pinned in `rust-toolchain.toml`, with edition 2024 and a Cargo workspace using resolver 3. Crates forbid unsafe code; `orewyn-shared` denies it instead, because generated guest bindings contain it.

## Consequences

Memory safety and data-race freedom come from the compiler, and network decoding can be fuzzed without memory errors hiding bugs. Contributors need Rust knowledge.
