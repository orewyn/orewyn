# 0024. Crate layout for the plugin host

Status: accepted

## Context

The instance plugins milestone adds plugins, a kernel and neutral types. [ADR 0002](0002-workspace-layout.md) says a new crate needs an ADR, and [ADR 0006](0006-one-protocol-variant-behind-the-edge.md) says only the edge and the protocol crate know Java packets. The owner approved the layout of the instance plugins prompt.

## Decision

Six crates join the workspace:

| Crate | Purpose |
|---|---|
| `orewyn-model` | Neutral types that the edge and the kernel share: text, status, player profile, the edge link |
| `orewyn-kernel` | Store, tick loop, event queue, queries and write grants, plugin scheduler |
| `orewyn-plugin` | Manifest, IDs, toggles, dependency graph, permissions |
| `orewyn-host` | The Wasmtime host: load, link, isolate, time-limit |
| `orewyn-contracts` | Generated contract traits, adapters and proxies, and the contract registry |
| `orewyn-guest` | Generated guest bindings for the test plugins; not an SDK |

Wasmtime appears only in `orewyn-host`. `cargo xtask check` reads `cargo metadata` and fails when a rule breaks (`crates/orewyn/src/bin/xtask/layering/`):

- Only `orewyn-protocol`, `orewyn-edge`, `orewyn`, `orewyn-testclient` and `xtask` reach `orewyn-protocol`.
- `orewyn-model`, `orewyn-kernel` and `orewyn-plugin` do not reach Wasmtime.
- `orewyn-kernel` and `orewyn-host` do not reach `orewyn-edge`.
- `orewyn-guest` depends on no other orewyn crate, and a plugin under `plugins/` depends on `orewyn-guest` only.

The kernel never calls Wasmtime. It runs plugins through the `PluginInstance` trait, which `orewyn-host` implements for WebAssembly and first-party code implements for native foundations.

## Consequences

The rules are code, not prose. A plugin author, the kernel and the edge each see only the types they need. `orewyn-host` is the only crate that must change when Wasmtime does.
