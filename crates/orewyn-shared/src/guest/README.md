<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn_shared::guest

Purpose: guest bindings for the test plugins: the Rust bindings for each world in `wit/` (generated from `wit/` when the crate is built, [ADR-2599](../../../../docs/adr/ADR-2599-generated-contract-code-is-built.md)), typed slices over columns, a 64 x 64 PNG helper, and a `runtime` feature with the allocator and panic handler that a `no_std` plugin needs. It is not an SDK; the SDK is [`orewyn-sdk`](../../../orewyn-sdk/README.md).

Public API: the generated world modules (one feature for each world; only one world compiles in a build), `columns`, `png`, `state`.

Must not depend on: any other `orewyn-*` crate.

`ping_decisions!` builds a `PingDecision` struct and `ping_batch` for a world module.
