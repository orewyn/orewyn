# i0456. xxhash-rust is excepted from the licence list

Status: accepted

## Context

The LZ4 and linear region formats store xxHash checksums. [xxhash-rust](https://crates.io/crates/xxhash-rust) computes them. It is under the Boost Software License, which [`deny.toml`](../../deny.toml) does not allow, so `cargo deny check licenses` failed.

## Decision

`deny.toml` excepts `xxhash-rust` alone, as it does the crates of [ADR 0690](0690-the-console-is-a-line-editor.md). The licence is permissive and asks for no notice with a binary. Replacing the crate would change working storage code for no gain to a user.

## Consequences

`cargo deny check licenses` passes. Another crate under the Boost Software License still fails it.
