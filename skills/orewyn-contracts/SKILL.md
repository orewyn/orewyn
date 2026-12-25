---
name: orewyn-contracts
description: Use when an orewyn plugin defines, provides or calls a contract: plugin-defined WIT, versions, requires and optional, handling unavailable and busy, routable functions at world scope, and contracts that a whole cluster shares.
---
Preview: this API changes before 0.7.3.

# Define, provide and call a contract

A contract is a typed interface between plugins, written in WIT. Every call returns a `Result`: the provider can be off, busy or refuse.

## Steps

1. Write the WIT in `wit/` and name it in `Cargo.toml` under `[package.metadata.orewyn]`.
2. Mark the interface `orewyn:contract exclusive` (one provider) or `orewyn:contract shared`. Not `engine`: that is for the core.
3. Provide it with `#[orewyn::provides("pkg/iface@1.0")]`, and list it under `provides`.
4. Call it with `orewyn::contract!`, and list it under `requires` (the plugin cannot work without it) or `optional` (it loads without).
5. Write a fallback for `optional`, and test both cases.

```rust,ignore
// skills/orewyn-contracts/examples/greetings/provider/src/lib.rs
#[orewyn::provides("acme:greetings/greeter@1.0")]
impl Provider {
```

```rust,ignore
// skills/orewyn-contracts/examples/greetings/consumer/src/lib.rs
orewyn::contract!("acme:greetings/greeter@1.0");
```

```toml manifest
[[plugin]]
id = "acme:greetings-consumer"
version = "0.1.0"
kind = "extension"

[plugin.optional]
"acme:greetings/greeter" = "^1"
```

## Cluster scope

For state that every game instance shares. The provider is a normal provider whose manifest has `roles = ["service"]`; it runs on the service instance. The caller does not use `orewyn::contract!` or `requires`: it lists `cluster-services = ["acme:greetings/greeter"]` under `[plugin.permissions]`, needs a `world-plugin` or `scoped-plugin` crate, calls `ctx.cluster_call(contract, function, &[Plain::..])` outside decide, and reads `&orewyn::cluster::Answer` in `#[orewyn::cluster_done]` in a later tick. No handles cross: name players by UUID. `ClusterError::Unavailable` did not run; `Lost` may have run, so repeat only what is safe twice. At most 256 KiB, 16 calls open.

## Rules

- A decide handler calls only read-only contracts, and no function of a plugin-defined contract is read only. Call from a `#[orewyn::tick]` system and keep the answer. A system runs only for a plugin that declares a query.
- Handle the error as a value: `orewyn::contracts::call(...)` turns "unavailable" (provider off) and "busy" (the provider is in a call) into an `Error`; never unwrap it.
- A plugin cannot both provide and require one contract: that is a cycle and the start stops.
- Two contracts with the same interface name need `orewyn::contract!("...@1.0" as name)`.
- At world scope a provider needs every function routable: a parameter that is a host handle of a world (`player-handle`, `world-handle`), so the call reaches the copy of that world. See `orewyn-scopes`.
- Plugin-defined contracts register as exclusive today.

## Does not cover

Engine contracts: `orewyn-foundation`. Tests: `orewyn-testing` (load the provider with `.sibling`). Docs: [contracts guide](../../docs/guides/sdk/contracts.md), [plugins design](../../docs/design/plugins.md).
