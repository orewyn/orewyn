<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::plugin::contracts

Purpose: the Rust side of the WIT contracts. `cargo xtask contracts` writes one trait, one guard that checks handles, one adapter for native providers and one proxy for WebAssembly providers for each contract into `src/generated/`. The registry holds one `Arc<dyn Trait>` for each contract, and a caller cannot tell a native provider from a WebAssembly one.

Public API: `Registry`, `Value`, `Handle`, `HandleCheck`, `ContractError`, `RegistryError`, `DynContract`, `CONTRACTS`, and the generated modules (`generated::<package>_<interface>`).

Must not depend on: `orewyn::protocol`.

Since 0.0.3: `ContractInfo::functions` marks each function routable or not, and `ContractError::UnavailableInWorld`.
