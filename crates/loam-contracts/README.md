# loam-contracts

Purpose: the Rust side of the WIT contracts. `cargo xtask contracts` writes one trait, one adapter for native providers and one proxy for WebAssembly providers for each contract into `src/generated/`. The registry holds one `Arc<dyn Trait>` for each contract, and a caller cannot tell a native provider from a WebAssembly one.

Public API: `Registry`, `Value`, `ContractError`, `DynContract`, and the generated modules.

Must not depend on: `loam-protocol`.
