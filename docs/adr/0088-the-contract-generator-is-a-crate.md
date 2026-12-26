# 0088. The contract generator is the crate `orewyn-witgen`

Status: accepted

## Context

The contract generator lived in `xtask` since the instance plugins milestone ([ADR 0028](0028-contract-generator-output.md)). `cargo orewyn build` needs it as a library to generate the bindings of a plugin's own WIT.

## Decision

- The generator moves to `crates/orewyn/src/tools/witgen`: the WIT model and its rules, the Rust text of contracts, and the guest bindings of one world. `xtask contracts` calls it and keeps the file writing and the `--check`.
- The output for the platform's `wit/` does not change; `cargo xtask contracts --check` proves it.
- `orewyn-witgen` depends on no runtime crate.

## Consequences

The rules of the instance plugins milestone (every function returns a `result`, arguments use host handles, plugins export no resources) apply to a plugin's WIT without a second implementation.
