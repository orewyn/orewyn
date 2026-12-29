<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::plugin::contracts (crate `orewyn-contracts`)

Purpose: the Rust side of the WIT contracts. The build script writes one trait, one guard that checks handles, one adapter for native providers and one proxy for WebAssembly providers for each contract, as the module `generated` ([ADR-2599](../../../../docs/adr/ADR-2599-generated-contract-code-is-built.md)). The registry holds one `Arc<dyn Trait>` for each contract, and a caller cannot tell a native provider from a WebAssembly one.

Public API: `Registry`, `Value`, `Handle`, `HandleCheck`, `ContractError`, `RegistryError`, `DynContract`, `CONTRACTS`, and the generated modules (`generated::<package>_<interface>`).

Must not depend on: `orewyn::protocol`.

`ContractInfo::functions` marks each function routable or not.
