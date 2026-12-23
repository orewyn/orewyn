# Contracts

Preview: this API changes before 0.7.3.

A contract is a typed interface between plugins, written in WIT. One plugin provides it, others call it, and a call returns a `Result` because the provider can be off, can trap, or can refuse ([contracts design](../../design/plugins.md)).

## Define one

A plugin that defines its own contract keeps the WIT in its crate and names the file in `Cargo.toml`:

```toml
[package.metadata.orewyn]
wit = "wit"
```

`cargo orewyn build` generates the bindings from the plugin's WIT with the same generator as the platform contracts ([ADR 0089](../../adr/0089-plugin-defined-contracts.md)) and checks the contract rules (versioned names, exclusive or shared, no resources). The host registers a contract that no built-in plugin knows ([ADR 0094](../../adr/0094-dynamic-contracts-in-the-host.md)).

## Provide one

```rust,ignore
// templates/contract/provider/src/lib.rs
#[orewyn::provides("acme:template/greeter@1.0")]
impl Provider { ... }
```

The manifest lists the contract under `[plugin.provides]`; `#[orewyn::provides]` checks it.

## Call one

```rust,ignore
// templates/contract/consumer/src/lib.rs
orewyn::contract!("acme:template/greeter@1.0");
```

`orewyn::contract!("vendor:pkg/iface@1.0" as name)` gives the module another name; use it when two contracts have the same interface name, such as the two test engine contracts (both are `api`). The macro checks that the consumer's manifest `requires` the contract or lists it under `optional`. Every call returns `Result<T, Error>`. A decide handler (an event handler that returns decisions) may call only read-only contracts, and no function of a plugin-defined contract is read-only. Call it from a system (`#[orewyn::tick]`) and keep the answer in the plugin's state, as the consumer in the template does. A system runs only for a plugin that declares a query in its manifest.

Write a fallback for an optional contract: when the provider is disabled, the call returns an error, and the consumer carries on.

```rust
use orewyn::prelude::*;

fn greeting(call: Result<String, String>) -> String {
    orewyn::contracts::call(call).unwrap_or_else(|_| "hello".to_owned())
}
# assert_eq!(greeting(Err("off".into())), "hello");
```
