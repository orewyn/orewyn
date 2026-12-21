# contract template

Preview: this API changes before 0.7.3.

Two plugins and a contract, in one workspace:

- `wit/greeter.wit`: the contract, `acme:greetings/greeter`.
- `provider`: implements it with `#[loam::provides]`.
- `consumer`: calls it with `loam::contract!` and falls back when the provider is off.

```
cargo loam build      # both packages, with bindings made from the WIT
cargo loam test       # the consumer's tests load the provider with .sibling("...")
```

The host registers a contract that no built-in plugin knows ([ADR 0094](../../docs/adr/0094-dynamic-contracts-in-the-host.md)). See the [contracts guide](../../docs/guides/sdk/contracts.md).
