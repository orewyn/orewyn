# Contracts

Preview: this API can still change.

A contract is a typed interface between plugins, written in WIT. One plugin provides it, others call it, and a call returns a `Result` because the provider can be off, can trap, or can refuse ([contracts design](../../design/plugins.md)).

## Define one

A plugin that defines its own contract keeps the WIT in its crate and names the file in `Cargo.toml`:

```toml
[package.metadata.orewyn]
wit = "wit"
```

`cargo orewyn build` generates the bindings from the plugin's WIT with the same generator as the platform contracts ([ADR-0071](../../adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)) and checks the contract rules (versioned names, exclusive or shared, no resources). The host registers a contract that no built-in plugin knows ([ADR-0075](../../adr/ADR-0075-dynamic-contracts-in-the-host.md)). A plugin with bindings of its own is compiled in `target/orewyn/build/<name>`, so that building it does not make cargo compile the SDK and the other plugins of the workspace again.

## Provide one

```rust,ignore
// test/plugins/greeting/provider/src/lib.rs
#[orewyn::provides("example:greeting/greeter@1.0")]
impl Provider { ... }
```

The manifest lists the contract under `[plugin.provides]`; `#[orewyn::provides]` checks it.

## Call one

```rust,ignore
// test/plugins/greeting/consumer/src/lib.rs
orewyn::contract!("example:greeting/greeter@1.0");
```

`orewyn::contract!("vendor:pkg/iface@1.0" as name)` gives the module another name; use it when two contracts have the same interface name, such as the two test engine contracts (both are `api`). The macro checks that the consumer's manifest `requires` the contract or lists it under `optional`. Every call returns `Result<T, Error>`. A decide handler (an event handler that returns decisions) may call only read-only contracts, and no function of a plugin-defined contract is read-only. Call it from a system (`#[orewyn::tick]`) and keep the answer in the plugin's state, as the consumer of the example does.

Write a fallback for an optional contract: when the provider is disabled, the call returns an error, and the consumer carries on.

```rust
use orewyn::prelude::*;

fn greeting(call: Result<String, String>) -> String {
    orewyn::contracts::call(call).unwrap_or_else(|_| "hello".to_owned())
}
# assert_eq!(greeting(Err("off".into())), "hello");
```

## Cluster scope

A contract whose provider keeps state for the whole cluster runs once, on the [service instance](../clusters.md#the-service-instance) ([ADR-0455](../../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)). The provider is written like any other and lists the role in its manifest:

```toml
[[plugin]]
id = "acme:bank"
version = "0.1.0"
roles = ["service"]

[plugin.provides]
"acme:bank/api" = "1.0"
```

The caller runs on a game instance. It asks for the contract, which the admin approves, and does not list it under `requires`:

```toml
[[plugin]]
id = "acme:shop"
version = "0.1.0"

[plugin.permissions]
cluster-services = ["acme:bank/api"]
```

```text
let player = Plain::Str(uuid);
ctx.cluster_call("acme:bank/api", "balance", &[player])?;

#[orewyn::cluster_done]
fn balance(&mut self, ctx: &mut Ctx, answer: &Answer<Plain>) { .. }
```

- A call returns a ticket; the answer arrives in a later tick. Keep what each ticket asked.
- Arguments and the result are [`Plain`](../../../crates/orewyn-sdk/src/cluster.rs) values: numbers, `bool`, `string` and `list<u8>`. A function that takes or returns a handle is refused, so name a player by UUID.
- A failed call has an `Error`, and `Error::cluster` gives the reason as a `ClusterError`. `Unavailable`: the call did not run. `Lost`: the link ended first, so it may have run. The host repeats nothing.
- A call and an answer are at most 256 KiB, a plugin has at most 16 calls open, and the calls of the whole cluster run one at a time.
- Keep lasting state in the [database](data.md): memory is lost when the service process ends.
