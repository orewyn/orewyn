# greeting example

Preview: this API can still change.

Two plugins and a contract, in one workspace:

- `wit/greeter.wit`: the contract, `example:greeting/greeter`.
- `provider`: implements it with `#[orewyn::provides]`.
- `consumer`: calls it with `orewyn::contract!` and falls back when the provider is off.

```
cargo orewyn build      # both packages, with bindings made from the WIT
cargo orewyn test       # the consumer's tests load the provider with .sibling("...")
```

The host registers a contract that no built-in plugin knows ([ADR-0075](../../../docs/adr/ADR-0075-dynamic-contracts-in-the-host.md)). See the [contracts guide](../../../docs/guides/sdk/contracts.md).
