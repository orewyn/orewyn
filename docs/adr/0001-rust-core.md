# 0001. Write the core in Rust

Status: accepted

## Context

orewyn is a Minecraft server platform written from scratch. The core accepts and authenticates clients, and plugins grow on it. The core handles untrusted network input from many clients at once.

## Decision

Write the core in safe Rust, on the stable toolchain pinned in `rust-toolchain.toml`, with edition 2024 and a Cargo workspace using resolver 3. Every crate forbids unsafe code.

## Consequences

Memory safety and data-race freedom come from the compiler. Network decoding can be fuzzed without memory errors hiding bugs. Contributors need Rust knowledge.
