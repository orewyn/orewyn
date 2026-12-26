# 0085. The SDK crates, and the crate that plugins call `orewyn`

Status: accepted

## Context

The Rust SDK milestone adds a Rust SDK for third-party plugins. The layout of the workspace is a decision of the owner, who approved the crates and paths below on 2026-12-20 ([the Rust SDK milestone](../milestones/rust-sdk.md)). `orewyn-guest` holds guest bindings for orewyn's own test plugins and is not an API to write against ([ADR 0028](0028-contract-generator-output.md)).

## Decision

| Crate or path | Purpose |
|---|---|
| `crates/orewyn-sdk` | The guest SDK over `orewyn-guest`. Package `orewyn-sdk`, library `orewyn`, so plugin code reads `use orewyn::prelude::*`. |
| `crates/orewyn-macros` | `#[orewyn::plugin]`, the handler attributes, `text!` and `contract!`. |
| `crates/orewyn/src/tools/harness` | The test harness: a real core in one process, simulated players, the scope comparison. |
| `crates/orewyn/src/tools/witgen` | The contract generator, moved out of `xtask` ([ADR 0088](0088-the-contract-generator-is-a-crate.md)). |
| `crates/orewyn/src/bin/cargo-orewyn` | The cargo subcommand ([ADR 0087](0087-cargo-orewyn-and-its-three-commands.md)). |
| `templates/` | Three templates and the broken example. Outside the workspace, like `plugins/`. |

Dependency rules, checked by `cargo xtask check` from `cargo metadata`:

- `orewyn-sdk`, `orewyn-sdk-macros` and every template depend on no host crate. `orewyn-sdk` depends on `orewyn-guest`.
- `orewyn-sdk-test` has no direct dependency on `orewyn-protocol`. It observes through the neutral methods of `orewyn-testclient`, as `orewyn-bench` does.
- `cargo-orewyn` depends on neither `orewyn-protocol` nor Wasmtime.

The SDK crates are not published. Plugins use git dependencies on the orewyn repository, pinned by `rev` ([ADR 0093](0093-the-sdk-is-a-preview.md)).

## Consequences

A plugin developer writes `orewyn::` and never sees `orewyn_sdk`. The workspace grows by five crates; the layering check grows by the rules above.
