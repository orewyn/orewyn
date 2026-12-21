# 0085. The SDK crates, and the crate that plugins call `loam`

Status: accepted

## Context

Milestone 0.0.8 adds a Rust SDK for third-party plugins. The layout of the workspace is a decision of the owner, who approved the crates and paths below on 2026-12-20 ([milestone 0.0.8](../milestones/0.0.8.md)). `loam-guest` holds guest bindings for Loam's own test plugins and is not an API to write against ([ADR 0028](0028-contract-generator-output.md)).

## Decision

| Crate or path | Purpose |
|---|---|
| `crates/loam-sdk` | The guest SDK over `loam-guest`. Package `loam-sdk`, library `loam`, so plugin code reads `use loam::prelude::*`. |
| `crates/loam-sdk-macros` | `#[loam::plugin]`, the handler attributes, `text!` and `contract!`. |
| `crates/loam-sdk-test` | The test harness: a real core in one process, simulated players, the scope comparison. |
| `crates/loam-witgen` | The contract generator, moved out of `xtask` ([ADR 0088](0088-the-contract-generator-is-a-crate.md)). |
| `crates/cargo-loam` | The cargo subcommand ([ADR 0087](0087-cargo-loam-and-its-three-commands.md)). |
| `templates/` | Three templates and the broken example. Outside the workspace, like `plugins/`. |

Dependency rules, checked by `cargo xtask check` from `cargo metadata`:

- `loam-sdk`, `loam-sdk-macros` and every template depend on no host crate. `loam-sdk` depends on `loam-guest`.
- `loam-sdk-test` has no direct dependency on `loam-protocol`. It observes through the neutral methods of `loam-testclient`, as `loam-bench` does.
- `cargo-loam` depends on neither `loam-protocol` nor Wasmtime.

The SDK crates are not published. Plugins use git dependencies on the Loam repository, pinned by `rev` ([ADR 0093](0093-the-sdk-is-a-preview.md)).

## Consequences

A plugin developer writes `loam::` and never sees `loam_sdk`. The workspace grows by five crates; the layering check grows by the rules above.
