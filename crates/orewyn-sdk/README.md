<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-sdk

Preview: this API can still change.

The guest SDK for orewyn plugins written in Rust. The package is `orewyn-sdk` and the library is `orewyn`, so plugin code reads `use orewyn::prelude::*;`. It is a thin, typed layer over the generated guest bindings in `orewyn_shared::guest` and adds no behaviour that the host does not have.

The first page of the rustdoc lists every module. Build it for the world that your plugin uses, because a world with fewer interfaces shows fewer calls:

```sh
cargo doc -p orewyn-sdk --no-deps --features world-plugin --open
```

Choose the WIT world with a feature: `plugin`, `logging-plugin` (default), `world-plugin` or `stateful-world-plugin`. A plugin with its own WIT contract is built with `cargo orewyn build`, which supplies the world ([ADR-0071](../../docs/adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

Rules: plugin code is `no_std` (a plugin has no clock, threads or sockets); handles come from the host and cannot be built; the crate depends on `orewyn_shared::guest` and no host crate. Guides: [docs/guides/sdk/](../../docs/guides/sdk/).
