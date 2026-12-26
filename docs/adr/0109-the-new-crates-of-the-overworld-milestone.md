# 0109. The new crates of the overworld milestone

Status: accepted

## Context

The overworld milestone adds a chunk model, a generator, an Anvil reader and writer, and a light engine. They are built in parallel by separate tracks, and each must be replaceable. The milestone fixes the crates; this ADR records the workspace layout change ([AGENTS.md](../../AGENTS.md) asks for an ADR).

## Decision

| Crate | Purpose | Depends on |
|---|---|---|
| `orewyn-world` | The chunk model, the registries, the byte formats of the contracts and the typed provider traits | nothing of orewyn |
| `orewyn-vanilla-gen` | `vanilla:overworld` | `orewyn-world` |
| `orewyn-anvil` | `vanilla:anvil` and the region file format | `orewyn-world` |
| `orewyn-light` | `vanilla:lighting` | `orewyn-world` |
| `plugins/example/flat` | `example:flat`, a WebAssembly generator on the SDK | the SDK |

- The three native crates depend on `orewyn-world` and on no other new crate. `orewyn` links them. The kernel depends on `orewyn-world` and on the traits, not on the providers.
- `orewyn-world` may not reach `orewyn-protocol` or Wasmtime. The layering check enforces it. The SDK may use `orewyn-world` for the byte formats, because it has no I/O and builds for WebAssembly.

## Consequences

The tracks touch separate crates and rarely conflict. Each crate gets a README and an ADR when its design is decided.
