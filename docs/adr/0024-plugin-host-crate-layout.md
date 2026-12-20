# 0024. Crate layout for the plugin host

Status: accepted

## Context

Milestone 0.0.2 adds plugins, a kernel and neutral types. [ADR 0002](0002-workspace-layout.md) says a new crate needs an ADR, and [ADR 0006](0006-one-protocol-variant-behind-the-edge.md) says only the edge and the protocol crate know Java packets. The owner approved the layout of the 0.0.2 prompt.

## Decision

Six crates join the workspace:

| Crate | Purpose |
|---|---|
| `loam-model` | Neutral types that the edge and the kernel share: text, status, player profile, the edge link |
| `loam-kernel` | Store, tick loop, event queue, queries and write grants, plugin scheduler |
| `loam-plugin` | Manifest, IDs, toggles, dependency graph, permissions |
| `loam-host` | The Wasmtime host: load, link, isolate, time-limit |
| `loam-contracts` | Generated contract traits, adapters and proxies, and the contract registry |
| `loam-guest` | Generated guest bindings for the test plugins; not an SDK |

Wasmtime appears only in `loam-host`. `cargo xtask check` reads `cargo metadata` and fails when a rule breaks (`xtask/src/layering/`):

- Only `loam-protocol`, `loam-edge`, `loam-server`, `loam-testclient` and `xtask` reach `loam-protocol`.
- `loam-model`, `loam-kernel` and `loam-plugin` do not reach Wasmtime.
- `loam-kernel` and `loam-host` do not reach `loam-edge`.
- `loam-guest` depends on no other Loam crate, and a plugin under `plugins/` depends on `loam-guest` only.

The kernel never calls Wasmtime. It runs plugins through the `PluginInstance` trait, which `loam-host` implements for WebAssembly and first-party code implements for native foundations.

## Consequences

The rules are code, not prose. A plugin author, the kernel and the edge each see only the types they need. `loam-host` is the only crate that must change when Wasmtime does.
