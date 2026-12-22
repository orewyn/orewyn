# 0185. Example configurations live in `examples/` and a test starts them

Status: accepted

## Context

Admins need configs to copy. A config in a document drifts from the code: unknown keys, missing permissions and renamed plugins stop an instance from starting.

## Decision

Each example is a directory of `examples/` with a `loam.toml` and a `README.md`, run from inside that directory, so that what it writes stays there. `crates/loam-server/tests/examples.rs` starts every one with the packages that its README names, and fails when a plugin does not run or the index in `examples/README.md` misses a directory. The former `docs/examples/example-plugins.toml` is now `examples/example-plugins/loam.toml`.

## Consequences

A new example needs no test code. An example that needs a key or plugin that changes must change in the same commit.
