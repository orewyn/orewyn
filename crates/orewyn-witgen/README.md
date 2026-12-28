<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-witgen

Purpose: the contract generator. It reads WIT and writes the Rust text of contracts (traits, adapters, proxies) and the guest bindings of a plugin with its own WIT. Nothing that it writes is committed ([ADR-2599](../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).

- The build script of `orewyn-contracts` runs it on the platform's `wit/`.
- `cargo orewyn build` runs it on a plugin's own `wit/` ([ADR-0071](../../docs/adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

`orewyn` re-exports it as `tools::witgen`. These rules hold for every WIT it reads: each function returns `result<_, string>`, arguments use host handles, plugins export no resources.

Must not depend on: any other orewyn crate.
