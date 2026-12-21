# scoped template

Preview: this API changes before 0.7.3.

A plugin that declares `safe = ["world", "region"]`: it gives the same results when the host runs one copy per world or per region. Its state is a component, which the host keeps when regions merge and split.

Declares: world and region scope.

```
cargo loam build
cargo loam test       # runs the scenario at instance, world and region scope and compares the logs
```

If your plugin keeps state in its own memory, it needs the `#[loam::merge_out]`, `#[loam::merge_in]`, `#[loam::split_out]` and `#[loam::split_in]` hooks, or it is not region-safe. See the [scopes guide](../../docs/guides/sdk/scopes.md).
