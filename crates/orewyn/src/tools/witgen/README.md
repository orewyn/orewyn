<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::tools::witgen

The contract generator. It reads WIT and writes the Rust text of contracts (traits, adapters, proxies) and the guest bindings of worlds.

- `cargo xtask contracts` runs it on the platform's `wit/`.
- `cargo orewyn build` runs it on a plugin's own `wit/` ([ADR 0089](../../../../../docs/adr/0089-plugin-defined-contracts-and-where-bindings-go.md)).

The rules of 0.0.2 hold for every WIT it reads: each function returns `result<_, string>`, arguments use host handles, plugins export no resources. Moved out of `xtask` in 0.0.8 ([ADR 0088](../../../../../docs/adr/0088-the-contract-generator-is-a-crate.md)).
