# contract template

Preview: this API changes before 0.7.3.

Two plugins and a contract, in one workspace:

- `wit/greeter.wit`: the contract, `acme:greetings/greeter`.
- `provider`: implements it with `#[orewyn::provides]`.
- `consumer`: calls it with `orewyn::contract!` and falls back when the provider is off.

```
cargo orewyn build      # both packages, with bindings made from the WIT
cargo orewyn test       # the consumer's tests load the provider with .sibling("...")
```

The host registers a contract that no built-in plugin knows ([ADR 0094](../../docs/adr/0094-dynamic-contracts-in-the-host.md)). See the [contracts guide](../../docs/guides/sdk/contracts.md).
