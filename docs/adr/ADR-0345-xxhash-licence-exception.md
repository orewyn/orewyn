# ADR-0345. `xxhash-rust` is excepted from the licence list

## Context

The LZ4 and linear region formats store xxHash checksums. `xxhash-rust` computes them under the Boost Software License, which `deny.toml` does not allow.

## Decision

`deny.toml` excepts `xxhash-rust` alone, as it does the crates of [ADR-0247](ADR-0247-the-console-is-a-line-editor.md). The licence is permissive and asks for no notice with a binary.

## Consequences

Another crate under the Boost Software License still fails `cargo deny check licenses`.
